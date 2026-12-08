use std::{ffi::c_void, ptr};

use ffmpeg_next::{self as ffmpeg, Packet, ffi, packet::Mut};
use windows::{Win32::Graphics::Direct3D11::*, core::Interface};

use crate::{Result, check, gpu::{LatestFrame, Nv12Converter}};

// Awal struct dari libavutil/hwcontext_d3d11va.h (tidak ada di binding).
#[repr(C)]
struct D3d11Device {
    device: *mut c_void,
}

#[repr(C)]
struct D3d11Frames {
    texture: *mut c_void,
    bind_flags: u32,
    misc_flags: u32,
}

pub struct VideoEncoder {
    pub(crate) context: *mut ffi::AVCodecContext,
    converter: Nv12Converter,
}

impl VideoEncoder {
    pub fn new(source: &LatestFrame, fps: i32) -> Result<Self> {
        // NV12 butuh ukuran genap.
        let (width, height) = (source.width & !1, source.height & !1);
        let converter = Nv12Converter::new(source, width, height)?;
        // Aman: semua pointer FFmpeg diperiksa sebelum dipakai; context dibebaskan di Drop.
        unsafe {
            let codec = ffi::avcodec_find_encoder_by_name(c"h264_nvenc".as_ptr());
            let encoder = Self { context: ffi::avcodec_alloc_context3(codec), converter };
            let context = encoder.context;
            if codec.is_null() || context.is_null() {
                return Err("h264_nvenc tidak tersedia".into());
            }

            (*context).width = width as i32;
            (*context).height = height as i32;
            (*context).pix_fmt = ffi::AVPixelFormat::AV_PIX_FMT_D3D11;
            (*context).time_base = ffi::AVRational { num: 1, den: fps };
            (*context).framerate = ffi::AVRational { num: fps, den: 1 };
            (*context).gop_size = fps * 2;
            (*context).bit_rate = 0;
            (*context).flags |= ffi::AV_CODEC_FLAG_GLOBAL_HEADER as i32;
            (*context).colorspace = ffi::AVColorSpace::AVCOL_SPC_BT709;
            (*context).color_primaries = ffi::AVColorPrimaries::AVCOL_PRI_BT709;
            (*context).color_trc = ffi::AVColorTransferCharacteristic::AVCOL_TRC_BT709;
            (*context).color_range = ffi::AVColorRange::AVCOL_RANGE_MPEG;
            (*context).chroma_sample_location = ffi::AVChromaLocation::AVCHROMA_LOC_LEFT;
            (*context).hw_frames_ctx = frame_pool(source, width, height)?;

            for (key, value) in [(c"preset", c"p5"), (c"tune", c"hq"), (c"rc", c"vbr"), (c"cq", c"19")] {
                check(ffi::av_opt_set((*context).priv_data, key.as_ptr(), value.as_ptr(), 0))?;
            }
            check(ffi::avcodec_open2(context, codec, ptr::null_mut()))?;
            Ok(encoder)
        }
    }

    pub fn encode(
        &mut self,
        pts: i64,
        sink: impl FnMut(Packet) -> Result<()>,
    ) -> Result<()> {
        // Aman: frame berasal dari pool D3D11, data[0] adalah texture NV12.
        unsafe {
            let mut frame = ffi::av_frame_alloc();
            let sent = (|| {
                check(ffi::av_hwframe_get_buffer((*self.context).hw_frames_ctx, frame, 0))?;
                let raw: *mut c_void = (*frame).data[0].cast();
                let target = ID3D11Texture2D::from_raw_borrowed(&raw).ok_or("texture kosong")?;
                self.converter.convert(target)?;
                (*frame).pts = pts;
                check(ffi::avcodec_send_frame(self.context, frame))
            })();
            ffi::av_frame_free(&mut frame);
            sent?;
        }
        self.drain(sink)
    }

    pub fn finish(&mut self, sink: impl FnMut(Packet) -> Result<()>) -> Result<()> {
        // Aman: frame null berarti flush.
        check(unsafe { ffi::avcodec_send_frame(self.context, ptr::null()) })?;
        self.drain(sink)
    }

    fn drain(&mut self, mut sink: impl FnMut(Packet) -> Result<()>) -> Result<()> {
        loop {
            let mut packet = Packet::empty();
            // Aman: context terbuka dan packet valid.
            let code = unsafe { ffi::avcodec_receive_packet(self.context, packet.as_mut_ptr()) };
            if code >= 0 {
                sink(packet)?;
                continue;
            }
            return match ffmpeg::Error::from(code) {
                ffmpeg::Error::Eof => Ok(()),
                ffmpeg::Error::Other { errno: ffmpeg::util::error::EAGAIN } => Ok(()),
                error => Err(error.into()),
            };
        }
    }
}

impl Drop for VideoEncoder {
    fn drop(&mut self) {
        // Aman: ikut melepas hw_frames_ctx.
        unsafe { ffi::avcodec_free_context(&mut self.context) };
    }
}

/// Pool texture NV12 di device yang sama dengan capture.
fn frame_pool(source: &LatestFrame, width: u32, height: u32) -> Result<*mut ffi::AVBufferRef> {
    // Aman: layout struct D3D11 sesuai header; referensi device dimiliki FFmpeg.
    unsafe {
        let mut device = ffi::av_hwdevice_ctx_alloc(ffi::AVHWDeviceType::AV_HWDEVICE_TYPE_D3D11VA);
        if device.is_null() {
            return Err("gagal membuat device FFmpeg".into());
        }
        let info = (*device).data as *mut ffi::AVHWDeviceContext;
        (*((*info).hwctx as *mut D3d11Device)).device = source.device.clone().into_raw();

        let frames = check(ffi::av_hwdevice_ctx_init(device))
            .map(|_| ffi::av_hwframe_ctx_alloc(device));
        ffi::av_buffer_unref(&mut device);
        let mut frames = frames?;
        if frames.is_null() {
            return Err("gagal membuat pool frame".into());
        }

        let info = (*frames).data as *mut ffi::AVHWFramesContext;
        (*info).format = ffi::AVPixelFormat::AV_PIX_FMT_D3D11;
        (*info).sw_format = ffi::AVPixelFormat::AV_PIX_FMT_NV12;
        (*info).width = width as i32;
        (*info).height = height as i32;
        (*((*info).hwctx as *mut D3d11Frames)).bind_flags = D3D11_BIND_RENDER_TARGET.0 as u32;

        if let Err(error) = check(ffi::av_hwframe_ctx_init(frames)) {
            ffi::av_buffer_unref(&mut frames);
            return Err(error);
        }
        Ok(frames)
    }
}