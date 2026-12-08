use ffmpeg_next as ffmpeg;

pub mod audio;
pub mod capture;
pub mod encode;
pub mod gpu;
pub mod output;

pub(crate) fn check(code: i32) -> Result<()> {
    if code < 0 {
        return Err(ffmpeg::Error::from(code).into());
    }
    Ok(())
}

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;

/// Encoder wajib yang tidak tersedia di build FFmpeg.
pub fn missing_encoders() -> Result<Vec<&'static str>> {
    ffmpeg::init()?;
    Ok(["h264_nvenc", "hevc_nvenc", "aac"]
        .into_iter()
        .filter(|name| ffmpeg::encoder::find_by_name(name).is_none())
        .collect())
}