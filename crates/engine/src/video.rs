use std::{
    path::Path,
    thread,
    time::{Duration, Instant},
};

use recorder_media::{
    Result,
    capture::ScreenCapture,
    encode::VideoEncoder,
    output::{FileWriter, remux},
};

const FPS: i64 = 60;

/// Merekam layar utama ke MKV lalu remux ke MP4.
pub fn record(path: &Path, seconds: i64) -> Result<()> {
    let missing = recorder_media::missing_encoders()?;
    if !missing.is_empty() {
        return Err(format!("Encoder tidak ada: {missing:?}").into());
    }

    let capture = ScreenCapture::start()?;
    let mut encoder = VideoEncoder::new(&capture.frame, FPS as i32)?;
    let mkv = path.with_extension("mkv");
    let mut writer = FileWriter::new(&mkv, &encoder)?;

    let start = Instant::now();
    let (mut pts, mut encoded) = (0, 0);
    while pts < seconds * FPS {
        let due = start + Duration::from_secs_f64(pts as f64 / FPS as f64);
        thread::sleep(due.saturating_duration_since(Instant::now()));
        encoder.encode(&capture.frame, pts, |packet| writer.write(packet))?;
        encoded += 1;
        // Slot yang terlewat dilompati agar durasi tetap sesuai waktu nyata.
        pts = (pts + 1).max((start.elapsed().as_secs_f64() * FPS as f64) as i64);
    }

    encoder.finish(|packet| writer.write(packet))?;
    writer.finish()?;
    capture.stop()?;
    remux(&mkv, &path.with_extension("mp4"))?;
    println!("Frame: {encoded}, drop: {}", seconds * FPS - encoded);
    Ok(())
}