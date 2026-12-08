use std::{
    sync::{
        Arc,
        atomic::{AtomicI64, Ordering},
        mpsc::{Receiver, SyncSender, sync_channel},
    },
    thread::{self, JoinHandle},
    time::Duration,
};

use recorder_core::{
    clock::{AudioTimeline, SAMPLE_RATE},
    settings::{AudioKind, AudioSourceConfig},
};
use recorder_media::{
    Result,
    audio::{AudioInput, Source, find_process, now_100ns},
};

use crate::pause::Pause;

/// Batas ketertinggalan sebelum hening diisi sendiri (200 ms).
const LAG: i64 = SAMPLE_RATE as i64 / 5;

/// Mengubah daftar di Settings menjadi sumber perangkat, urutan sama.
/// Aplikasi yang sedang tidak jalan menjadi None: barisnya tetap ada, isinya hening.
pub fn resolve(configs: &[AudioSourceConfig]) -> Vec<Option<Source>> {
    configs
        .iter()
        .map(|config| match config.kind {
            AudioKind::Desktop => Some(Source::Desktop),
            AudioKind::Mic => Some(Source::Microphone),
            AudioKind::App => find_process(&config.app).map(Source::App),
        })
        .collect()
}

/// Nomor sumber dan sampelnya.
pub type Chunk = (usize, Vec<f32>);

/// Merekam sejak `start` sampai frame `end`. Channel tertutup saat semua sumber selesai.
pub fn spawn(
    sources: &[Option<Source>],
    start: i64,
    end: Arc<AtomicI64>,
    pause: Arc<Pause>,
) -> (Receiver<Chunk>, Vec<JoinHandle<Result<()>>>) {
    let (sender, receiver) = sync_channel(256);
    let threads = sources
        .iter()
        .copied()
        .enumerate()
        .map(|(index, source)| {
            let sender = sender.clone();
            let end = end.clone();
            let pause = pause.clone();
            thread::spawn(move || run(index, source, start, &end, &pause, sender))
        })
        .collect();
    (receiver, threads)
}

fn run(
    index: usize,
    source: Option<Source>,
    start: i64,
    end: &AtomicI64,
    pause: &Pause,
    sender: SyncSender<Chunk>,
) -> Result<()> {
    // Perangkat yang gagal dibuka diisi hening agar rekaman tetap jalan.
    let mut input = source.and_then(|source| {
        AudioInput::start(source)
            .map_err(|error| eprintln!("{source:?} could not be opened: {error}"))
            .ok()
    });
    let mut timeline = AudioTimeline::new(i64::MAX);
    // Waktu jeda dikurangkan agar audio menyambung tepat di titik video berhenti.
    let position =
        |time: i64| (time - start - pause.offset_100ns()) * SAMPLE_RATE as i64 / 10_000_000;

    loop {
        timeline.set_limit(end.load(Ordering::Relaxed));
        if timeline.is_full() {
            break;
        }
        let mut chunks = Vec::new();
        match &mut input {
            // Saat jeda perangkat tetap dibaca (agar buffer-nya tidak menumpuk), datanya dibuang.
            Some(input) => input.read(100, |time, samples| {
                if !pause.is_paused() {
                    chunks.push(timeline.place(position(time), samples));
                }
            })?,
            None => thread::sleep(Duration::from_millis(100)),
        }
        let now = position(now_100ns()?);
        if !pause.is_paused() && now > timeline.written() + LAG {
            chunks.push(timeline.pad_to(now - LAG / 2));
        }
        for chunk in chunks.into_iter().filter(|chunk| !chunk.is_empty()) {
            if sender.send((index, chunk)).is_err() {
                return Ok(());
            }
        }
    }
    Ok(())
}