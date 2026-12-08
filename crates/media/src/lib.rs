use ffmpeg_next as ffmpeg;

pub mod capture;

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;

/// Encoder wajib yang tidak tersedia di build FFmpeg.
pub fn missing_encoders() -> Result<Vec<&'static str>> {
    ffmpeg::init()?;
    Ok(["h264_nvenc", "hevc_nvenc", "aac"]
        .into_iter()
        .filter(|name| ffmpeg::encoder::find_by_name(name).is_none())
        .collect())
}