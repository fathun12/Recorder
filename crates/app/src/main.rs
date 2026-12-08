fn main() -> recorder_media::Result<()> {
    let missing = recorder_media::missing_encoders()?;
    if !missing.is_empty() {
        return Err(format!("Encoder tidak ada: {missing:?}").into());
    }
    recorder_media::capture::screenshot("screenshot.png")?;
    println!("M1 OK: screenshot.png");
    Ok(())
}