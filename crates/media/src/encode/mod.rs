mod audio;
mod video;

pub use audio::AudioEncoder;
pub use video::{Rate, VideoEncoder};

use ffmpeg_next::{self as ffmpeg, Packet, ffi, packet::Mut};

use crate::Result;

/// Mengambil semua paket yang sudah siap dari encoder.
fn drain(
    context: *mut ffi::AVCodecContext,
    mut sink: impl FnMut(Packet) -> Result<()>,
) -> Result<()> {
    loop {
        let mut packet = Packet::empty();
        // Aman: dipanggil hanya dengan context terbuka milik encoder.
        let code = unsafe { ffi::avcodec_receive_packet(context, packet.as_mut_ptr()) };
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