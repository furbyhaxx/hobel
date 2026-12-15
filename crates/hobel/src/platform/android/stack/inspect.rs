use crate::runtime::inspector::{AndroidMessage, AndroidServer, TcpConfig};

use super::PageStack;

impl PageStack {
    pub(in super::super) fn start_inspector(
        &mut self,
        config: TcpConfig,
        wake: impl Fn() -> bool + Send + Sync + 'static,
    ) {
        if self.inspector.is_some() {
            return;
        }
        match AndroidServer::start_tcp(config.port.get(), config.token, wake) {
            Ok(server) => self.inspector = Some(server),
            Err(err) => eprintln!("hobel inspect: {err}"),
        }
    }

    pub(in super::super) fn inspect_request(&mut self) -> bool {
        let Some(message) = self
            .inspector
            .as_ref()
            .and_then(|server| server.inbox.try_recv().ok())
        else {
            return false;
        };
        if let AndroidMessage::Closed(id) = message {
            let top = self.visible_stack.last().copied();
            let mut redraw = false;
            for (index, page) in self.slots.iter_mut().enumerate() {
                if let Some(rt) = page.as_mut().and_then(|page| page.inspector_runtime())
                    && rt.inspect_disconnect(id)
                {
                    rt.invalidate();
                    redraw |= top == Some(index);
                }
            }
            return redraw;
        }
        let mut redraw = false;
        let mut message = Some(message);
        if let Some(page) = self.top_page_mut() {
            page.with_core(&mut |rt, app| {
                if let Some(message) = message.take() {
                    redraw = rt.inspect_message(app, message);
                    if redraw { rt.invalidate(); }
                }
            });
        }
        redraw
    }
}
