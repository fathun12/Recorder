use std::{path::Path, ptr};

use ffmpeg_next::{self as ffmpeg, Dictionary, Packet, Rational, ffi, format::context::Output};

use crate::{
    Result, check,
    encode::{AudioEncoder, VideoEncoder},
};

/// Batas tunggu baca/tulis jaringan, dalam mikrodetik (10 detik).
const NETWORK_TIMEOUT: &str = "10000000";

/// Urutan sama dengan urutan stream di output.
#[derive(Clone, Copy)]
pub enum Track {
    Video,
    Audio,
}

/// Salinan parameter encoder untuk membuka output.
/// Terpisah dari encoder agar bisa dikirim ke thread lain.
pub struct Header {
    parameters: [*mut ffi::AVCodecParameters; 2],
    bases: [Rational; 2],
}

// Aman: pointer dimiliki penuh oleh struct ini dan tidak pernah dibagikan.
unsafe impl Send for Header {}

impl Header {
    pub fn new(video: &VideoEncoder, audio: &AudioEncoder) -> Result<Self> {
        // Dibuat dulu supaya Drop membebaskan pointer kalau langkah berikutnya gagal.
        let mut header = Self { parameters: [ptr::null_mut(); 2], bases: [Rational(0, 1); 2] };
        for (index, context) in [video.context, audio.context].into_iter().enumerate() {
            // Aman: context encoder sudah terbuka; hasil alloc diperiksa.
            unsafe {
                let parameters = ffi::avcodec_parameters_alloc();
                if parameters.is_null() {
                    return Err("failed to allocate stream parameters".into());
                }
                header.parameters[index] = parameters;
                check(ffi::avcodec_parameters_from_context(parameters, context))?;
                header.bases[index] = Rational::from((*context).time_base);
            }
        }
        Ok(header)
    }
}

impl Drop for Header {
    fn drop(&mut self) {
        for parameters in &mut self.parameters {
            // Aman: pointer milik struct ini; free menerima null.
            unsafe { ffi::avcodec_parameters_free(parameters) };
        }
    }
}

/// Menulis paket ke file atau ke server.
pub struct Muxer {
    output: Output,
    bases: [Rational; 2],
    /// Siaran: waktu dihitung ulang dari nol di tiap koneksi.
    rebase: bool,
    /// Pengurang waktu per track (satuan time base track), ditetapkan oleh video pertama.
    shifts: Option<[i64; 2]>,
}

impl Muxer {
    pub fn file(path: &Path, header: &Header) -> Result<Self> {
        Self::open(ffmpeg::format::output(path)?, header)
    }

    /// Menyambung ke server RTMP/RTMPS (format FLV). Bisa lama: jangan dipanggil dari thread rekam.
    pub fn network(address: &str, header: &Header) -> Result<Self> {
        ffmpeg::format::network::init();
        // Tanpa batas waktu, server yang diam menahan koneksi tanpa akhir.
        let mut options = Dictionary::new();
        options.set("rw_timeout", NETWORK_TIMEOUT);
        let output = ffmpeg::format::output_as_with(&address, "flv", options)?;
        let mut muxer = Self::open(output, header)?;
        muxer.rebase = true;
        Ok(muxer)
    }

    fn open(mut output: Output, header: &Header) -> Result<Self> {
        for index in 0..2 {
            let mut stream = output.add_stream(ffmpeg::encoder::find(ffmpeg::codec::Id::None))?;
            stream.set_time_base(header.bases[index]);
            // Aman: codecpar milik stream yang baru dibuat; parameters milik Header.
            check(unsafe {
                ffi::avcodec_parameters_copy((*stream.as_mut_ptr()).codecpar, header.parameters[index])
            })?;
        }
        output.write_header()?;
        Ok(Self { output, bases: header.bases, rebase: false, shifts: None })
    }

    pub fn write(&mut self, track: Track, mut packet: Packet) -> Result<()> {
        if self.rebase && !self.shift(track, &mut packet) {
            return Ok(());
        }
        let index = track as usize;
        let target = self.output.stream(index).ok_or("stream not found")?.time_base();
        packet.set_stream(index);
        packet.rescale_ts(self.bases[index], target);
        packet.write_interleaved(&mut self.output)?;
        Ok(())
    }

    /// Menggeser waktu paket siaran agar koneksi mulai dari nol.
    /// False berarti paket dibuang: video harus mulai dari keyframe,
    /// dan audio tidak boleh mendahului video pertama.
    fn shift(&mut self, track: Track, packet: &mut Packet) -> bool {
        let index = track as usize;
        let delta = match self.shifts {
            Some(shifts) => shifts[index],
            None if matches!(track, Track::Video) && packet.is_key() => {
                let first = packet.dts().or(packet.pts()).unwrap_or(0);
                // Video memakai nilainya sendiri (tepat); audio disetarakan lewat mikrodetik.
                let micros = to_micros(first, self.bases[0]);
                let shifts = [first, to_ticks(micros, self.bases[1])];
                self.shifts = Some(shifts);
                first
            }
            None => return false,
        };
        let pts = packet.pts().map(|value| value - delta);
        let dts = packet.dts().map(|value| value - delta);
        // Audio yang sedikit mendahului video pertama dibuang, bukan diberi waktu negatif.
        if pts.is_some_and(|value| value < 0) || dts.is_some_and(|value| value < 0) {
            return false;
        }
        packet.set_pts(pts);
        packet.set_dts(dts);
        true
    }

    pub fn finish(mut self) -> Result<()> {
        self.output.write_trailer()?;
        Ok(())
    }
}

fn to_micros(ticks: i64, base: Rational) -> i64 {
    ticks * 1_000_000 * i64::from(base.0) / i64::from(base.1)
}

fn to_ticks(micros: i64, base: Rational) -> i64 {
    micros * i64::from(base.1) / (1_000_000 * i64::from(base.0))
}