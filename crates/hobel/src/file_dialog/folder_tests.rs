use std::io::Read;

use super::{FolderEntry, FolderHandle};

#[test]
fn folder_handle_lists_immediate_children_and_opens_files() {
    struct TempDir(std::path::PathBuf);
    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    let dir = TempDir(std::env::temp_dir().join(format!("hobel-folder-{}", std::process::id())));
    std::fs::create_dir(&dir.0).unwrap();
    std::fs::create_dir(dir.0.join("subfolder")).unwrap();
    std::fs::write(dir.0.join("note.txt"), "hello").unwrap();
    std::fs::write(dir.0.join("subfolder/child.txt"), "nested").unwrap();

    let folder = FolderHandle::from_path(&dir.0);
    assert_eq!(folder.path(), Some(dir.0.as_path()));
    assert_eq!(folder.uri(), None);
    assert!(FolderHandle::from_uri(
        "content://com.android.externalstorage.documents/tree/primary%3AAudiobooks"
    )
    .is_none());
    let mut entries = folder.list_entries().unwrap();
    entries.sort_by(|a, b| a.name().cmp(b.name()));
    let [note, child] = entries.as_slice() else {
        panic!("wrong listing: {entries:?}")
    };
    let mut text = String::new();
    note.open_read().unwrap().read_to_string(&mut text).unwrap();
    assert_eq!(note.name(), "note.txt");
    assert_eq!(text, "hello");
    assert!(
        matches!(child.open_read(), Err(err) if err.kind() == std::io::ErrorKind::IsADirectory)
    );
    let FolderEntry::Folder(child) = child else {
        panic!("expected subfolder")
    };
    assert_eq!(child.list_entries().unwrap()[0].name(), "child.txt");
}
