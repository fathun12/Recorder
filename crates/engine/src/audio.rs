use std::{
    sync::{
        Arc,
        atomic::{AtomicI64, Ordering},
        mpsc::{Receiver, SyncSender, sync_channel},
    },
    thread::{self, JoinHandle},
    time::Duration,
};

use recorder_core::clock::{AudioTimeline, SAMPLE_RATE};
use recorder_media::{
    Result,
    audio::{AudioInput, Source, now_100ns},
};

/// Batas ketertinggalan sebelum hening diisi sendiri (200 ms).
const LAG: i64 = SAMPLE_RATE as i64 / 5;

/// Indeks sumber (0 desktop, 1 mic) dan sampelnya.
pub type Chunk = (usize, Vec<f32>);

/// Merekam sejak `start` sampai frame `end`. Channel tertutup saat semua sumber selesai.
pub fn spawn(start: i64, end: Arc<AtomicI64>) -> (Receiver<Chunk>, [JoinHandle<Result<()>>; 2]) {
    let (sender, receiver) = sync_channel(256);
    let threads = [Source::Desktop, Source::Microphone].map(|source| {
        let sender = sender.clone();
        let end = end.clone();
        thread::spawn(move || run(source, start, &end, sender))
    });
    (receiver, threads)
}

fn run(source: Source, start: i64, end: &AtomicI64, sender: SyncSender<Chunk>) -> Result<()> {
    // Perangkat yang gagal dibuka diisi hening agar rekaman tetap jalan.
    let mut input = AudioInput::start(source)
        .map_err(|error| eprintln!("{source:?} tidak bisa dibuka: {error}"))
        .ok();
    let mut timeline = AudioTimeline::new(i64::MAX);
    let position = |time: i64| (time - start) * SAMPLE_RATE as i64 / 10_000_000;

    loop {
        timeline.set_limit(end.load(Ordering::Relaxed));
        if timeline.is_full() {
            break;
        }
        let mut chunks = Vec::new();
        match &mut input {
            Some(input) => input.read(100, |time, samples| {
                chunks.push(timeline.place(position(time), samples))
            })?,
            None => thread::sleep(Duration::from_millis(100)),
        }
        let now = position(now_100ns()?);
        if now > timeline.written() + LAG {
            chunks.push(timeline.pad_to(now - LAG / 2));
        }
        for chunk in chunks.into_iter().filter(|chunk| !chunk.is_empty()) {
            if sender.send((source as usize, chunk)).is_err() {
                return Ok(());
            }
        }
    }
    Ok(())
}