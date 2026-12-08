use std::{
    fs,
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicI64, Ordering},
        mpsc::{Receiver, RecvTimeoutError, TryRecvError},
    },
    thread,
    time::{Duration, Instant},
};

use recorder_core::{
    clock::SAMPLE_RATE,
    command::{Command, Event, Layer},
    mixer::Volume,
    settings::Settings,
};
use recorder_media::{Result, audio::now_100ns, output::remux};

use crate::{audio, pause::Pause, preview::{Live, Sink}, replay, writer::Writer};

/// Selama jeda, preview tetap diperbarui dengan jarak ini.
const IDLE: Duration = Duration::from_millis(100);

/// Merekam sampai diperintah berhenti. Mengembalikan jumlah frame yang terlewat.
pub fn record(
    path: Option<&Path>,
    layers: &[Layer],
    settings: Settings,
    commands: &Receiver<Command>,
    emit: &impl Fn(Event),
    sink: &Sink,
) -> Result<i64> {
    let missing = recorder_media::missing_encoders()?;
    if !missing.is_empty() {
        return Err(format!("Missing encoders: {missing:?}").into());
    }
    if let Some(folder) = path.and_then(Path::parent) {
        fs::create_dir_all(folder)?;
    }

    let mut live = Live::start(layers, settings.cursor)?;
    if settings.preview {
        // Kanvas scene digabung oleh loop rekam di bawah, bukan oleh thread preview.
        live.watch(sink.clone(), false);
    }
    // Tanpa path (hanya replay buffer) tidak ada file yang ditulis.
    let mkv = path.map(|path| path.with_extension("mkv"));
    let mut writer = Writer::new(mkv.as_deref(), live.frame(), &settings)?;
    let fps = settings.fps as i64;
    let mut volumes: Vec<Volume> = settings.audio.iter().map(|config| config.volume).collect();

    // Dua jam diambil bersamaan agar video dan audio berawal di titik yang sama.
    let start = Instant::now();
    let end = Arc::new(AtomicI64::new(i64::MAX));
    let pause = Arc::new(Pause::default());
    let sources = audio::resolve(&settings.audio);
    let (chunks, audio_threads) = audio::spawn(&sources, now_100ns()?, end.clone(), pause.clone());
    emit(Event::Started { buffer: path.is_none(), stream: settings.stream });

    let (mut pts, mut encoded, mut report) = (0, 0, 0);
    let mut levels = vec![0.0f32; sources.len()];
    let mut running = true;
    while running {
        if pause.is_paused() {
            // Tidak ada frame atau audio yang masuk; thread tidur sampai ada perintah.
            match commands.recv_timeout(IDLE) {
                Ok(command) => {
                    running = apply(command, &pause, &mut volumes, &mut writer, &settings.folder, emit)
                }
                Err(RecvTimeoutError::Timeout) => writer.poll_stream(emit),
                Err(RecvTimeoutError::Disconnected) => running = false,
            }
            continue;
        }

        let due = start + pause.offset() + Duration::from_secs_f64(pts as f64 / fps as f64);
        thread::sleep(due.saturating_duration_since(Instant::now()));
        loop {
            match commands.try_recv() {
                Ok(command) => {
                    if !apply(command, &pause, &mut volumes, &mut writer, &settings.folder, emit) {
                        running = false;
                        break;
                    }
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    running = false;
                    break;
                }
            }
        }
        // Jeda baru dimulai: frame ini tidak ikut direkam.
        if pause.is_paused() {
            continue;
        }

        live.compose()?;
        writer.video(pts)?;
        encoded += 1;
        for (source, chunk) in chunks.try_iter() {
            let peak = chunk.iter().fold(0.0f32, |max, sample| max.max(sample.abs()));
            levels[source] = levels[source].max(peak * volumes[source].factor());
            writer.audio(source, &chunk)?;
        }
        // Slot yang terlewat dilompati agar durasi tetap sesuai waktu nyata (tanpa jeda).
        let active = start.elapsed().saturating_sub(pause.offset());
        pts = (pts + 1).max((active.as_secs_f64() * fps as f64) as i64);
        if pts >= report {
            emit(Event::Progress { seconds: pts / fps, levels: levels.clone() });
            levels.fill(0.0);
            writer.poll_stream(emit);
            // Kabar ke UI 10 kali per detik.
            report = pts + fps / 10;
        }
    }

    // Stop saat jeda: jeda diakhiri dulu agar thread audio bisa menyelesaikan sisanya.
    pause.end();
    // Audio dipotong tepat di akhir video, sisanya ditunggu sampai channel tertutup.
    end.store(pts * SAMPLE_RATE as i64 / fps, Ordering::Relaxed);
    for (source, chunk) in chunks.iter() {
        writer.audio(source, &chunk)?;
    }
    for thread in audio_threads {
        thread.join().map_err(|_| "audio thread panicked")??;
    }

    writer.finish()?;
    drop(live);
    if let (Some(mkv), Some(path)) = (mkv, path) {
        remux(&mkv, path)?;
        fs::remove_file(&mkv)?;
    }
    Ok(pts - encoded)
}

/// Menjalankan satu perintah. Mengembalikan false kalau rekaman harus berhenti.
fn apply(
    command: Command,
    pause: &Pause,
    volumes: &mut [Volume],
    writer: &mut Writer,
    folder: &Path,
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
        Command::SaveReplay => replay::save(writer, folder, emit),
        Command::Stop => return false,
        Command::Start { .. } | Command::StartAudio { .. } | Command::Preview { .. } => {}
    }
    true
}