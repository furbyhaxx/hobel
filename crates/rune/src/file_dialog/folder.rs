use std::fmt;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
#[cfg(target_os = "android")]
use std::sync::Arc;

use super::{AnswerFn, Call, FileDialogKind, FileDialogOptions, FileHandle, Request};

/// A directory selected through a native file dialog or Android's document picker.
#[derive(Clone)]
pub struct FolderHandle {
    name: String,
    backend: Backend,
}

#[derive(Clone)]
enum Backend {
    Path(PathBuf),
    #[cfg(target_os = "android")]
    Provider {
        uri: String,
        list: Arc<dyn Fn() -> io::Result<Vec<FolderEntry>> + Send + Sync>,
    },
}

impl FolderHandle {
    /// Creates a handle to a local directory without touching the filesystem.
    pub fn from_path(path: impl Into<PathBuf>) -> Self {
        let path = path.into();
        Self {
            name: FileHandle::from_path(&path).name().to_owned(),
            backend: Backend::Path(path),
        }
    }

    /// Reopens a persisted Android Storage Access Framework document tree URI (`content://…`)
    /// previously returned by [`FolderHandle::uri`].
    ///
    /// Returns `None` on non-Android platforms, for non-`content://` URIs, or when no Android host
    /// is attached yet. Listing entries through the returned handle still requires that the app
    /// holds a valid persistable URI permission for the tree (which `Tx::pick_folder` takes
    /// automatically when granted by the picker).
    pub fn from_uri(uri: impl Into<String>) -> Option<Self> {
        let uri = uri.into();
        #[cfg(target_os = "android")]
        {
            crate::platform::android::document::tree::reopen(uri)
        }
        #[cfg(not(target_os = "android"))]
        {
            let _ = uri;
            None
        }
    }

    #[cfg(target_os = "android")]
    pub(crate) fn from_provider(
        name: String,
        uri: String,
        list: impl Fn() -> io::Result<Vec<FolderEntry>> + Send + Sync + 'static,
    ) -> Self {
        Self {
            name,
            backend: Backend::Provider {
                uri,
                list: Arc::new(list),
            },
        }
    }

    /// The directory's display name.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The local filesystem path, if any.
    pub fn path(&self) -> Option<&Path> {
        match &self.backend {
            Backend::Path(path) => Some(path),
            #[cfg(target_os = "android")]
            Backend::Provider { .. } => None,
        }
    }

    /// The Android document tree URI, if any.
    pub fn uri(&self) -> Option<&str> {
        match &self.backend {
            Backend::Path(_) => None,
            #[cfg(target_os = "android")]
            Backend::Provider { uri, .. } => Some(uri),
        }
    }

    /// Lists immediate children. This blocks on the filesystem or document provider; call it
    /// from a worker, not the UI thread. Entry order is not specified.
    pub fn list_entries(&self) -> io::Result<Vec<FolderEntry>> {
        match &self.backend {
            #[cfg(not(target_arch = "wasm32"))]
            Backend::Path(path) => std::fs::read_dir(path)?
                .map(|entry| {
                    let entry = entry?;
                    Ok(if entry.file_type()?.is_dir() {
                        FolderEntry::Folder(Self::from_path(entry.path()))
                    } else {
                        FolderEntry::File(FileHandle::from_path(entry.path()))
                    })
                })
                .collect(),
            #[cfg(target_arch = "wasm32")]
            Backend::Path(_) => Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "local folders are unsupported on web",
            )),
            #[cfg(target_os = "android")]
            Backend::Provider { list, .. } => list(),
        }
    }
}

impl fmt::Debug for FolderHandle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FolderHandle")
            .field("name", &self.name)
            .field("path", &self.path())
            .finish_non_exhaustive()
    }
}

/// A child of a picked directory.
#[derive(Clone, Debug)]
pub enum FolderEntry {
    /// A file that can be opened for reading.
    File(FileHandle),
    /// A child directory that can be listed in turn.
    Folder(FolderHandle),
}

impl FolderEntry {
    /// The child's display name.
    pub fn name(&self) -> &str {
        match self {
            Self::File(file) => file.name(),
            Self::Folder(folder) => folder.name(),
        }
    }

    /// Opens a file for reading from the start, or returns `IsADirectory` for a folder.
    /// Like [`FileHandle::reader`], this is a blocking operation for a worker thread.
    pub fn open_read(&self) -> io::Result<Box<dyn Read + Send>> {
        match self {
            Self::File(file) => file.reader(),
            Self::Folder(_) => Err(io::ErrorKind::IsADirectory.into()),
        }
    }
}

impl crate::Tx {
    /// Picks a directory on Android or on desktop with native file dialogs enabled. The reply
    /// runs on a later turn, with `None` when cancelled, unsupported or unable to open.
    pub fn pick_folder<S: 'static>(
        &mut self,
        options: FileDialogOptions,
        reply: impl FnOnce(&mut S, Option<FolderHandle>, &mut Self) + 'static,
    ) {
        let on_answer: AnswerFn = Box::new(move |s, result, tx| {
            if let Some(s) = s.cast::<S>() {
                let folder = result.ok().and_then(|answer| match answer {
                    #[cfg(target_os = "android")]
                    super::DialogAnswer::Folder(folder) => Some(folder),
                    answer => answer.into_single().map(FolderHandle::from_path),
                });
                reply(s, folder, tx);
            }
        });
        self.cold_mut().file_dialogs.push(Call::new(Request {
            kind: FileDialogKind::Folder,
            multiple: false,
            handles: true,
            options,
            on_answer,
        }));
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
#[path = "folder_tests.rs"]
mod tests;
