use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

use recorder_core::command::{Image, Layer, Place};
use recorder_media::{
    Result,
    capture::ScreenCapture,
    gpu::{LatestFrame, Readback, Scene},
};

/// Lebar maksimum preview (skala GPU kelipatan dua: 1080p jadi 960).
const WIDTH: u32 = 1280;
/// Jarak antar gambar preview: sekitar 30 FPS.
const INTERVAL: Duration = Duration::from_millis(33);

/// Tujuan gambar preview; dibagi antara thread engine dan thread preview.
pub type Sink = Arc<Mutex<dyn Fn(Image) + Send>>;

/// Semua sumber video yang sedang ditangkap. Lebih dari satu digabung jadi satu kanvas.
/// Thread preview jalan kalau diminta.
pub struct Live {
    // Urutan field = urutan dilepas: scene dulu, baru capture.
    scene: Option<Arc<Scene>>,
    captures: Vec<ScreenCapture>,
    worker: Option<Worker>,
}

struct Worker {
    stop: Arc<AtomicBool>,
    thread: JoinHandle<()>,
}

impl Live {
    pub fn start(layers: &[Layer], cursor: bool) -> Result<Self> {
        if layers.is_empty() {
            return Err("no video sources".into());
        }
        // Dengan beberapa sumber, texture tangkapan harus bisa dibuka device kanvas.
        let shared = layers.len() > 1;
        let captures = layers
            .iter()
            .map(|layer| ScreenCapture::start(layer.target, cursor, layer.crop, shared))
            .collect::<Result<Vec<_>>>()?;
        let scene = if shared {
            let frames: Vec<LatestFrame> = captures.iter().map(|capture| capture.frame.clone()).collect();
            let places: Vec<Place> = layers.iter().map(|layer| layer.place).collect();
            Some(Arc::new(Scene::new(&frames, &places)?))
        } else {
            None
        };
        Ok(Self { scene, captures, worker: None })
    }

    /// Frame yang direkam dan dilihat di preview: kanvas scene, atau tangkapan tunggal.
    pub fn frame(&self) -> &LatestFrame {
        match &self.scene {
            Some(scene) => &scene.frame,
            None => &self.captures[0].frame,
        }
    }

    /// Menggabungkan sumber ke kanvas. Tanpa scene tidak melakukan apa-apa.
    pub fn compose(&self) -> Result<()> {
        self.scene.as_ref().map_or(Ok(()), |scene| scene.compose())
    }

    /// Mulai mengirim gambar ke `sink` dari thread sendiri, supaya thread rekam tidak terganggu.
    /// `compose` true: thread ini juga yang menggabungkan scene (saat tidak merekam).
    pub fn watch(&mut self, sink: Sink, compose: bool) {
        let frame = self.frame().clone();
        let scene = self.scene.clone().filter(|_| compose);
        let stop = Arc::new(AtomicBool::new(false));
        let flag = stop.clone();
        let thread = thread::spawn(move || run(&frame, scene.as_deref(), &sink, &flag));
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

fn run(frame: &LatestFrame, scene: Option<&Scene>, sink: &Sink, stop: &AtomicBool) {
    // Dibuat di thread ini karena objek D3D11 Readback tidak dikirim antar thread.
    let readback = match Readback::new(frame, WIDTH) {
        Ok(readback) => readback,
        Err(error) => return eprintln!("Preview unavailable: {error}"),
    };
    let mut next = Instant::now();
    while !stop.load(Ordering::Relaxed) {
        if let Some(scene) = scene {
            if let Err(error) = scene.compose() {
                return eprintln!("Scene stopped: {error}");
            }
        }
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