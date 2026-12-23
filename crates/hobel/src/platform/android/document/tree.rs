use std::ffi::c_void;
use std::io;
use std::sync::{Arc, Mutex};

use jni_sys::{JNIEnv, JNINativeMethod, jlong, jobject, jstring, jvalue};

use crate::{FileHandle, FolderEntry, FolderHandle};
use crate::platform::android::{bridge::{self, LocalRef, from_jstring, jni_guard, jni_method, to_jstring}, host::{self, ViewBridge}, picker::{PickAnswer, PickedDocument, fallback_display_name}};

use super::{Document, delete_local_ref, read_jstring_array, take_jni_exception};

pub(in crate::platform::android) fn handle(bridge: Arc<Mutex<Option<ViewBridge>>>, doc: PickedDocument) -> FolderHandle {
    let name = if doc.name.is_empty() { fallback_display_name(&doc.uri) } else { doc.name };
    let uri = doc.uri;
    FolderHandle::from_provider(name, uri.clone(), move || list(&bridge, &uri))
}

pub(crate) fn reopen(uri: String) -> Option<FolderHandle> {
    if !uri.starts_with("content://") {
        return None;
    }
    let bridge = host::view_bridge_global()?;
    Some(handle(bridge, PickedDocument { uri, name: String::new() }))
}

fn list(view: &Arc<Mutex<Option<ViewBridge>>>, uri: &str) -> io::Result<Vec<FolderEntry>> {
    let raw = bridge::with_jni_env(|env| {
        let (object, method) = {
            let guard = crate::sync::lock_unpoisoned(view);
            let view = guard.as_ref().ok_or(io::ErrorKind::NotConnected)?;
            if view.list_document_tree.is_null() { return Err(io::ErrorKind::Unsupported.into()); }
            // SAFETY: The lock keeps the JNI reference alive while making this local copy.
            let object = unsafe { LocalRef::promote(env, view.obj) }.ok_or(io::ErrorKind::NotConnected)?;
            (object, view.list_document_tree)
        };
        // SAFETY: Both references and the method ID are live and the descriptor returns String[].
        unsafe {
            let call = (**env).CallObjectMethodA.ok_or(io::ErrorKind::Unsupported)?;
            let uri = to_jstring(env, uri).ok_or_else(|| io::Error::other("could not allocate document tree URI"))?;
            let result = call(env, object.obj(), method, &jvalue { l: uri });
            delete_local_ref(env, uri);
            if let Some((kind, message)) = take_jni_exception(env) { return Err(io::Error::new(kind, message)); }
            if result.is_null() { return Err(io::Error::other("Android returned no tree listing")); }
            let rows = read_jstring_array(env, result);
            delete_local_ref(env, result);
            Ok(rows)
        }
    }).ok_or(io::ErrorKind::NotConnected)??;
    let (rows, []) = raw.as_chunks::<5>() else { return Err(io::Error::other("Android returned an incomplete tree listing")) };
    Ok(rows.iter().map(|row| {
        let uri = row[0].clone();
        let name = if row[1].is_empty() { fallback_display_name(&uri) } else { row[1].clone() };
        if row[2] == "vnd.android.document/directory" {
            FolderEntry::Folder(handle(Arc::clone(view), PickedDocument { name, uri }))
        } else {
            let size = row[3].parse::<u64>().ok();
            let modified_ms = row[4].parse::<u64>().ok();
            FolderEntry::File(
                FileHandle::from_provider(
                    name,
                    Document::with_metadata(Arc::clone(view), uri, size, modified_ms),
                )
                .with_mime(row[2].clone()),
            )
        }
    }).collect())
}

pub(in crate::platform::android) fn native_method() -> JNINativeMethod {
    jni_method(c"nativeFolderPicked", c"(JLjava/lang/String;Ljava/lang/String;)V", native_folder as *const () as *mut c_void)
}

unsafe extern "system" fn native_folder(env: *mut JNIEnv, _: jobject, request_id: jlong, uri: jstring, name: jstring) {
    jni_guard((), || {
        let Ok(id) = u64::try_from(request_id) else { return };
        // SAFETY: ART supplies local JNI strings for this callback.
        let Some(uri) = unsafe { from_jstring(env, uri) }.filter(|uri| uri.starts_with("content://")) else { return };
        // SAFETY: ART supplies local JNI strings for this callback.
        let name = unsafe { from_jstring(env, name) }.unwrap_or_default();
        host::deliver_file_pick_from_jni(env, id, PickAnswer::Tree(PickedDocument { uri, name }));
    });
}
