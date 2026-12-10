use super::{ShareRequest, ShareResult};

pub(super) fn is_supported() -> bool {
    crate::platform::android::bridge::share_available()
}

pub(super) fn share(request: ShareRequest, reply: impl FnOnce(ShareResult) + 'static) {
    if !request.attachments().is_empty() {
        crate::platform::android::bridge::sharing::share_files(request, reply);
        return;
    }
    let result = match crate::platform::android::bridge::share_text(
        request.text_content(),
        request.title_text(),
        request.subject_text(),
    ) {
        Ok(()) => ShareResult::Shared,
        Err(None) => ShareResult::Unsupported,
        Err(Some(msg)) => ShareResult::Failed(msg),
    };
    reply(result);
}
