use std::path::Path;

use ffmpeg_next::{self as ffmpeg, Packet, Rational, ffi};

use crate::{Result, check, encode::VideoEncoder};

pub struct FileWriter {
    output: ffmpeg::format::context::Output,
    source_base: Rational,
}

impl FileWriter {
    pub fn new(path: &Path, encoder: &VideoEncoder) -> Result<Self> {
        let mut output = ffmpeg::format::output(path)?;
        // Aman: context encoder sudah terbuka.
        let source_base = unsafe { Rational::from((*encoder.context).time_base) };
        {
            let mut stream = output.add_stream(ffmpeg::encoder::find(ffmpeg::codec::Id::None))?;
            stream.set_time_base(source_base);
            // Aman: codecpar milik stream yang baru dibuat.
            check(unsafe {
                ffi::avcodec_parameters_from_context((*stream.as_mut_ptr()).codecpar, encoder.context)
            })?;
        }
        output.write_header()?;
        Ok(Self { output, source_base })
    }

    pub fn write(&mut self, mut packet: Packet) -> Result<()> {
        let target = self.output.stream(0).ok_or("stream tidak ada")?.time_base();
        packet.set_stream(0);
        packet.rescale_ts(self.source_base, target);
        packet.write_interleaved(&mut self.output)?;
        Ok(())
    }

    pub fn finish(mut self) -> Result<()> {
        self.output.write_trailer()?;
        Ok(())
    }
}