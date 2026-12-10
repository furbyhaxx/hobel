use jni_sys::{jint, JNIEnv, JNI_OK};

pub(super) struct LocalFrame(*mut JNIEnv);

impl LocalFrame {
    pub(super) unsafe fn new(env: *mut JNIEnv, capacity: jint) -> Option<Self> {
        // SAFETY: The caller holds an attached environment on this thread.
        unsafe {
            let status = ((**env).PushLocalFrame?)(env, capacity);
            let failed = super::jni_clear_exception(env);
            (status == JNI_OK && !failed).then(|| Self(env))
        }
    }
}

impl Drop for LocalFrame {
    fn drop(&mut self) {
        // SAFETY: Self owns this thread's local frame.
        unsafe {
            if let Some(pop) = (**self.0).PopLocalFrame {
                pop(self.0, std::ptr::null_mut());
            }
        }
    }
}
