fn main() -> recorder_engine::Result<()> {
    println!("Merekam 10 detik...");
    recorder_engine::record("recording".as_ref(), 10)?;
    println!("Selesai: recording.mp4");
    Ok(())
}