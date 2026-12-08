use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

use recorder_core::command::{Crop, Image, Target};
use recorder_media::{
    Result,
    capture::ScreenCapture,
    gpu::{LatestFrame, Readback},
};

/// Lebar maksimum preview (skala GPU kelipatan dua: 1080p jadi 960).
const WIDTH: u32 = 1280;
/// Jarak antar gambar preview: sekitar 30 FPS.
const INTERVAL: Duration = Duration::from_millis(33);

/// Tujuan gambar preview; dibagi antara thread engine dan thread preview.
pub type Sink = Arc<Mutex<dyn Fn(Image) + Send>>;

/// Capture yang sedang berjalan, plus thread preview kalau diminta.
pub struct Live {
    pub capture: ScreenCapture,
    worker: Option<Worker>,
}

struct Worker {
    stop: Arc<AtomicBool>,
    thread: JoinHandle<()>,
}

impl Live {
    pub fn start(target: Target, cursor: bool, crop: Crop) -> Result<Self> {
        Ok(Self { capture: ScreenCapture::start(target, cursor, crop)?, worker: None })
    }

    /// Mulai mengirim gambar ke `sink` dari thread sendiri, supaya thread rekam tidak terganggu.
    pub fn watch(&mut self, sink: Sink) {
        let frame = self.capture.frame.clone();
        let stop = Arc::new(AtomicBool::new(false));
        let flag = stop.clone();
        let thread = thread::spawn(move || run(&frame, &sink, &flag));
        self.worker = Some(Worker { stop, thread });
    }
}

impl Drop for Live {
    // Thread preview dihentikan dulu, baru capture dilepas (field dilepas sesudah fungsi ini).
    fn drop(&mut self) {
        if let Some(worker) = self.worker.take() {
            worker.stop.store(true, Ordering::Relaxed);
            let _ = worker.thread.join();
        }
    }
}

fn run(frame: &LatestFrame, sink: &Sink, stop: &AtomicBool) {
    // Dibuat di thread ini karena objek D3D11 Readback tidak dikirim antar thread.
    let readback = match Readback::new(frame, WIDTH) {
        Ok(readback) => readback,
        Err(error) => return eprintln!("Preview unavailable: {error}"),
    };
    let mut next = Instant::now();
    while !stop.load(Ordering::Relaxed) {
        match readback.read() {
            Ok(image) => {
                if let Ok(show) = sink.lock() {
                    (*show)(image);
                }
            }
            Err(error) => return eprintln!("Preview stopped: {error}"),
        }
        // Kalau terlambat, jangan mengejar dengan kiriman beruntun.
        next = (next + INTERVAL).max(Instant::now());
        thread::sleep(next.saturating_duration_since(Instant::now()));
    }
}