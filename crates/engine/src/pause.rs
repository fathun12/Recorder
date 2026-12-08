use std::{
    sync::{
        Mutex,
        atomic::{AtomicBool, AtomicI64, Ordering},
    },
    time::{Duration, Instant},
};

/// Status jeda yang dipakai bersama thread video dan audio.
/// `total` adalah jumlah semua jeda (satuan 100 ns) yang dikurangkan dari jam rekaman.
#[derive(Default)]
pub struct Pause {
    paused: AtomicBool,
    total: AtomicI64,
    since: Mutex<Option<Instant>>,
}

impl Pause {
    pub fn is_paused(&self) -> bool {
        self.paused.load(Ordering::Acquire)
    }

    pub fn offset_100ns(&self) -> i64 {
        self.total.load(Ordering::Acquire)
    }

    pub fn offset(&self) -> Duration {
        Duration::from_nanos(self.offset_100ns().max(0) as u64 * 100)
    }

    pub fn begin(&self) {
        if self.is_paused() {
            return;
        }
        *self.since() = Some(Instant::now());
        self.paused.store(true, Ordering::Release);
    }

    /// Total jeda harus naik sebelum flag dilepas, supaya audio tidak membaca jam lama.
    pub fn end(&self) {
        if let Some(since) = self.since().take() {
            self.total.fetch_add((since.elapsed().as_nanos() / 100) as i64, Ordering::AcqRel);
        }
        self.paused.store(false, Ordering::Release);
    }

    fn since(&self) -> std::sync::MutexGuard<'_, Option<Instant>> {
        // Data di dalamnya sederhana, jadi mutex yang rusak tetap aman dipakai.
        self.since.lock().unwrap_or_else(|error| error.into_inner())
    }
}