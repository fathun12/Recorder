use std::path::Path;

use ffmpeg_next::{self as ffmpeg, Packet, Rational, ffi};

use crate::{
    Result, check,
    encode::{AudioEncoder, VideoEncoder},
};

/// Urutan sama dengan urutan stream di file.
#[derive(Clone, Copy)]
pub enum Track {
    Video,
    Audio,
}

pub struct FileWriter {
    output: ffmpeg::format::context::Output,
    source_bases: Vec<Rational>,
}

impl FileWriter {
    pub fn new(path: &Path, video: &VideoEncoder, audio: &AudioEncoder) -> Result<Self> {
        let mut output = ffmpeg::format::output(path)?;
        let mut source_bases = Vec::new();
        for context in [video.context, audio.context] {
            // Aman: context encoder sudah terbuka.
            let base = unsafe { Rational::from((*context).time_base) };
            let mut stream = output.add_stream(ffmpeg::encoder::find(ffmpeg::codec::Id::None))?;
            stream.set_time_base(base);
            // Aman: codecpar milik stream yang baru dibuat.
            check(unsafe {
                ffi::avcodec_parameters_from_context((*stream.as_mut_ptr()).codecpar, context)
            })?;
            source_bases.push(base);
        }
        output.write_header()?;
        Ok(Self { output, source_bases })
    }

    pub fn write(&mut self, track: Track, mut packet: Packet) -> Result<()> {
        let index = track as usize;
        let target = self.output.stream(index).ok_or("stream tidak ada")?.time_base();
        packet.set_stream(index);
        packet.rescale_ts(self.source_bases[index], target);
        packet.write_interleaved(&mut self.output)?;
        Ok(())
    }

    pub fn finish(mut self) -> Result<()> {
        self.output.write_trailer()?;
        Ok(())
    }
}