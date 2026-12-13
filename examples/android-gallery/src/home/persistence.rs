use super::*;
use std::sync::mpsc;

pub(super) fn loaded(home: &mut Home, result: Result<store::Snapshot, String>) {
    let pending = match std::mem::replace(&mut home.storage, Storage::Failed) {
        Storage::Loading(pending) => pending,
        _ => Vec::new(),
    };
    match result {
        Ok(snapshot) => {
            home.signed_in = snapshot.signed_in;
            home.sessions = snapshot.sessions;
            home.recents = snapshot.recents;
            home.storage = Storage::Ready;
            home.storage_status = "Account restored from private storage.".into();
            home.launch_status = if home.signed_in {
                "Sample account ready."
            } else {
                "Signed out. Session links are unavailable."
            }
            .into();
            for &(id, _) in &SAMPLE {
                if home.session(id).is_none() {
                    app_shortcuts::disable(id, reply(home, false, "Disable unavailable pin"));
                }
            }
            if !home.signed_in {
                invalidate_widgets(home);
            }
            for route in pending {
                dispatch(home, route.route());
            }
            refresh(home);
        }
        Err(error) => {
            home.signed_in = false;
            home.sessions.clear();
            home.recents.clear();
            home.storage_status = error;
            home.launch_status = "Account unavailable. Links cannot open sessions.".into();
            for route in pending {
                home.open(route.route());
            }
            for &(id, _) in &SAMPLE {
                app_shortcuts::disable(id, reply(home, false, "Disable unavailable pin"));
            }
            invalidate_widgets(home);
        }
    }
}

pub(crate) fn ready(s: &mut Hub, _tx: &mut Tx) {
    if s.home.writer.is_some() {
        return;
    }
    let Some(handle) = s.home.handle.clone() else {
        s.home.storage = Storage::Failed;
        s.home.storage_status = "Account storage cannot start without the hub handle.".into();
        return;
    };
    if matches!(s.home.storage, Storage::Failed) {
        s.home.storage = Storage::Loading(Vec::new());
        s.home.storage_status = "Loading sample account…".into();
    }
    let (sender, receiver) = mpsc::sync_channel::<Save>(64);
    s.home.writer = Some(sender);
    let worker = std::thread::Builder::new()
        .name("gallery-home-store".into())
        .spawn(move || {
            let path = hobel::dirs::AppDirs::new("dev.hobel.gallery")
                .map(|dirs| dirs.state().join("home-account"));
            let result = path
                .as_deref()
                .ok_or_else(|| "Private home storage is unavailable.".to_owned())
                .and_then(store::load);
            handle.update(move |s, tx| {
                loaded(&mut s.home, result);
                tx.instant();
            });
            while let Ok(item) = receiver.recv() {
                let result = path
                    .as_deref()
                    .ok_or_else(|| "Private home storage is unavailable.".to_owned())
                    .and_then(|path| store::save(path, &item.snapshot));
                handle.update(move |s, tx| {
                    if s.home.revision == item.revision {
                        match result {
                            Ok(()) if item.reset => loaded(&mut s.home, Ok(item.snapshot)),
                            Ok(()) => s.home.storage_status = "Account saved.".into(),
                            Err(error) => {
                                s.home.storage_status = format!("{error} Changes are not saved.")
                            }
                        }
                        tx.instant();
                    }
                });
            }
        });
    if let Err(error) = worker {
        s.home.writer = None;
        loaded(
            &mut s.home,
            Err(format!("Cannot start home storage: {error}")),
        );
    }
}
