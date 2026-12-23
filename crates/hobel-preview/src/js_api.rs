//! The `@hobel/preview` JS module every surface's VM gets (`submit`, `draft`, `notify`, `state`,
//! `fieldValue`, `setFieldValue`, `theme`, `viewport`, `dark`, `device`), backed by the
//! surface's [`PreviewHost`], widget store, theme, and viewport.

use std::cell::RefCell;
use std::rc::Rc;

use hobel_script::{Data, Val};

use crate::store::WidgetStore;
use crate::surface::{HostReply, PreviewHost, Viewport};
use crate::theme::PreviewTheme;

const NO_HOST: &str = "this preview surface has no host to receive it";

/// What `@hobel/preview` reads and calls, shared with the surface that owns the VM.
#[derive(Clone)]
pub(crate) struct PreviewModuleEnv {
    pub(crate) tokens: crate::tokens::SharedTokens,
    pub(crate) theme: Rc<RefCell<PreviewTheme>>,
    pub(crate) viewport: Rc<RefCell<Viewport>>,
    pub(crate) store: WidgetStore,
    pub(crate) host: Option<Rc<dyn PreviewHost>>,
}

fn first_arg_json(ctx: &mut hobel_script::HostCtx<'_>, args: &[Val]) -> serde_json::Value {
    args.first()
        .copied()
        .map(|v| Data::from_val(ctx, v))
        .unwrap_or(Data::Nil)
        .to_json()
}

/// Registers `@hobel/preview`, the only host module a surface's scripts can `require`.
pub(crate) fn install_preview_module(
    host: &mut hobel_script::Host<'_>,
    env: &PreviewModuleEnv,
) -> hobel_script::JsResult<()> {
    let submit_host = env.host.clone();
    let submit_fn = host.async_function("submit", move |ctx, args, done| {
        let payload = first_arg_json(ctx, &args);
        match &submit_host {
            Some(h) => h.submit(payload, HostReply::new(done)),
            None => done.reject(NO_HOST),
        }
        Ok(())
    })?;

    let draft_host = env.host.clone();
    let draft_fn = host.async_function("draft", move |ctx, args, done| {
        let payload = first_arg_json(ctx, &args);
        match &draft_host {
            Some(h) => h.draft(payload, HostReply::new(done)),
            None => done.reject(NO_HOST),
        }
        Ok(())
    })?;

    let ctx = host.ctx();
    let store_read = env.store.clone();
    let field_value = ctx.new_local_fn("fieldValue", move |ctx, args| {
        let key = ctx.as_str(args.get(0)).unwrap_or_default();
        let val = store_read.text(&key);
        Ok(ctx.new_str(&val))
    });
    let store_write = env.store.clone();
    let set_field_value = ctx.new_local_fn("setFieldValue", move |ctx, args| {
        let key = ctx.as_str(args.get(0)).unwrap_or_default();
        let val = ctx.as_str(args.get(1)).unwrap_or_default();
        if !key.is_empty() {
            store_write.set_text(&key, val);
        }
        Ok(Val::UNDEFINED)
    });
    let notify_host = env.host.clone();
    let notify = ctx.new_local_fn("notify", move |ctx, args| {
        let msg = ctx.format_val(args.get(0));
        if let Some(h) = &notify_host {
            h.notify(&msg);
        }
        Ok(Val::UNDEFINED)
    });
    let state_host = env.host.clone();
    let get_state = ctx.new_local_fn("state", move |ctx, _| {
        Ok(match state_host.as_ref().and_then(|h| h.state()) {
            Some(name) => ctx.new_str(&name),
            None => Val::NULL,
        })
    });
    let theme_ref = Rc::clone(&env.theme);
    let get_theme = ctx.new_local_fn("theme", move |ctx, _| {
        let name = theme_ref.borrow().as_str().to_owned();
        Ok(ctx.new_str(&name))
    });
    let vp_ref = Rc::clone(&env.viewport);
    let get_viewport = ctx.new_local_fn("viewport", move |ctx, _| {
        let name = vp_ref.borrow().platform.as_str();
        Ok(ctx.new_str(name))
    });
    let dark_ref = Rc::clone(&env.viewport);
    let get_dark = ctx.new_local_fn("dark", move |_ctx, _| Ok(Val::bool(dark_ref.borrow().dark)));
    let device_ref = Rc::clone(&env.viewport);
    let get_device = ctx.new_local_fn("device", move |ctx, _| {
        let vp = *device_ref.borrow();
        let device = Data::Map(
            [
                ("width", Data::Number(f64::from(vp.w))),
                ("height", Data::Number(f64::from(vp.h))),
                ("scale", Data::Number(f64::from(vp.scale))),
                ("platform", Data::String(vp.platform.as_str().to_owned())),
                ("dark", Data::Bool(vp.dark)),
                ("textScale", Data::Number(f64::from(vp.text_scale))),
                (
                    "safeArea",
                    Data::List(
                        vp.safe_area
                            .iter()
                            .map(|&v| Data::Number(f64::from(v)))
                            .collect(),
                    ),
                ),
            ]
            .into_iter()
            .map(|(k, v)| (k.to_owned(), v))
            .collect(),
        );
        Ok(device.to_val(ctx))
    });

    let tokens = Rc::clone(&env.tokens);
    let viewport = Rc::clone(&env.viewport);
    let get_token = ctx.new_local_fn("token", move |ctx, args| {
        let Some(key) = ctx.as_str(args.get(0)) else {
            return Ok(Val::UNDEFINED);
        };
        let tokens = tokens.borrow();
        let mode = tokens.mode(viewport.borrow().dark);
        Ok(mode
            .values
            .get(&key)
            .map_or(Val::UNDEFINED, |value| value.to_val(ctx)))
    });
    let module = ctx.new_object(11);
    ctx.obj_set_str(module, "token", get_token);
    ctx.obj_set_str(module, "submit", submit_fn);
    ctx.obj_set_str(module, "draft", draft_fn);
    ctx.obj_set_str(module, "fieldValue", field_value);
    ctx.obj_set_str(module, "setFieldValue", set_field_value);
    ctx.obj_set_str(module, "notify", notify);
    ctx.obj_set_str(module, "state", get_state);
    ctx.obj_set_str(module, "theme", get_theme);
    ctx.obj_set_str(module, "viewport", get_viewport);
    ctx.obj_set_str(module, "dark", get_dark);
    ctx.obj_set_str(module, "device", get_device);
    host.register_module("@hobel/preview", module);
    Ok(())
}
