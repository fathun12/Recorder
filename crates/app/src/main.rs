fn main() -> Result<(), Box<dyn std::error::Error>> {
    let missing = recorder_media::missing_encoders()?;
    if !missing.is_empty() {
        return Err(format!("Encoder tidak ada: {missing:?}").into());
    }
    println!("M0 OK");
    Ok(())
}