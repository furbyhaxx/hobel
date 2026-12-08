use std::ffi::{CStr, c_char, c_void};
use std::ptr::NonNull;
use std::sync::OnceLock;

use ndk_sys::*;

use super::Failure;

macro_rules! symbols {
    ($($lib:ident => { $($field:ident: fn($($arg:ty),*) $(-> $ret:ty)? = $name:ident),+ $(,)? }),+ $(,)?) => {
        pub(super) struct Api {
            $($(pub(super) $field: unsafe extern "C" fn($($arg),*) $(-> $ret)?,)+)+
        }

        fn load() -> Option<Api> {
            // SAFETY: Symbol types match the NDK's C signatures; the handles stay loaded.
            unsafe {
                $(let $lib = Library::open(concat!("lib", stringify!($lib), ".so\0"))?;)+
                let api = Api { $($($field: $lib.symbol(concat!(stringify!($name), "\0"))?,)+)+ };
                $(std::mem::forget($lib);)+
                Some(api)
            }
        }
    }
}

symbols! {
    camera2ndk => {
        manager_create: fn() -> *mut ACameraManager = ACameraManager_create,
        manager_delete: fn(*mut ACameraManager) = ACameraManager_delete,
        ids: fn(*mut ACameraManager, *mut *mut ACameraIdList) -> camera_status_t = ACameraManager_getCameraIdList,
        ids_delete: fn(*mut ACameraIdList) = ACameraManager_deleteCameraIdList,
        characteristics: fn(*mut ACameraManager, *const c_char, *mut *mut ACameraMetadata) -> camera_status_t = ACameraManager_getCameraCharacteristics,
        metadata: fn(*const ACameraMetadata, u32, *mut ACameraMetadata_const_entry) -> camera_status_t = ACameraMetadata_getConstEntry,
        metadata_free: fn(*mut ACameraMetadata) = ACameraMetadata_free,
        open: fn(*mut ACameraManager, *const c_char, *mut ACameraDevice_StateCallbacks, *mut *mut ACameraDevice) -> camera_status_t = ACameraManager_openCamera,
        device_close: fn(*mut ACameraDevice) -> camera_status_t = ACameraDevice_close,
        request: fn(*const ACameraDevice, ACameraDevice_request_template, *mut *mut ACaptureRequest) -> camera_status_t = ACameraDevice_createCaptureRequest,
        request_free: fn(*mut ACaptureRequest) = ACaptureRequest_free,
        set_i32: fn(*mut ACaptureRequest, u32, u32, *const i32) -> camera_status_t = ACaptureRequest_setEntry_i32,
        target: fn(*mut ANativeWindow, *mut *mut ACameraOutputTarget) -> camera_status_t = ACameraOutputTarget_create,
        target_free: fn(*mut ACameraOutputTarget) = ACameraOutputTarget_free,
        add_target: fn(*mut ACaptureRequest, *const ACameraOutputTarget) -> camera_status_t = ACaptureRequest_addTarget,
        output: fn(*mut ANativeWindow, *mut *mut ACaptureSessionOutput) -> camera_status_t = ACaptureSessionOutput_create,
        output_free: fn(*mut ACaptureSessionOutput) = ACaptureSessionOutput_free,
        outputs: fn(*mut *mut ACaptureSessionOutputContainer) -> camera_status_t = ACaptureSessionOutputContainer_create,
        outputs_free: fn(*mut ACaptureSessionOutputContainer) = ACaptureSessionOutputContainer_free,
        add_output: fn(*mut ACaptureSessionOutputContainer, *const ACaptureSessionOutput) -> camera_status_t = ACaptureSessionOutputContainer_add,
        session: fn(*mut ACameraDevice, *const ACaptureSessionOutputContainer, *const ACameraCaptureSession_stateCallbacks, *mut *mut ACameraCaptureSession) -> camera_status_t = ACameraDevice_createCaptureSession,
        session_close: fn(*mut ACameraCaptureSession) = ACameraCaptureSession_close,
        repeating: fn(*mut ACameraCaptureSession, *mut ACameraCaptureSession_captureCallbacks, i32, *mut *mut ACaptureRequest, *mut i32) -> camera_status_t = ACameraCaptureSession_setRepeatingRequest,
    },
    mediandk => {
        reader_new: fn(i32, i32, i32, i32, *mut *mut AImageReader) -> media_status_t = AImageReader_new,
        reader_delete: fn(*mut AImageReader) = AImageReader_delete,
        reader_window: fn(*mut AImageReader, *mut *mut ANativeWindow) -> media_status_t = AImageReader_getWindow,
        reader_listen: fn(*mut AImageReader, *mut AImageReader_ImageListener) -> media_status_t = AImageReader_setImageListener,
        latest: fn(*mut AImageReader, *mut *mut AImage) -> media_status_t = AImageReader_acquireLatestImage,
        image_delete: fn(*mut AImage) = AImage_delete,
        plane_data: fn(*const AImage, i32, *mut *mut u8, *mut i32) -> media_status_t = AImage_getPlaneData,
        row_stride: fn(*const AImage, i32, *mut i32) -> media_status_t = AImage_getPlaneRowStride,
        pixel_stride: fn(*const AImage, i32, *mut i32) -> media_status_t = AImage_getPlanePixelStride,
    },
}

pub(super) fn get() -> Option<&'static Api> {
    static API: OnceLock<Option<Api>> = OnceLock::new();
    API.get_or_init(load).as_ref()
}

struct Library(NonNull<c_void>);

impl Library {
    fn open(name: &str) -> Option<Self> {
        let name = CStr::from_bytes_with_nul(name.as_bytes()).ok()?;
        // SAFETY: The library name is a NUL-terminated string.
        NonNull::new(unsafe { libc::dlopen(name.as_ptr(), libc::RTLD_NOW | libc::RTLD_LOCAL) })
            .map(Self)
    }

    unsafe fn symbol<F: Copy>(&self, name: &str) -> Option<F> {
        let name = CStr::from_bytes_with_nul(name.as_bytes()).ok()?;
        // SAFETY: The handle is live and the symbol name is NUL-terminated.
        let ptr = NonNull::new(unsafe { libc::dlsym(self.0.as_ptr(), name.as_ptr()) })?.as_ptr();
        debug_assert_eq!(size_of::<F>(), size_of::<*mut c_void>());
        // SAFETY: The caller supplies the function's exact C ABI type.
        Some(unsafe { std::mem::transmute_copy(&ptr) })
    }
}

impl Drop for Library {
    fn drop(&mut self) {
        // SAFETY: This handle is from dlopen and no function table was published.
        unsafe {
            libc::dlclose(self.0.as_ptr());
        }
    }
}

pub(super) struct Owned<T, R = ()>(NonNull<T>, unsafe extern "C" fn(*mut T) -> R);

impl<T, R> Owned<T, R> {
    pub(super) unsafe fn new(
        raw: *mut T,
        free: unsafe extern "C" fn(*mut T) -> R,
        name: &str,
    ) -> Result<Self, Failure> {
        NonNull::new(raw)
            .map(|raw| Self(raw, free))
            .ok_or_else(|| Failure::Failed(format!("Android returned no {name}")))
    }

    pub(super) fn ptr(&self) -> *mut T {
        self.0.as_ptr()
    }
}

impl<T, R> Drop for Owned<T, R> {
    fn drop(&mut self) {
        // SAFETY: new takes ownership of a live NDK object and its corresponding destructor.
        unsafe { (self.1)(self.ptr()) };
    }
}

pub(super) fn camera_status(operation: &str, status: camera_status_t) -> Result<(), Failure> {
    match status {
        camera_status_t::ACAMERA_OK => Ok(()),
        camera_status_t::ACAMERA_ERROR_PERMISSION_DENIED
        | camera_status_t::ACAMERA_ERROR_CAMERA_DISABLED => Err(Failure::PermissionDenied),
        _ => Err(Failure::Failed(format!(
            "{operation}: Android camera status {}",
            status.0
        ))),
    }
}

pub(super) fn media_status(operation: &str, status: media_status_t) -> Result<(), Failure> {
    crate::media_ndk::status(operation, status).map_err(Failure::Failed)
}
