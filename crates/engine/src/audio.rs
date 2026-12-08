use std::{
    sync::mpsc::{Receiver, SyncSender, sync_channel},
    thread::{self, JoinHandle},
};

use recorder_core::clock::{AudioTimeline, SAMPLE_RATE};
use recorder_media::{
    Result,
    audio::{DesktopAudio, now_100ns},
};

/// Batas ketertinggalan sebelum hening diisi sendiri (200 ms).
const LAG: i64 = SAMPLE_RATE as i64 / 5;

/// Merekam `frames` frame audio sejak `start`. Channel tertutup saat selesai.
pub fn spawn(start: i64, frames: i64) -> (Receiver<Vec<f32>>, JoinHandle<Result<()>>) {
    let (sender, receiver) = sync_channel(256);
    let thread = thread::spawn(move || run(start, frames, sender));
    (receiver, thread)
}

fn run(start: i64, frames: i64, sender: SyncSender<Vec<f32>>) -> Result<()> {
    let mut source = DesktopAudio::start()?;
    let mut timeline = AudioTimeline::new(frames);
    let position = |time: i64| (time - start) * SAMPLE_RATE as i64 / 10_000_000;

    while !timeline.is_full() {
        let mut chunks = Vec::new();
        source.read(100, |time, samples| chunks.push(timeline.place(position(time), samples)))?;
        let now = position(now_100ns()?);
        if now > timeline.written() + LAG {
            chunks.push(timeline.pad_to(now - LAG / 2));
        }
        for chunk in chunks.into_iter().filter(|chunk| !chunk.is_empty()) {
            if sender.send(chunk).is_err() {
                return Ok(());
            }
        }
    }
    Ok(())
}