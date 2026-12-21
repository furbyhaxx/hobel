//! Built-in `@hobel/preview` JS module (`submit`, `draft`, `fieldValue`, `setFieldValue`,
//! `notify`, `theme`, `viewport`, `dark`) and native JSONL answer persistence.

use std::collections::BTreeMap;
#[cfg(not(target_arch = "wasm32"))]
use std::path::PathBuf;
use std::rc::Rc;
#[cfg(not(target_arch = "wasm32"))]
use std::sync::atomic::{AtomicU64, Ordering};

use hobel_script::{Data, Val};

use crate::app::{SharedPreviewMeta, SubmitSink};
use crate::store::StoreHandle;

#[cfg(not(target_arch = "wasm32"))]
static ANSWER_SEQ: AtomicU64 = AtomicU64::new(1);

/// Installs the `@hobel/preview` built-in module into every preview VM.
pub(crate) fn install_preview_module(
    host: &mut hobel_script::Host<'_>,
    meta: &SharedPreviewMeta,
    store: &StoreHandle,
    submit_sink: Option<SubmitSink>,
    #[cfg(not(target_arch = "wasm32"))] answers_path: Option<PathBuf>,
) -> hobel_script::JsResult<()> {
    let store_read = store.clone();
    let store_write = store.clone();
    let toast_ref = Rc::clone(&meta.toast);
    let theme_ref = Rc::clone(&meta.theme);
    let vp_ref = Rc::clone(&meta.viewport);
    let dark_ref = Rc::clone(&meta.dark);

    let submit_fn = host.async_function("submit", move |ctx, args, done| {
        let payload = args
            .first()
            .copied()
            .map(|v| Data::from_val(ctx, v))
            .unwrap_or(Data::Nil)
            .to_json();
        if let Some(sink) = &submit_sink {
            match sink(payload) {
                Ok(seq) => {
                    let mut obj = BTreeMap::new();
                    obj.insert("ok".to_owned(), Data::Bool(true));
                    obj.insert("seq".to_owned(), Data::Integer(seq as i64));
                    done.complete(Data::Map(obj));
                }
                Err(err) => done.reject(err),
            }
            return Ok(());
        }

        #[cfg(target_arch = "wasm32")]
        {
            crate::web_bridge::submit_answer(payload, done);
            Ok(())
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let target = answers_path.clone();
            hobel_script::spawn_blocking(move || {
                match write_native_answer(target.as_deref(), payload) {
                    Ok(seq) => {
                        let mut obj = BTreeMap::new();
                        obj.insert("ok".to_owned(), Data::Bool(true));
                        obj.insert("seq".to_owned(), Data::Integer(seq as i64));
                        done.complete(Data::Map(obj));
                    }
                    Err(err) => done.reject(err),
                }
            });
            Ok(())
        }
    })?;

    let draft_fn = host.async_function("draft", move |ctx, args, done| {
        let payload = args
            .first()
            .copied()
            .map(|v| Data::from_val(ctx, v))
            .unwrap_or(Data::Nil)
            .to_json();
        #[cfg(target_arch = "wasm32")]
        {
            crate::web_bridge::post_draft(payload, done);
            Ok(())
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = payload;
            let mut obj = BTreeMap::new();
            obj.insert("ok".to_owned(), Data::Bool(true));
            done.complete(Data::Map(obj));
            Ok(())
        }
    })?;

    let ctx = host.ctx();
    let field_value = ctx.new_local_fn("fieldValue", move |ctx, args| {
        let key = ctx.as_str(args.get(0)).unwrap_or_default();
        let val = store_read.text_value(&key);
        Ok(ctx.new_str(&val))
    });
    let set_field_value = ctx.new_local_fn("setFieldValue", move |ctx, args| {
        let key = ctx.as_str(args.get(0)).unwrap_or_default();
        let val = ctx.as_str(args.get(1)).unwrap_or_default();
        if !key.is_empty() {
            store_write.queue_text_set(key, val);
        }
        Ok(Val::UNDEFINED)
    });
    let notify = ctx.new_local_fn("notify", move |ctx, args| {
        let msg = ctx.format_val(args.get(0));
        *toast_ref.borrow_mut() = Some(msg);
        Ok(Val::UNDEFINED)
    });
    let get_theme = ctx.new_local_fn("theme", move |ctx, _| {
        let name = theme_ref.borrow().as_str().to_owned();
        Ok(ctx.new_str(&name))
    });
    let get_viewport = ctx.new_local_fn("viewport", move |ctx, _| {
        let name = vp_ref.borrow().as_str();
        Ok(ctx.new_str(name))
    });
    let get_dark = ctx.new_local_fn("dark", move |_ctx, _| Ok(Val::bool(*dark_ref.borrow())));

    let module = ctx.new_object(8);
    ctx.obj_set_str(module, "submit", submit_fn);
    ctx.obj_set_str(module, "draft", draft_fn);
    ctx.obj_set_str(module, "fieldValue", field_value);
    ctx.obj_set_str(module, "setFieldValue", set_field_value);
    ctx.obj_set_str(module, "notify", notify);
    ctx.obj_set_str(module, "theme", get_theme);
    ctx.obj_set_str(module, "viewport", get_viewport);
    ctx.obj_set_str(module, "dark", get_dark);
    host.register_module("@hobel/preview", module);
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
fn write_native_answer(
    path: Option<&std::path::Path>,
    payload: serde_json::Value,
) -> Result<u64, String> {
    use std::io::Write;
    let seq = ANSWER_SEQ.fetch_add(1, Ordering::Relaxed);
    let record = serde_json::json!({
        "seq": seq,
        "payload": payload,
    });
    let line = serde_json::to_string(&record).map_err(|e| e.to_string())?;
    if let Some(p) = path {
        if let Some(parent) = p.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let mut f = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(p)
            .map_err(|e| e.to_string())?;
        writeln!(f, "{line}").map_err(|e| e.to_string())?;
    } else {
        println!("{line}");
    }
    Ok(seq)
}
