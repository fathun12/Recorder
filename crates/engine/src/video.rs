use std::{
    fs,
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicI64, Ordering},
        mpsc::{Receiver, TryRecvError},
    },
    thread,
    time::{Duration, Instant},
};

use recorder_core::{
    clock::SAMPLE_RATE,
    command::{Command, Event, Target},
    settings::Settings,
};
use recorder_media::{Result, audio::now_100ns, output::remux};

use crate::{audio, preview::Live, writer::Writer};

/// Merekam sampai diperintah berhenti. Mengembalikan jumlah frame yang terlewat.
pub fn record(
    path: &Path,
    target: Target,
    settings: Settings,
    commands: &Receiver<Command>,
    emit: &impl Fn(Event),
) -> Result<i64> {
    let missing = recorder_media::missing_encoders()?;
    if !missing.is_empty() {
        return Err(format!("Encoder tidak ada: {missing:?}").into());
    }
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }

    let live = Live::start(target, settings.cursor)?;
    let mkv = path.with_extension("mkv");
    let mut writer = Writer::new(&mkv, &live.capture.frame, &settings)?;
    let fps = settings.fps as i64;
    let mut volumes = [settings.desktop, settings.mic];

    // Dua jam diambil bersamaan agar video dan audio berawal di titik yang sama.
    let start = Instant::now();
    let end = Arc::new(AtomicI64::new(i64::MAX));
    let (chunks, audio_threads) = audio::spawn(now_100ns()?, end.clone());
    emit(Event::Started);

    let (mut pts, mut encoded, mut report) = (0, 0, 0);
    let mut levels = [0.0f32; 2];
    let mut running = true;
    while running {
        let due = start + Duration::from_secs_f64(pts as f64 / fps as f64);
        thread::sleep(due.saturating_duration_since(Instant::now()));
        loop {
            match commands.try_recv() {
                Ok(Command::SetVolume(source, volume)) => {
                    volumes[source] = volume;
                    writer.set_volume(source, volume);
                }
                Ok(Command::Start { .. } | Command::Preview { .. }) => {}
                Ok(Command::Stop) | Err(TryRecvError::Disconnected) => {
                    running = false;
                    break;
                }
                Err(TryRecvError::Empty) => break,
            }
        }

        writer.video(pts)?;
        encoded += 1;
        for (source, chunk) in chunks.try_iter() {
            let peak = chunk.iter().fold(0.0f32, |max, sample| max.max(sample.abs()));
            levels[source] = levels[source].max(peak * volumes[source].factor());
            writer.audio(source, &chunk)?;
        }
        // Slot yang terlewat dilompati agar durasi tetap sesuai waktu nyata.
        pts = (pts + 1).max((start.elapsed().as_secs_f64() * fps as f64) as i64);
        if pts >= report {
            emit(Event::Progress { seconds: pts / fps, levels: std::mem::take(&mut levels) });
            // Kabar ke UI 10 kali per detik.
            report = pts + fps / 10;
            if settings.preview {
                emit(Event::Preview(live.image()?));
            }
        }
    }

    // Audio dipotong tepat di akhir video, sisanya ditunggu sampai channel tertutup.
    end.store(pts * SAMPLE_RATE as i64 / fps, Ordering::Relaxed);
    for (source, chunk) in chunks.iter() {
        writer.audio(source, &chunk)?;
    }
    for thread in audio_threads {
        thread.join().map_err(|_| "thread audio berhenti paksa")??;
    }

    writer.finish()?;
    drop(live);
    remux(&mkv, path)?;
    fs::remove_file(&mkv)?;
    Ok(pts - encoded)
}