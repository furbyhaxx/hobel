//! Android's CPU-readable YUV surface, backed by an NDK ImageReader.

#![allow(unsafe_code)]

use super::yuv::{self, Crop, Plane};
use crate::media_ndk::{Codec, Format as MediaFormat, status};
use crate::native_surface::{ByteFrame, ColorInfo, Format, Orient};
use ndk_sys::*;
use hobel_core::time;
use std::ptr::{self, NonNull};
use std::thread;
use std::time::Duration;

pub(super) struct Images(NonNull<AImageReader>);
struct Image(NonNull<AImage>);

// SAFETY: The image reader's public API is thread-safe; this wrapper moves its sole owner
// without in-flight operations and never hands images to another thread.
unsafe impl Send for Images {}

impl Images {
    pub(super) fn new(width: i32, height: i32) -> Result<Self, String> {
        if !(1..=8192).contains(&width) || !(1..=8192).contains(&height) {
            return Err("Android video dimensions are out of range".into());
        }
        let mut raw = ptr::null_mut();
        // SAFETY: Width, height and maxImages are positive; `raw` is a writable output.
        status("creating Android video image reader", unsafe {
            AImageReader_new(width, height, AIMAGE_FORMATS::AIMAGE_FORMAT_YUV_420_888.0 as i32, 2, &mut raw)
        })?;
        Ok(Self(NonNull::new(raw).ok_or("Android did not return a video image reader")?))
    }

    pub(super) fn decode_surface(&self, format: &MediaFormat) -> Result<Codec, String> {
        let mut window = ptr::null_mut();
        // SAFETY: The reader owns its native window for its lifetime.
        status("getting Android video surface", unsafe { AImageReader_getWindow(self.0.as_ptr(), &mut window) })?;
        if window.is_null() { return Err("Android image reader returned no video surface".into()); }
        // SAFETY: The codec takes a native-window reference when configured. The decoder
        // also owns this Images and drops the codec before the reader disconnects.
        unsafe { Codec::decoder(format, window) }
    }

    pub(super) fn frame(&mut self, format: Format, color: ColorInfo, orient: Orient) -> Result<ByteFrame, String> {
        let deadline = time::now() + Duration::from_millis(500);
        loop {
            let mut raw = ptr::null_mut();
            // SAFETY: The reader is live and raw is a writable output. Only success transfers an image.
            let result = unsafe { AImageReader_acquireNextImage(self.0.as_ptr(), &mut raw) };
            if result != media_status_t::AMEDIA_IMGREADER_NO_BUFFER_AVAILABLE {
                status("acquiring Android decoded image", result)?;
                let image = Image(NonNull::new(raw).ok_or("Android returned no decoded image")?);
                return image.frame(format, color, orient);
            }
            if time::now() >= deadline { return Err("Android video codec did not submit an image".into()); }
            thread::sleep(Duration::from_millis(1));
        }
    }
}

impl Drop for Images {
    fn drop(&mut self) {
        // SAFETY: The reader is owned, with no outstanding images or callbacks.
        unsafe { AImageReader_delete(self.0.as_ptr()) };
    }
}

impl Image {
    fn plane(&self, index: i32) -> Result<Plane<'_>, String> {
        let (mut data, mut len, mut row, mut pixel) = (ptr::null_mut(), 0, 0, 0);
        // SAFETY: The image remains live for the returned plane's borrow, and out-parameters are writable.
        unsafe {
            let raw = self.0.as_ptr();
            status("reading Android video plane", AImage_getPlaneData(raw, index, &mut data, &mut len))?;
            status("reading Android video row stride", AImage_getPlaneRowStride(raw, index, &mut row))?;
            status("reading Android video pixel stride", AImage_getPlanePixelStride(raw, index, &mut pixel))?;
            if len <= 0 || row <= 0 || pixel <= 0 || data.is_null() { return Err("Android returned an empty video plane".into()); }
            Ok(Plane { data: std::slice::from_raw_parts(data, len as usize), row: row as usize, pixel: pixel as usize })
        }
    }

    fn frame(&self, format: Format, color: ColorInfo, orient: Orient) -> Result<ByteFrame, String> {
        let mut rect = AImageCropRect { left: 0, top: 0, right: 0, bottom: 0 };
        // SAFETY: The image is live and `rect` is a writable output.
        status("reading Android decoded video crop", unsafe { AImage_getCropRect(self.0.as_ptr(), &mut rect) })?;
        if rect.right <= rect.left || rect.bottom <= rect.top {
            return Err("Android returned an empty video crop".into());
        }
        let crop = Crop {
            left: usize::try_from(rect.left).map_err(|_| "negative Android video crop")?,
            top: usize::try_from(rect.top).map_err(|_| "negative Android video crop")?,
            width: rect.right.abs_diff(rect.left),
            height: rect.bottom.abs_diff(rect.top),
        };
        yuv::pack(crop, [self.plane(0)?, self.plane(1)?, self.plane(2)?], format, color, orient)
    }
}

impl Drop for Image {
    fn drop(&mut self) {
        // SAFETY: This is the unique owner of the acquired image and no planes are borrowed.
        unsafe { AImage_delete(self.0.as_ptr()) };
    }
}
