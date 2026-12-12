use hobel::{Key, KeyEvent, Mods};
use hobel::machine::Attempt;

use super::*;
use crate::SortDir;

fn entry(name: &str, path: &str, kind: EntryKind, size: Option<u64>, hidden: bool) -> FsEntry {
    FsEntry {
        name: name.to_owned(),
        path: path.to_owned(),
        kind,
        size,
        modified_secs: Some(1_700_000_000),
        hidden,
        badge: None,
    }
}

fn key_ev(key: Key, mods: Mods) -> KeyEvent {
    KeyEvent { key, mods }
}

fn take_list_attempt(effects: impl IntoIterator<Item = FilePickerEffect>) -> (Attempt, String) {
    for eff in effects {
        if let FilePickerEffect::ListDir { attempt, path } = eff {
            return (attempt, path);
        }
    }
    panic!("expected ListDir effect");
}

#[test]
fn path_helpers_posix_and_windows() {
    assert_eq!(normalize_path("/a/b/../c//d/"), "/a/c/d");
    assert_eq!(normalize_path("/"), "/");
    assert_eq!(normalize_path("/../../a"), "/a");
    assert_eq!(normalize_path(r"c:\work\sub\..\file.rs"), "C:/work/file.rs");
    assert_eq!(normalize_path("C:\\"), "C:/");
    assert_eq!(normalize_path("c:"), "C:/");

    assert_eq!(parent_path("/"), None);
    assert_eq!(parent_path("/home"), Some("/".to_owned()));
    assert_eq!(parent_path("/home/dev/app"), Some("/home/dev".to_owned()));
    assert_eq!(parent_path("C:/"), None);
    assert_eq!(parent_path("C:/work"), Some("C:/".to_owned()));
    assert_eq!(parent_path("C:/work/app"), Some("C:/work".to_owned()));

    assert_eq!(join_path("/home/dev", "app"), "/home/dev/app");
    assert_eq!(join_path("/home/dev", "/etc"), "/etc");
    assert_eq!(join_path("C:/work", "src/lib.rs"), "C:/work/src/lib.rs");

    assert_eq!(expand_tilde("~", Some("/home/dev")), "/home/dev");
    assert_eq!(expand_tilde("~/projects/app", Some("/home/dev")), "/home/dev/projects/app");
    assert_eq!(display_path("/home/dev/projects", Some("/home/dev")), "~/projects");
    assert_eq!(display_path("/home/dev", Some("/home/dev")), "~");
    assert_eq!(display_path("/etc/hosts", Some("/home/dev")), "/etc/hosts");

    assert_eq!(
        breadcrumbs("/home/dev/projects/hobel", Some("/home/dev")),
        vec![
            ("~".to_owned(), "/home/dev".to_owned()),
            ("projects".to_owned(), "/home/dev/projects".to_owned()),
            ("hobel".to_owned(), "/home/dev/projects/hobel".to_owned()),
        ]
    );
    assert_eq!(
        breadcrumbs("C:/work/src", None),
        vec![
            ("C:/".to_owned(), "C:/".to_owned()),
            ("work".to_owned(), "C:/work".to_owned()),
            ("src".to_owned(), "C:/work/src".to_owned()),
        ]
    );

    assert_eq!(format_bytes(0), "0 B");
    assert_eq!(format_bytes(512), "512 B");
    assert_eq!(format_bytes(1536), "1.5 KB");
    assert_eq!(format_bytes(42 * 1024), "42 KB");
    assert_eq!(format_bytes(2 * 1024 * 1024), "2.0 MB");
}

#[test]
fn state_machine_open_stale_attempt_and_history() {
    let mut st = FilePickerState::new(FilePickerConfig::folder("Choose workspace"));
    let (a1, p1) = take_list_attempt(st.step(FilePickerEvent::Open {
        initial_path: "~/work".to_owned(),
        home: Some("/home/dev".to_owned()),
        places: vec![Place::new("Home", "/home/dev", PlaceIcon::Home)],
    }));
    assert_eq!(p1, "/home/dev/work");
    assert!(matches!(st.listing, ListingState::Loading { attempt, .. } if attempt == a1));

    // Navigate before first load completes -> a1 becomes stale.
    let (a2, p2) = take_list_attempt(st.step(FilePickerEvent::Navigate("/home/dev/other".to_owned())));
    assert_eq!(p2, "/home/dev/other");
    assert!(st.can_go_back());
    assert!(!st.can_go_forward());

    // Stale response for a1 is silently ignored.
    st.step(FilePickerEvent::DirLoaded {
        attempt: a1,
        path: p1,
        entries: vec![entry("old", "/home/dev/work/old", EntryKind::Dir, None, false)],
    });
    assert!(matches!(st.listing, ListingState::Loading { attempt, .. } if attempt == a2));

    // Current response for a2 lands.
    st.step(FilePickerEvent::DirLoaded {
        attempt: a2,
        path: p2,
        entries: vec![entry("app", "/home/dev/other/app", EntryKind::Dir, None, false)],
    });
    assert_eq!(st.visible_entries().len(), 1);
    assert!(st.can_confirm());
    assert_eq!(st.confirm_targets(), vec!["/home/dev/other".to_owned()]);

    // Back / Forward / Parent navigation.
    let (a3, p3) = take_list_attempt(st.step(FilePickerEvent::GoBack));
    assert_eq!(p3, "/home/dev/work");
    assert!(!st.can_go_back());
    assert!(st.can_go_forward());
    st.step(FilePickerEvent::DirLoaded { attempt: a3, path: p3, entries: Vec::new() });

    let (a4, p4) = take_list_attempt(st.step(FilePickerEvent::GoForward));
    assert_eq!(p4, "/home/dev/other");
    st.step(FilePickerEvent::DirLoaded { attempt: a4, path: p4, entries: Vec::new() });

    let (_, p5) = take_list_attempt(st.step(FilePickerEvent::GoParent));
    assert_eq!(p5, "/home/dev");
}

#[test]
fn filtering_hidden_extensions_and_sorting() {
    let cfg = FilePickerConfig::files("Pick sources").filters(["rs", ".TOML"]);
    let mut st = FilePickerState::new(cfg);
    let (a1, p1) = take_list_attempt(st.step(FilePickerEvent::Open {
        initial_path: "/repo".to_owned(),
        home: None,
        places: Vec::new(),
    }));
    st.step(FilePickerEvent::DirLoaded {
        attempt: a1,
        path: p1,
        entries: vec![
            entry(".env", "/repo/.env", EntryKind::File, Some(10), true),
            entry(".hidden.rs", "/repo/.hidden.rs", EntryKind::File, Some(20), true),
            entry("src", "/repo/src", EntryKind::Dir, None, false),
            entry("Cargo.toml", "/repo/Cargo.toml", EntryKind::File, Some(400), false),
            entry("main.rs", "/repo/main.rs", EntryKind::File, Some(100), false),
            entry("README.md", "/repo/README.md", EntryKind::File, Some(500), false),
        ],
    });

    // Hidden excluded, README.md filtered out by extensions, dirs first.
    let names: Vec<&str> = st.visible_entries().into_iter().map(|e| e.name.as_str()).collect();
    assert_eq!(names, vec!["src", "Cargo.toml", "main.rs"]);

    // Toggle hidden -> .hidden.rs appears (.env still excluded by extension filter).
    st.step(FilePickerEvent::ToggleHidden);
    let names: Vec<&str> = st.visible_entries().into_iter().map(|e| e.name.as_str()).collect();
    assert_eq!(names, vec!["src", ".hidden.rs", "Cargo.toml", "main.rs"]);

    // Sort by Size descending (dirs still first).
    st.step(FilePickerEvent::SetSort(FileSortKey::Size));
    assert_eq!(st.sort_dir, SortDir::Ascending);
    st.step(FilePickerEvent::SetSort(FileSortKey::Size));
    assert_eq!(st.sort_dir, SortDir::Descending);
    let names: Vec<&str> = st.visible_entries().into_iter().map(|e| e.name.as_str()).collect();
    assert_eq!(names, vec!["src", "Cargo.toml", "main.rs", ".hidden.rs"]);

    // Filter text.
    st.filter.replace_text("main");
    st.step(FilePickerEvent::FilterChanged);
    let names: Vec<&str> = st.visible_entries().into_iter().map(|e| e.name.as_str()).collect();
    assert_eq!(names, vec!["main.rs"]);

    st.step(FilePickerEvent::ClearFilter);
    assert_eq!(st.visible_entries().len(), 4);
}

#[test]
fn selection_modes_and_keyboard_navigation() {
    let mut st = FilePickerState::new(FilePickerConfig::files("Open files"));
    let (a1, p1) = take_list_attempt(st.step(FilePickerEvent::Open {
        initial_path: "/repo".to_owned(),
        home: None,
        places: Vec::new(),
    }));
    st.step(FilePickerEvent::DirLoaded {
        attempt: a1,
        path: p1,
        entries: vec![
            entry("sub", "/repo/sub", EntryKind::Dir, None, false),
            entry("a.txt", "/repo/a.txt", EntryKind::File, Some(1), false),
            entry("b.txt", "/repo/b.txt", EntryKind::File, Some(2), false),
            entry("c.txt", "/repo/c.txt", EntryKind::File, Some(3), false),
        ],
    });

    assert!(!st.can_confirm());
    // Select a.txt (index 1), then Shift+select c.txt (index 3) -> selects a, b, c.
    st.step(FilePickerEvent::SelectIndex { index: 1, toggle: false, range: false });
    st.step(FilePickerEvent::SelectIndex { index: 3, toggle: false, range: true });
    assert_eq!(st.confirm_targets(), vec!["/repo/a.txt", "/repo/b.txt", "/repo/c.txt"]);

    // Toggle b.txt off.
    st.step(FilePickerEvent::SelectIndex { index: 2, toggle: true, range: false });
    assert_eq!(st.confirm_targets(), vec!["/repo/a.txt", "/repo/c.txt"]);

    // Confirm returns Picked.
    let effs: Vec<_> = st.step(FilePickerEvent::Confirm).into_iter().collect();
    assert_eq!(effs, vec![FilePickerEffect::Picked(vec!["/repo/a.txt".into(), "/repo/c.txt".into()])]);

    // Keyboard Home -> index 0 ("sub"), Right enters "sub".
    st.step(FilePickerEvent::Key(key_ev(Key::Home, Mods::default())));
    assert_eq!(st.cursor, Some(0));
    let (_, next_path) = take_list_attempt(st.step(FilePickerEvent::Key(key_ev(Key::Right, Mods::default()))));
    assert_eq!(next_path, "/repo/sub");
}

#[test]
fn path_edit_suggestions_and_new_folder_flow() {
    let mut st = FilePickerState::new(FilePickerConfig::folder("Browse").allow_create_dir(true));
    let (a1, p1) = take_list_attempt(st.step(FilePickerEvent::Open {
        initial_path: "/repo".to_owned(),
        home: None,
        places: Vec::new(),
    }));
    st.step(FilePickerEvent::DirLoaded { attempt: a1, path: p1, entries: Vec::new() });

    // Start path edit -> Focus effect.
    let effs: Vec<_> = st.step(FilePickerEvent::StartPathEdit).into_iter().collect();
    assert_eq!(effs, vec![FilePickerEffect::Focus(PATH_INPUT_KEY)]);
    st.path_input_mut().replace_text("/repo/s");
    let effs: Vec<_> = st.step(FilePickerEvent::PathInputChanged).into_iter().collect();
    let search_attempt = match effs.as_slice() {
        [FilePickerEffect::SearchPath { attempt, query }] => {
            assert_eq!(query, "/repo/s");
            *attempt
        }
        other => panic!("unexpected effects: {other:?}"),
    };
    st.step(FilePickerEvent::SuggestionsLoaded {
        attempt: search_attempt,
        items: vec!["/repo/src".into(), "/repo/scripts".into()],
    });
    // Down highlights first suggestion, Enter commits it.
    st.step(FilePickerEvent::Key(key_ev(Key::Down, Mods::default())));
    let (a2, p2) = take_list_attempt(st.step(FilePickerEvent::Key(key_ev(Key::Enter, Mods::default()))));
    assert_eq!(p2, "/repo/src");
    st.step(FilePickerEvent::DirLoaded { attempt: a2, path: p2, entries: Vec::new() });

    // New folder validation + error + success.
    st.step(FilePickerEvent::OpenNewFolder);
    st.new_folder_input_mut().replace_text("bad/name");
    assert!(st.step(FilePickerEvent::SubmitNewFolder).is_empty());
    assert!(matches!(st.new_folder, NewFolderState::Editing { error: Some(_), .. }));

    st.new_folder_input_mut().replace_text("assets");
    let effs: Vec<_> = st.step(FilePickerEvent::SubmitNewFolder).into_iter().collect();
    let create_attempt = match effs.as_slice() {
        [FilePickerEffect::CreateDir { attempt, parent, name }] => {
            assert_eq!(parent, "/repo/src");
            assert_eq!(name, "assets");
            *attempt
        }
        other => panic!("unexpected effects: {other:?}"),
    };

    // Simulate failure -> returns to Editing with error preserved.
    st.step(FilePickerEvent::DirCreateFailed { attempt: create_attempt, message: "Permission denied".into() });
    assert!(matches!(&st.new_folder, NewFolderState::Editing { error: Some(e), .. } if e == "Permission denied"));

    // Retry and succeed -> navigates into new folder.
    let effs: Vec<_> = st.step(FilePickerEvent::SubmitNewFolder).into_iter().collect();
    let create_attempt2 = match effs.as_slice() {
        [FilePickerEffect::CreateDir { attempt, .. }] => *attempt,
        other => panic!("unexpected effects: {other:?}"),
    };
    let (_, created_nav) = take_list_attempt(st.step(FilePickerEvent::DirCreated {
        attempt: create_attempt2,
        path: "/repo/src/assets".into(),
    }));
    assert_eq!(created_nav, "/repo/src/assets");
    assert!(!st.is_creating_folder());
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn local_fs_helpers_round_trip() {
    use std::time::{SystemTime, UNIX_EPOCH};

    let unique = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    let root = std::env::temp_dir().join(format!("hobel_kit_fp_test_{unique}"));
    std::fs::create_dir_all(&root).expect("create temp root");
    let root_str = root.to_string_lossy().into_owned();

    // Create a git-repo subdir, a hidden file, and a regular file.
    let repo_dir = local::create_local_dir(&root_str, "my_repo").expect("create my_repo");
    std::fs::create_dir_all(std::path::Path::new(&repo_dir).join(".git")).expect("create .git");
    std::fs::write(root.join(".secret"), b"hi").expect("write hidden");
    std::fs::write(root.join("notes.txt"), b"hello world").expect("write file");

    // Reject invalid dir names.
    assert!(local::create_local_dir(&root_str, "../escape").is_err());
    assert!(local::create_local_dir(&root_str, "").is_err());

    // List directory.
    let entries = local::list_local_dir(&root_str).expect("list temp root");
    let repo = entries.iter().find(|e| e.name == "my_repo").expect("find my_repo");
    assert_eq!(repo.kind, EntryKind::Dir);
    assert_eq!(repo.badge.as_deref(), Some("git"));
    assert!(!repo.hidden);

    let secret = entries.iter().find(|e| e.name == ".secret").expect("find .secret");
    assert!(secret.hidden);
    assert_eq!(secret.size, Some(2));

    let notes = entries.iter().find(|e| e.name == "notes.txt").expect("find notes.txt");
    assert_eq!(notes.kind, EntryKind::File);
    assert_eq!(notes.size, Some(11));

    // Prefix search.
    let found = local::search_local_paths(&format!("{}/my", normalize_path(&root_str)), None, true, 10);
    assert_eq!(found, vec![repo_dir]);

    std::fs::remove_dir_all(&root).unwrap();
}
