use ffmpeg_next as ffmpeg;

/// Encoder wajib yang tidak tersedia di build FFmpeg.
pub fn missing_encoders() -> Result<Vec<&'static str>, ffmpeg::Error> {
    ffmpeg::init()?;
    Ok(["h264_nvenc", "hevc_nvenc", "aac"]
        .into_iter()
        .filter(|name| ffmpeg::encoder::find_by_name(name).is_none())
        .collect())
}