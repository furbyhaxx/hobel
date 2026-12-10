use std::path::Path;

use super::{AndroidPaths, Bases, ROOT_ENV};

fn android_paths() -> AndroidPaths {
    AndroidPaths {
        files: "/data/user/0/dev.hobel.gallery/files".into(),
        cache: "/data/user/0/dev.hobel.gallery/cache".into(),
        no_backup_files: Some("/data/user/0/dev.hobel.gallery/no_backup".into()),
        downloads: Some("/storage/emulated/0/Android/data/dev.hobel.gallery/files/Download".into()),
    }
}

#[test]
fn android_app_dirs_use_the_sandbox_instead_of_xdg() {
    let paths = android_paths();
    let dirs = Bases::resolve_android(&|_| Some("".into()), &paths).app("gallery");
    assert_eq!(dirs.config(), paths.files.join("config").join("gallery"));
    assert_eq!(dirs.data(), paths.files.join("data").join("gallery"));
    assert_eq!(dirs.cache(), paths.cache.join("gallery"));
    assert_eq!(dirs.state(), paths.no_backup_files.unwrap().join("state").join("gallery"));
    assert_eq!(dirs.logs(), paths.cache.join("gallery").join("logs"));
    assert_eq!(dirs.home(), Some(paths.files.as_path()));
    assert_eq!(dirs.downloads(), paths.downloads.as_deref());
    assert!(!dirs.is_rooted());
}

#[test]
fn android_app_dirs_can_lack_no_backup_storage_and_downloads() {
    let paths = AndroidPaths { no_backup_files: None, downloads: None, ..android_paths() };
    let dirs = Bases::resolve_android(&|_| None, &paths).app("gallery");
    assert_eq!(dirs.state(), paths.files.join("state").join("gallery"));
    assert_eq!(dirs.downloads(), None);
}

#[test]
fn android_app_dirs_honor_root_override_but_keep_the_sandbox_home() {
    let paths = android_paths();
    let root = Path::new("/override");
    let dirs = Bases::resolve_android(&|key| (key == ROOT_ENV).then(|| root.as_os_str().into()), &paths)
        .app("gallery");
    for (folder, path) in [
        ("config", dirs.config()), ("data", dirs.data()), ("cache", dirs.cache()),
        ("state", dirs.state()), ("logs", dirs.logs()),
    ] {
        assert_eq!(path, root.join(folder).join("gallery"));
    }
    assert_eq!(dirs.downloads(), Some(root.join("downloads").as_path()));
    assert_eq!(dirs.home(), Some(paths.files.as_path()));
    assert!(dirs.is_rooted());
}
