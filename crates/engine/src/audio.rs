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

use crate::{denoise::Denoiser, pause::Pause};

/// Batas ketertinggalan sebelum hening diisi sendiri (200 ms).
const LAG: i64 = SAMPLE_RATE as i64 / 5;

/// Satu sumber yang direkam. `source` kosong berarti hening (aplikasi sedang tidak jalan).
#[derive(Clone, Copy)]
pub struct Input {
    pub source: Option<Source>,
    pub denoise: bool,
}

/// Mengubah daftar di Settings menjadi sumber perangkat, urutan sama.
pub fn resolve(configs: &[AudioSourceConfig]) -> Vec<Input> {
    configs
        .iter()
        .map(|config| Input {
            source: match config.kind {
                AudioKind::Desktop => Some(Source::Desktop),
                AudioKind::Mic => Some(Source::Microphone),
                AudioKind::App => find_process(&config.app).map(Source::App),
            },
            denoise: config.denoise,
        })
        .collect()
}

/// Nomor sumber dan sampelnya.
pub type Chunk = (usize, Vec<f32>);

/// Merekam sejak `start` sampai frame `end`. Channel tertutup saat semua sumber selesai.
pub fn spawn(
    inputs: &[Input],
    start: i64,
    end: Arc<AtomicI64>,
    pause: Arc<Pause>,
) -> (Receiver<Chunk>, Vec<JoinHandle<Result<()>>>) {
    let (sender, receiver) = sync_channel(256);
    let threads = inputs
        .iter()
        .copied()
        .enumerate()
        .map(|(index, input)| {
            let sender = sender.clone();
            let end = end.clone();
            let pause = pause.clone();
            thread::spawn(move || run(index, input, start, &end, &pause, sender))
        })
        .collect();
    (receiver, threads)
}

fn run(
    index: usize,
    input: Input,
    start: i64,
    end: &AtomicI64,
    pause: &Pause,
    sender: SyncSender<Chunk>,
) -> Result<()> {
    // Perangkat yang gagal dibuka diisi hening agar rekaman tetap jalan.
    let mut device = input.source.and_then(|source| {
        AudioInput::start(source)
            .map_err(|error| eprintln!("{source:?} could not be opened: {error}"))
            .ok()
    });
    let mut denoiser = input.denoise.then(Denoiser::new);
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
        match &mut device {
            // Saat jeda perangkat tetap dibaca (agar buffer-nya tidak menumpuk), datanya dibuang.
            Some(device) => device.read(100, |time, samples| {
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
            // Peredam noise bekerja per frame; sisa frame menunggu masukan berikutnya.
            let chunk = match &mut denoiser {
                Some(denoiser) => denoiser.process(&chunk),
                None => chunk,
            };
            if !chunk.is_empty() && sender.send((index, chunk)).is_err() {
                return Ok(());
            }
        }
    }
    Ok(())
}