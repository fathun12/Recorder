use std::{
    fs,
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicI64, Ordering},
        mpsc::{Receiver, RecvTimeoutError},
    },
    time::{Duration, Instant},
};

use recorder_core::{
    clock::SAMPLE_RATE,
    command::{Command, Event},
    mixer::Volume,
    settings::Settings,
};
use recorder_media::{Result, audio::now_100ns};

use crate::{audio, audio_writer::AudioWriter, pause::Pause};

/// Jarak laporan ke UI, sekaligus batas tunggu perintah.
const TICK: Duration = Duration::from_millis(100);

/// Merekam audio saja sampai diperintah berhenti.
pub fn record(
    path: &Path,
    settings: Settings,
    commands: &Receiver<Command>,
    emit: &impl Fn(Event),
) -> Result<()> {
    // Hanya AAC yang dibutuhkan; encoder video tidak dipakai.
    if recorder_media::missing_encoders()?.contains(&"aac") {
        return Err("AAC encoder not available".into());
    }
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    let mut writer = AudioWriter::new(path, &settings)?;
    let mut volumes: Vec<Volume> = settings.audio.iter().map(|config| config.volume).collect();

    // Jam hitung dan jam audio dipasang bersamaan, seperti di video.rs.
    let start = Instant::now();
    let end = Arc::new(AtomicI64::new(i64::MAX));
    let pause = Arc::new(Pause::default());
    let sources = audio::resolve(&settings.audio);
    let (chunks, threads) = audio::spawn(&sources, now_100ns()?, end.clone(), pause.clone());
    emit(Event::Started { buffer: false, stream: false });

    let mut levels = vec![0.0f32; sources.len()];
    let mut last = Instant::now();
    let mut running = true;
    while running {
        match commands.recv_timeout(TICK) {
            Ok(command) => running = apply(command, &pause, &mut volumes, &mut writer, emit),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => running = false,
        }
        for (source, chunk) in chunks.try_iter() {
            let peak = chunk.iter().fold(0.0f32, |max, sample| max.max(sample.abs()));
            levels[source] = levels[source].max(peak * volumes[source].factor());
            writer.audio(source, &chunk)?;
        }
        if !pause.is_paused() && last.elapsed() >= TICK {
            let seconds = start.elapsed().saturating_sub(pause.offset()).as_secs() as i64;
            emit(Event::Progress { seconds, levels: levels.clone() });
            levels.fill(0.0);
            last = Instant::now();
        }
    }

    // Stop saat jeda: jeda diakhiri dulu agar thread audio bisa menyelesaikan sisanya.
    pause.end();
    // Audio dipotong tepat saat berhenti; sisanya ditunggu sampai channel tertutup.
    let length = start.elapsed().saturating_sub(pause.offset());
    end.store((length.as_secs_f64() * SAMPLE_RATE as f64) as i64, Ordering::Relaxed);
    for (source, chunk) in chunks.iter() {
        writer.audio(source, &chunk)?;
    }
    for thread in threads {
        thread.join().map_err(|_| "audio thread panicked")??;
    }
    writer.finish()
}

/// Menjalankan satu perintah. Mengembalikan false kalau rekaman harus berhenti.
fn apply(
    command: Command,
    pause: &Pause,
    volumes: &mut [Volume],
    writer: &mut AudioWriter,
    emit: &impl Fn(Event),
) -> bool {
    match command {
        Command::SetVolume(source, volume) => {
            volumes[source] = volume;
            writer.set_volume(source, volume);
        }
        Command::Pause(true) => {
            pause.begin();
            emit(Event::Paused(true));
        }
        Command::Pause(false) => {
            pause.end();
            emit(Event::Paused(false));
        }
        Command::Stop => return false,
        Command::SaveReplay
        | Command::Start { .. }
        | Command::StartAudio { .. }
        | Command::Preview { .. } => {}
    }
    true
}