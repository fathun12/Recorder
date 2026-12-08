use std::{
    path::Path,
    thread,
    time::{Duration, Instant},
};

use recorder_core::{
    clock::SAMPLE_RATE,
    mixer::{Mixer, Volume},
};
use recorder_media::{
    Result,
    audio::now_100ns,
    capture::ScreenCapture,
    encode::{AudioEncoder, VideoEncoder},
    output::{FileWriter, Track, remux},
};

use crate::audio;

const FPS: i64 = 60;

/// Merekam layar, audio desktop, dan mic ke MKV lalu remux ke MP4.
pub fn record(path: &Path, seconds: i64, volumes: [Volume; 2]) -> Result<()> {
    let missing = recorder_media::missing_encoders()?;
    if !missing.is_empty() {
        return Err(format!("Encoder tidak ada: {missing:?}").into());
    }

    let capture = ScreenCapture::start()?;
    let mut video = VideoEncoder::new(&capture.frame, FPS as i32)?;
    let mut sound = AudioEncoder::new()?;
    let mut mixer = Mixer::new(volumes);
    let mkv = path.with_extension("mkv");
    let mut writer = FileWriter::new(&mkv, &video, &sound)?;

    // Dua jam diambil bersamaan agar video dan audio berawal di titik yang sama.
    let start = Instant::now();
    let (chunks, audio_threads) = audio::spawn(now_100ns()?, seconds * SAMPLE_RATE as i64);
    let (mut pts, mut encoded) = (0, 0);
    while pts < seconds * FPS {
        let due = start + Duration::from_secs_f64(pts as f64 / FPS as f64);
        thread::sleep(due.saturating_duration_since(Instant::now()));
        video.encode(pts, |packet| writer.write(Track::Video, packet))?;
        for (source, chunk) in chunks.try_iter() {
            let mixed = mixer.push(source, &chunk);
            sound.encode(&mixed, |packet| writer.write(Track::Audio, packet))?;
        }
        encoded += 1;
        // Slot yang terlewat dilompati agar durasi tetap sesuai waktu nyata.
        pts = (pts + 1).max((start.elapsed().as_secs_f64() * FPS as f64) as i64);
    }

    // Sisa audio ditunggu sampai kedua thread menutup channel.
    for (source, chunk) in chunks.iter() {
        let mixed = mixer.push(source, &chunk);
        sound.encode(&mixed, |packet| writer.write(Track::Audio, packet))?;
    }
    sound.encode(&mixer.flush(), |packet| writer.write(Track::Audio, packet))?;
    for thread in audio_threads {
        thread.join().map_err(|_| "thread audio berhenti paksa")??;
    }

    video.finish(|packet| writer.write(Track::Video, packet))?;
    sound.finish(|packet| writer.write(Track::Audio, packet))?;
    writer.finish()?;
    capture.stop()?;
    remux(&mkv, &path.with_extension("mp4"))?;
    println!("Frame: {encoded}, drop: {}", seconds * FPS - encoded);
    Ok(())
}