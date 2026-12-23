#![allow(unsafe_code)]

mod api;

use std::collections::HashMap;
use std::ffi::c_void;
use std::ptr::{self, NonNull};
use std::sync::atomic::{AtomicI32, AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, SyncSender};
use std::sync::{Arc, LazyLock, Mutex, Weak};
use std::time::Duration;

use ndk_sys::*;
use hobel_core::machine::Attempt;

use crate::lock::lock;
use crate::native_surface::{ByteFrame, Orient};

use super::{CameraConfig, CameraFacing, Shared, machine::Failure, yuv};
use api::{Api, Owned, camera_status, media_status};

const YUV: i32 = AIMAGE_FORMATS::AIMAGE_FORMAT_YUV_420_888.0 as i32;
const FRAME_TIMEOUT: Duration = Duration::from_secs(5);

#[derive(Default)]
pub(super) struct Worker {
    opening: Arc<Mutex<()>>,
    active: Mutex<Option<(Attempt, SyncSender<()>)>>,
}

impl Worker {
    pub(super) fn stop(&self, attempt: Attempt) {
        let mut active = lock(&self.active);
        if active
            .as_ref()
            .is_some_and(|(current, _)| *current == attempt)
            && let Some((_, signal)) = active.take()
        {
            signal.try_send(()).ok();
        }
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        if let Some((_, signal)) = lock(&self.active).take() {
            signal.try_send(()).ok();
        }
    }
}

pub(super) fn start(shared: &Arc<Shared>, attempt: Attempt, config: CameraConfig) {
    let (signal, wake) = mpsc::sync_channel(1);
    {
        let mut current = lock(&shared.worker.active);
        if !shared.active(attempt) {
            return;
        }
        if let Some((_, previous)) = current.replace((attempt, signal.clone())) {
            previous.try_send(()).ok();
        }
    }
    let weak = Arc::downgrade(shared);
    let opening = shared.worker.opening.clone();
    if let Err(error) = std::thread::Builder::new()
        .name("hobel-camera".into())
        .spawn(move || {
            let result = {
                let _opening = lock(&opening);
                if !active(&weak, attempt) {
                    return;
                }
                run(&weak, attempt, config, signal, wake)
            };
            if let Err(error) = result
                && let Some(shared) = weak.upgrade()
            {
                shared.opened(attempt, Err(error));
            }
        })
    {
        shared.opened(
            attempt,
            Err(Failure::Failed(format!(
                "could not start camera worker: {error}"
            ))),
        );
    }
}

fn active(shared: &Weak<Shared>, attempt: Attempt) -> bool {
    shared.upgrade().is_some_and(|s| s.active(attempt))
}

fn run(
    shared: &Weak<Shared>,
    attempt: Attempt,
    config: CameraConfig,
    signal: SyncSender<()>,
    wake: Receiver<()>,
) -> Result<(), Failure> {
    let api = api::get().ok_or(Failure::Unsupported)?;
    let callbacks = Callbacks::new(signal);
    let camera = Camera::open(api, &callbacks, config)?;
    if !active(shared, attempt) {
        return Ok(());
    }
    let mut request_ptr = camera.request.ptr();
    // SAFETY: The worker owns the session and request, and no capture callbacks are registered.
    camera_status("starting repeating capture", unsafe {
        (api.repeating)(
            camera.session.ptr(),
            ptr::null_mut(),
            1,
            &mut request_ptr,
            ptr::null_mut(),
        )
    })?;

    let mut deadline = hobel_core::time::now() + FRAME_TIMEOUT;
    while active(shared, attempt) {
        if let Some(error) = callbacks.failure() {
            return Err(error);
        }
        let remaining = deadline.saturating_duration_since(hobel_core::time::now());
        if remaining.is_zero() {
            return Err(Failure::Failed(
                "Android camera stopped delivering frames".into(),
            ));
        }
        if wake.recv_timeout(remaining).is_err() {
            continue;
        }
        if !active(shared, attempt) {
            break;
        }
        if let Some(error) = callbacks.failure() {
            return Err(error);
        }
        let Some(frame) = camera.frame()? else {
            continue;
        };
        let Some(shared) = shared.upgrade() else {
            break;
        };
        deadline = hobel_core::time::now() + FRAME_TIMEOUT;
        shared.opened(attempt, Ok(()));
        if !shared
            .bytes(attempt, frame, camera.orient)
            .map_err(Failure::Failed)?
        {
            break;
        }
    }
    Ok(())
}

struct Signal {
    wake: SyncSender<()>,
    error: AtomicI32,
}

static CALLBACKS: LazyLock<Mutex<HashMap<usize, Arc<Signal>>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

struct Callbacks {
    id: usize,
    signal: Arc<Signal>,
}

impl Callbacks {
    fn new(wake: SyncSender<()>) -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(1);
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let signal = Arc::new(Signal {
            wake,
            error: AtomicI32::new(0),
        });
        lock(&CALLBACKS).insert(id, signal.clone());
        Self { id, signal }
    }

    fn context(&self) -> *mut c_void {
        ptr::without_provenance_mut(self.id)
    }

    fn failure(&self) -> Option<Failure> {
        match self.signal.error.load(Ordering::Acquire) {
            0 => None,
            -1 => Some(Failure::Failed("Android camera disconnected".into())),
            -2 => Some(Failure::Failed("Android camera session closed".into())),
            code if code == ERROR_CAMERA_DISABLED as i32 => Some(Failure::PermissionDenied),
            code => Some(Failure::Failed(format!(
                "Android camera device error {code}"
            ))),
        }
    }
}

impl Drop for Callbacks {
    fn drop(&mut self) {
        lock(&CALLBACKS).remove(&self.id);
    }
}

fn signal(context: *mut c_void, error: i32) {
    // The context is a key, not a Rust allocation the NDK could outlive.
    let callback = lock(&CALLBACKS).get(&context.addr()).cloned();
    if let Some(callback) = callback {
        if error != 0 {
            callback
                .error
                .compare_exchange(0, error, Ordering::Release, Ordering::Relaxed)
                .ok();
        }
        callback.wake.try_send(()).ok();
    }
}

extern "C" fn disconnected(context: *mut c_void, _: *mut ACameraDevice) {
    signal(context, -1);
}
extern "C" fn device_error(context: *mut c_void, _: *mut ACameraDevice, code: i32) {
    signal(context, code);
}
extern "C" fn closed(context: *mut c_void, _: *mut ACameraCaptureSession) {
    signal(context, -2);
}
extern "C" fn image_available(context: *mut c_void, _: *mut AImageReader) {
    signal(context, 0);
}

type DeviceClose = unsafe extern "C" fn(*mut ACameraDevice) -> camera_status_t;

struct Camera {
    session: Owned<ACameraCaptureSession>,
    _device: Owned<ACameraDevice, camera_status_t>,
    request: Owned<ACaptureRequest>,
    _target: Owned<ACameraOutputTarget>,
    reader: Owned<AImageReader>,
    api: &'static Api,
    size: [usize; 2],
    orient: Orient,
}

impl Camera {
    fn open(
        api: &'static Api,
        callbacks: &Callbacks,
        config: CameraConfig,
    ) -> Result<Self, Failure> {
        // SAFETY: All objects returned by the NDK stay owned by this worker. The API signatures
        // come from the NDK headers, and each output pointer is valid for the duration of its call.
        unsafe {
            let manager = Owned::new((api.manager_create)(), api.manager_delete, "camera manager")?;
            let mut ids = ptr::null_mut();
            camera_status("listing cameras", (api.ids)(manager.ptr(), &mut ids))?;
            let ids = Owned::new(ids, api.ids_delete, "camera ID list")?;
            let (id, size, fps, orient) = choose(api, &manager, &ids, config)?;

            let mut reader = ptr::null_mut();
            media_status(
                "creating image reader",
                (api.reader_new)(size[0] as i32, size[1] as i32, YUV, 3, &mut reader),
            )?;
            let reader = Owned::new(reader, api.reader_delete, "camera image reader")?;
            let mut listener = AImageReader_ImageListener {
                context: callbacks.context(),
                onImageAvailable: Some(image_available),
            };
            media_status(
                "installing image reader listener",
                (api.reader_listen)(reader.ptr(), &mut listener),
            )?;
            let mut window = ptr::null_mut();
            media_status(
                "getting camera output window",
                (api.reader_window)(reader.ptr(), &mut window),
            )?;
            let window = NonNull::new(window)
                .ok_or_else(|| Failure::Failed("camera image reader has no window".into()))?;

            let mut device = ptr::null_mut();
            let mut device_callbacks = ACameraDevice_StateCallbacks {
                context: callbacks.context(),
                onDisconnected: Some(disconnected),
                onError: Some(device_error),
            };
            camera_status(
                "opening camera",
                (api.open)(manager.ptr(), id, &mut device_callbacks, &mut device),
            )?;
            let device = Owned::new(device, api.device_close as DeviceClose, "camera device")?;

            let mut request = ptr::null_mut();
            camera_status(
                "creating preview request",
                (api.request)(
                    device.ptr(),
                    ACameraDevice_request_template::TEMPLATE_PREVIEW,
                    &mut request,
                ),
            )?;
            let request = Owned::new(request, api.request_free, "camera request")?;
            if let Some(range) = fps {
                camera_status(
                    "setting camera frame rate",
                    (api.set_i32)(
                        request.ptr(),
                        acamera_metadata_tag::ACAMERA_CONTROL_AE_TARGET_FPS_RANGE.0,
                        2,
                        range.as_ptr(),
                    ),
                )?;
            }
            let mut target = ptr::null_mut();
            camera_status(
                "creating preview target",
                (api.target)(window.as_ptr(), &mut target),
            )?;
            let target = Owned::new(target, api.target_free, "camera target")?;
            camera_status(
                "adding preview target",
                (api.add_target)(request.ptr(), target.ptr()),
            )?;

            let mut outputs = ptr::null_mut();
            camera_status("creating camera outputs", (api.outputs)(&mut outputs))?;
            let outputs = Owned::new(outputs, api.outputs_free, "camera outputs")?;
            let mut output = ptr::null_mut();
            camera_status(
                "creating camera output",
                (api.output)(window.as_ptr(), &mut output),
            )?;
            let output = Owned::new(output, api.output_free, "camera output")?;
            camera_status(
                "adding camera output",
                (api.add_output)(outputs.ptr(), output.ptr()),
            )?;
            let mut session = ptr::null_mut();
            let session_callbacks = ACameraCaptureSession_stateCallbacks {
                context: callbacks.context(),
                onClosed: Some(closed),
                onReady: None,
                onActive: None,
            };
            camera_status(
                "creating camera session",
                (api.session)(
                    device.ptr(),
                    outputs.ptr(),
                    &session_callbacks,
                    &mut session,
                ),
            )?;
            let session = Owned::new(session, api.session_close, "camera session")?;
            Ok(Self {
                session,
                _device: device,
                request,
                _target: target,
                reader,
                api,
                size,
                orient,
            })
        }
    }

    fn frame(&self) -> Result<Option<ByteFrame>, Failure> {
        let mut image = ptr::null_mut();
        // SAFETY: Only the worker acquires images; all acquired images are returned before reader deletion.
        unsafe {
            let status = (self.api.latest)(self.reader.ptr(), &mut image);
            if status == media_status_t::AMEDIA_IMGREADER_NO_BUFFER_AVAILABLE {
                return Ok(None);
            }
            media_status("acquiring camera image", status)?;
            let image = Owned::new(image, self.api.image_delete, "camera image")?;
            let planes = [
                plane(self.api, &image, 0)?,
                plane(self.api, &image, 1)?,
                plane(self.api, &image, 2)?,
            ];
            yuv::bgra(self.size, planes)
                .map(Some)
                .ok_or_else(|| Failure::Failed("invalid Android camera planes".into()))
        }
    }
}

type Choice = (
    *const std::ffi::c_char,
    [usize; 2],
    Option<[i32; 2]>,
    Orient,
);

unsafe fn choose(
    api: &Api,
    manager: &Owned<ACameraManager>,
    ids: &Owned<ACameraIdList>,
    config: CameraConfig,
) -> Result<Choice, Failure> {
    let wanted = match config.facing {
        CameraFacing::Back => acamera_metadata_enum_acamera_lens_facing::ACAMERA_LENS_FACING_BACK.0,
        CameraFacing::Front => {
            acamera_metadata_enum_acamera_lens_facing::ACAMERA_LENS_FACING_FRONT.0
        }
    } as u8;
    // SAFETY: The camera list owns its ID array and every string until ids is dropped.
    unsafe {
        let list = &*ids.ptr();
        for n in 0..list.numCameras {
            let id = *list.cameraIds.add(n as usize);
            let mut raw = ptr::null_mut();
            camera_status(
                "reading camera characteristics",
                (api.characteristics)(manager.ptr(), id, &mut raw),
            )?;
            let info = Owned::new(raw, api.metadata_free, "camera characteristics")?;
            if let Some(entry) = entry(api, &info, acamera_metadata_tag::ACAMERA_LENS_FACING)
                && entry.count == 1
                && entry.type_ == ACAMERA_TYPE_BYTE as u8
                && !entry.data.u8_.is_null()
                && *entry.data.u8_ == wanted
            {
                let sizes = metadata_i32(
                    api,
                    &info,
                    acamera_metadata_tag::ACAMERA_SCALER_AVAILABLE_STREAM_CONFIGURATIONS,
                );
                let size = sizes
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .filter(|v| {
                        v[0] == YUV
                            && v[3] == 0
                            && (1..=16384).contains(&v[1])
                            && (1..=16384).contains(&v[2])
                    })
                    .map(|v| [v[1] as usize, v[2] as usize])
                    .min_by_key(|v| {
                        v[0].abs_diff(config.width as usize) + v[1].abs_diff(config.height as usize)
                    });
                if let Some(size) = size {
                    let fps = config.fps as i32;
                    let range = metadata_i32(
                        api,
                        &info,
                        acamera_metadata_tag::ACAMERA_CONTROL_AE_AVAILABLE_TARGET_FPS_RANGES,
                    )
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .copied()
                    .min_by_key(|r| (r[1].abs_diff(fps), r[0].abs_diff(fps)));
                    let rotation =
                        metadata_i32(api, &info, acamera_metadata_tag::ACAMERA_SENSOR_ORIENTATION)
                            .first()
                            .copied();
                    let orient = match rotation {
                        Some(90) => Orient([0, 1, -1, 0]),
                        Some(180) => Orient([-1, 0, 0, -1]),
                        Some(270) => Orient([0, -1, 1, 0]),
                        _ => Orient::UP,
                    };
                    return Ok((id, size, range, orient));
                }
            }
        }
    }
    Err(Failure::Unsupported)
}

unsafe fn entry(
    api: &Api,
    info: &Owned<ACameraMetadata>,
    tag: acamera_metadata_tag,
) -> Option<ACameraMetadata_const_entry> {
    let mut entry = std::mem::MaybeUninit::uninit();
    // SAFETY: info is live, and success initializes the out parameter.
    unsafe {
        ((api.metadata)(info.ptr(), tag.0, entry.as_mut_ptr()).0 == 0).then(|| entry.assume_init())
    }
}

unsafe fn metadata_i32<'a>(
    api: &Api,
    info: &'a Owned<ACameraMetadata>,
    tag: acamera_metadata_tag,
) -> &'a [i32] {
    // SAFETY: These metadata tags contain i32 arrays borrowed from info.
    unsafe {
        let Some(entry) = entry(api, info, tag) else {
            return &[];
        };
        if entry.count == 0 || entry.type_ != ACAMERA_TYPE_INT32 as u8 || entry.data.i32_.is_null()
        {
            return &[];
        }
        std::slice::from_raw_parts(entry.data.i32_, entry.count as usize)
    }
}

unsafe fn plane<'a>(
    api: &Api,
    image: &'a Owned<AImage>,
    plane: i32,
) -> Result<yuv::Plane<'a>, Failure> {
    let (mut data, mut size, mut row, mut pixel) = (ptr::null_mut(), 0, 0, 0);
    // SAFETY: The image is live and the plane bytes stay valid until its return to the reader.
    unsafe {
        media_status(
            "reading camera plane",
            (api.plane_data)(image.ptr(), plane, &mut data, &mut size),
        )?;
        media_status(
            "reading camera row stride",
            (api.row_stride)(image.ptr(), plane, &mut row),
        )?;
        media_status(
            "reading camera pixel stride",
            (api.pixel_stride)(image.ptr(), plane, &mut pixel),
        )?;
        if data.is_null() || size <= 0 || row <= 0 || pixel <= 0 {
            return Err(Failure::Failed(
                "Android camera returned an empty plane".into(),
            ));
        }
        Ok(yuv::Plane {
            data: std::slice::from_raw_parts(data, size as usize),
            row: row as usize,
            pixel: pixel as usize,
        })
    }
}
