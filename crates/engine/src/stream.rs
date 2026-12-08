use std::{
    sync::mpsc::{
        Receiver, RecvTimeoutError, Sender, SyncSender, TrySendError, channel, sync_channel,
    },
    thread,
    time::{Duration, Instant},
};

use recorder_core::command::{Event, StreamState};
use recorder_media::{
    Result,
    output::{Header, Muxer, Packet, Track},
};

/// Sekitar lima detik paket (video 60 FPS + audio); lebih dari itu paket dibuang.
const QUEUE: usize = 512;
/// Percobaan sambung ulang berturut-turut sebelum menyerah.
const RETRIES: u32 = 5;
/// Jeda antar percobaan.
const RETRY_WAIT: Duration = Duration::from_secs(3);
/// Koneksi yang bertahan selama ini dianggap stabil: hitungan percobaan diulang dari nol.
const STABLE: Duration = Duration::from_secs(10);
/// Waktu tunggu paling lama untuk paket terakhir dan trailer saat berhenti.
const FINISH_WAIT: Duration = Duration::from_secs(3);

/// Siaran langsung. Paket lewat antrean ke thread jaringan, supaya jaringan
/// yang lambat tidak pernah menahan thread rekam.
pub struct Stream {
    packets: SyncSender<(Track, Packet)>,
    states: Receiver<StreamState>,
    /// True setelah video dibuang: lanjut lagi dari keyframe berikutnya.
    skipping: bool,
}

impl Stream {
    pub fn start(address: String, header: Header) -> Self {
        let (packets, queue) = sync_channel(QUEUE);
        let (reply, states) = channel();
        // Thread tidak di-join: koneksi yang macet tidak boleh menahan Stop.
        // Thread berhenti sendiri saat antrean tertutup; finish() hanya menunggu sebentar.
        thread::spawn(move || run(&address, &header, &queue, &reply));
        Self { packets, states, skipping: false }
    }

    /// Tidak pernah menunggu: antrean penuh berarti paket dibuang.
    pub fn send(&mut self, track: Track, packet: Packet) {
        let video = matches!(track, Track::Video);
        // Gambar rusak kalau frame di tengah GOP hilang: tunggu keyframe berikutnya.
        if video && self.skipping && !packet.is_key() {
            return;
        }
        match self.packets.try_send((track, packet)) {
            Ok(()) => self.skipping = false,
            Err(TrySendError::Full(_)) => self.skipping |= video,
            Err(TrySendError::Disconnected(_)) => {}
        }
    }

    /// Meneruskan kabar dari thread jaringan ke UI.
    pub fn poll(&self, emit: &impl Fn(Event)) {
        for state in self.states.try_iter() {
            emit(Event::Stream(state));
        }
    }

    /// Menutup antrean lalu menunggu thread jaringan menulis trailer, paling lama FINISH_WAIT.
    pub fn finish(self) {
        let Self { packets, states, .. } = self;
        drop(packets);
        // Saat thread selesai, pengirim kabar ikut dilepas dan recv_timeout berhenti.
        let deadline = Instant::now() + FINISH_WAIT;
        while states.recv_timeout(deadline.saturating_duration_since(Instant::now())).is_ok() {}
    }
}

fn run(
    address: &str,
    header: &Header,
    queue: &Receiver<(Track, Packet)>,
    states: &Sender<StreamState>,
) {
    let mut failures = 0;
    loop {
        let mut live_since = None;
        let error = match session(address, header, queue, states, &mut live_since) {
            Ok(()) => return,
            Err(error) => error,
        };
        if live_since.is_some_and(|since: Instant| since.elapsed() > STABLE) {
            failures = 0;
        }
        failures += 1;
        if failures > RETRIES {
            let _ = states.send(StreamState::Failed(error.to_string()));
            return;
        }
        let _ = states.send(StreamState::Reconnecting(failures));
        if !discard(queue, RETRY_WAIT) {
            return;
        }
    }
}

/// Satu koneksi: menulis paket sampai antrean ditutup (Ok) atau koneksi gagal (Err).
fn session(
    address: &str,
    header: &Header,
    queue: &Receiver<(Track, Packet)>,
    states: &Sender<StreamState>,
    live_since: &mut Option<Instant>,
) -> Result<()> {
    let mut muxer = Muxer::network(address, header)?;
    // Paket yang menumpuk selama menyambung sudah basi: buang agar siaran tidak tertinggal.
    while queue.try_recv().is_ok() {}
    *live_since = Some(Instant::now());
    let _ = states.send(StreamState::Live);
    for (track, packet) in queue {
        muxer.write(track, packet)?;
    }
    muxer.finish()
}

/// Membuang paket selama `wait`. False kalau antrean ditutup (siaran dihentikan).
fn discard(queue: &Receiver<(Track, Packet)>, wait: Duration) -> bool {
    let deadline = Instant::now() + wait;
    loop {
        match queue.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
            Ok(_) => {}
            Err(RecvTimeoutError::Timeout) => return true,
            Err(RecvTimeoutError::Disconnected) => return false,
        }
    }
}