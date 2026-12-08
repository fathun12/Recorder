use std::{ptr, slice};

use ffmpeg_next::{Packet, ffi};
use recorder_core::clock::{CHANNELS, SAMPLE_RATE};

use crate::{Result, check};

const FORMAT: ffi::AVSampleFormat = ffi::AVSampleFormat::AV_SAMPLE_FMT_FLTP;

pub struct AudioEncoder {
    pub(crate) context: *mut ffi::AVCodecContext,
    pending: Vec<f32>,
    next_pts: i64,
}

impl AudioEncoder {
    pub fn new() -> Result<Self> {
        // Aman: pointer diperiksa sebelum dipakai; context dibebaskan di Drop.
        unsafe {
            let codec = ffi::avcodec_find_encoder_by_name(c"aac".as_ptr());
            let encoder = Self {
                context: ffi::avcodec_alloc_context3(codec),
                pending: Vec::new(),
                next_pts: 0,
            };
            let context = encoder.context;
            if codec.is_null() || context.is_null() {
                return Err("AAC encoder not available".into());
            }
            (*context).sample_fmt = FORMAT;
            (*context).sample_rate = SAMPLE_RATE as i32;
            ffi::av_channel_layout_default(&mut (*context).ch_layout, CHANNELS as i32);
            (*context).bit_rate = 192_000;
            (*context).time_base = ffi::AVRational { num: 1, den: SAMPLE_RATE as i32 };
            (*context).flags |= ffi::AV_CODEC_FLAG_GLOBAL_HEADER as i32;
            check(ffi::avcodec_open2(context, codec, ptr::null_mut()))?;
            Ok(encoder)
        }
    }

    /// Menerima sampel stereo interleaved dengan panjang bebas.
    pub fn encode(
        &mut self,
        samples: &[f32],
        mut sink: impl FnMut(Packet) -> Result<()>,
    ) -> Result<()> {
        self.pending.extend_from_slice(samples);
        // Aman: context sudah terbuka.
        let size = unsafe { (*self.context).frame_size } as usize;
        while self.pending.len() >= size * CHANNELS {
            self.send(size)?;
            super::drain(self.context, &mut sink)?;
        }
        Ok(())
    }

    pub fn finish(&mut self, sink: impl FnMut(Packet) -> Result<()>) -> Result<()> {
        // Frame terakhir boleh lebih pendek.
        let rest = self.pending.len() / CHANNELS;
        if rest > 0 {
            self.send(rest)?;
        }
        // Aman: frame null berarti flush.
        check(unsafe { ffi::avcodec_send_frame(self.context, ptr::null()) })?;
        super::drain(self.context, sink)
    }

    fn send(&mut self, count: usize) -> Result<()> {
        // Aman: buffer frame dialokasikan FFmpeg sebanyak `count` sampel per plane.
        unsafe {
            let mut frame = ffi::av_frame_alloc();
            if frame.is_null() {
                return Err("failed to create audio frame".into());
            }
            let sent = (|| {
                (*frame).format = FORMAT as i32;
                (*frame).sample_rate = SAMPLE_RATE as i32;
                (*frame).nb_samples = count as i32;
                check(ffi::av_channel_layout_copy(&mut (*frame).ch_layout, &(*self.context).ch_layout))?;
                check(ffi::av_frame_get_buffer(frame, 0))?;
                for channel in 0..CHANNELS {
                    let plane = slice::from_raw_parts_mut((*frame).data[channel].cast::<f32>(), count);
                    for (index, sample) in plane.iter_mut().enumerate() {
                        *sample = self.pending[index * CHANNELS + channel];
                    }
                }
                (*frame).pts = self.next_pts;
                check(ffi::avcodec_send_frame(self.context, frame))
            })();
            ffi::av_frame_free(&mut frame);
            sent?;
        }
        self.pending.drain(..count * CHANNELS);
        self.next_pts += count as i64;
        Ok(())
    }
}

impl Drop for AudioEncoder {
    fn drop(&mut self) {
        // Aman: context milik struct ini.
        unsafe { ffi::avcodec_free_context(&mut self.context) };
    }
}