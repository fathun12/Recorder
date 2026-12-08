use std::path::Path;

use ffmpeg_next::{self as ffmpeg, Packet};

use crate::Result;

/// Memindahkan isi file ke container lain tanpa encode ulang.
pub fn remux(source: &Path, target: &Path) -> Result<()> {
    let mut input = ffmpeg::format::input(source)?;
    let mut output = ffmpeg::format::output(target)?;

    for stream in input.streams() {
        let mut copy = output.add_stream(ffmpeg::encoder::find(ffmpeg::codec::Id::None))?;
        copy.set_parameters(stream.parameters());
        // Aman: tag codec dikosongkan agar dipilih ulang oleh container tujuan.
        unsafe { (*copy.parameters().as_mut_ptr()).codec_tag = 0 };
    }
    output.write_header()?;

    loop {
        let mut packet = Packet::empty();
        match packet.read(&mut input) {
            Ok(()) => {}
            Err(ffmpeg::Error::Eof) => break,
            Err(error) => return Err(error.into()),
        }
        let index = packet.stream();
        let from = input.stream(index).ok_or("stream tidak ada")?.time_base();
        let to = output.stream(index).ok_or("stream tidak ada")?.time_base();
        packet.rescale_ts(from, to);
        packet.set_position(-1);
        packet.write_interleaved(&mut output)?;
    }
    output.write_trailer()?;
    Ok(())
}