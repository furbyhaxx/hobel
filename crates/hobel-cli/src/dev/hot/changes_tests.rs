#![allow(clippy::expect_used)]

use std::fs;
use std::sync::atomic::{AtomicUsize, Ordering};

use super::*;
use crate::dev::hot::{ChangeDecision, classify_change};

struct Fixture(ProjectLayout);

impl Fixture {
    fn new() -> Self {
        static SEQ: AtomicUsize = AtomicUsize::new(0);
        let root = std::env::temp_dir().join(format!(
            "hobel-sources-{}-{}",
            std::process::id(),
            SEQ.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(root.join("src")).expect("source directory");
        fs::write(root.join("src/main.rs"), "fn main() {}").expect("main file");
        Self(ProjectLayout {
            base: root,
            crate_key: "external".into(),
            package_dirs: vec![String::new()],
            top_files: Vec::new(),
        })
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0.base).ok();
    }
}

fn event(path: &str) -> notify::Result<Event> {
    Ok(Event::new(notify::EventKind::Any).add_path(path.into()))
}

#[test]
fn duplicate_wakes_collapse_and_overflow_forces_reconciliation() {
    let (tx, rx) = mpsc::channel();
    tx.send(event("main.rs")).expect("wake");
    tx.send(event("target")).expect("build");
    tx.send(event(".env")).expect("secret");
    let Batch::Paths(paths) = collect(event("main.rs"), &rx) else {
        panic!("expected paths")
    };
    assert_eq!(paths, BTreeSet::from([PathBuf::from("main.rs")]));
    for _ in 0..CAPACITY {
        tx.send(event("main.rs")).expect("wake");
    }
    assert!(matches!(collect(event("main.rs"), &rx), Batch::Rescan));
}

#[test]
fn native_atomic_replace_reaches_guard_and_releases_directory() {
    let fixture = Fixture::new();
    let layout = &fixture.0;
    let entries = layout.source_entries();
    let mut cache = FileCache::default();
    let mut current = scan_sources(&mut cache, &entries).expect("baseline");
    let before = current.clone();
    let mut watch = SourceWatch::new(&entries);
    assert!(matches!(watch.backend, Backend::Native { .. }));
    // Suppress the periodic fallback to prove an actual OS notification arrived.
    watch.reconcile_at = monotonic_now() + Duration::from_secs(30);
    let temp = layout.base.join("src/save.tmp");
    fs::write(&temp, "struct Added; fn main() {}").expect("save");
    fs::rename(&temp, layout.base.join("src/main.rs")).expect("replace");
    let until = monotonic_now() + Duration::from_secs(5);
    while !watch.refresh(layout, &mut cache, &mut current) {
        assert!(monotonic_now() < until, "missing source notification");
    }
    assert!(matches!(
        classify_change("external", &["src/main.rs".into()], &before, &current),
        Some(ChangeDecision::Restart { .. })
    ));
    drop(watch);
    fs::remove_dir_all(&layout.base).expect("watch closed");
}

#[test]
fn polling_confirms_deletions_and_recovers_missed_additions() {
    let fixture = Fixture::new();
    let layout = &fixture.0;
    let mut cache = FileCache::default();
    let mut current = scan_sources(&mut cache, &layout.source_entries()).expect("baseline");
    let mut watch = SourceWatch {
        backend: Backend::Poll,
        keys: BTreeMap::new(),
        excluded: BTreeSet::new(),
        reconcile_at: monotonic_now(),
    };
    let path = layout.base.join("src/main.rs");
    fs::remove_file(&path).expect("remove");
    assert!(watch.refresh(layout, &mut cache, &mut current));
    assert!(current.is_empty());
    fs::write(path, "fn main() {}").expect("restore");
    assert!(watch.refresh(layout, &mut cache, &mut current));
    assert_eq!(current.len(), 1);
}

#[test]
fn disappearance_defers_and_unchanged_duplicate_does_not_trigger_a_patch() {
    let fixture = Fixture::new();
    let layout = &fixture.0;
    let entries = layout.source_entries();
    let mut cache = FileCache::default();
    let mut current = scan_sources(&mut cache, &entries).expect("baseline");
    let path = layout.base.join("src/main.rs");
    let paths = BTreeSet::from([path.clone()]);
    let watch = SourceWatch::new(&entries);
    fs::remove_file(&path).expect("remove");
    assert_eq!(watch.update(paths.clone(), &mut cache, &mut current), None);
    assert_eq!(current.len(), 1);
    fs::write(&path, "fn main() {").expect("partial save");
    assert_eq!(
        watch.update(paths.clone(), &mut cache, &mut current),
        Some(true)
    );
    assert_eq!(
        watch.update(paths.clone(), &mut cache, &mut current),
        Some(false)
    );
    fs::write(path, "fn main() {}").expect("finish save");
    assert_eq!(watch.update(paths, &mut cache, &mut current), Some(true));
}

#[test]
fn overdue_reconciliation_runs_even_with_queued_notifications() {
    let fixture = Fixture::new();
    let layout = &fixture.0;
    let entries = layout.source_entries();
    let mut cache = FileCache::default();
    let mut current = scan_sources(&mut cache, &entries).expect("baseline");
    let mut watch = SourceWatch::new(&entries);
    let (tx, rx) = mpsc::channel();
    if let Backend::Native { events, .. } = &mut watch.backend {
        *events = rx;
    }
    let path = layout.base.join("src/main.rs");
    tx.send(Ok(Event::new(notify::EventKind::Any).add_path(path.clone())))
        .expect("late wake");
    fs::write(path, "fn main() { let _ = 7; }").expect("change");
    watch.reconcile_at = monotonic_now();
    assert!(watch.refresh(layout, &mut cache, &mut current));
    assert!(!watch.refresh(layout, &mut cache, &mut current));
}
