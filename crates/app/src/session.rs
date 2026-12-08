use std::{
    sync::mpsc::Sender,
    time::{SystemTime, UNIX_EPOCH},
};

use recorder_engine::Command;

use crate::{MainWindow, capture_sources::Shared, form, storage};

/// Memberi tahu engine apa yang ditampilkan di preview.
pub fn watch(window: &MainWindow, sources: &Shared, commands: &Sender<Command>) {
    let layers =
        if window.get_show_preview() { sources.borrow().preview_layers(window) } else { Vec::new() };
    if layers.is_empty() {
        window.set_preview(Default::default());
    }
    let _ = commands.send(Command::Preview { layers, cursor: window.get_show_cursor() });
}

/// Jenis sesi yang dimulai dari tombol.
#[derive(Clone, Copy, PartialEq)]
pub enum Mode {
    /// Rekam ke file; ikut siaran kalau opsi stream dicentang.
    Record,
    /// Hanya replay buffer, tanpa file dan tanpa siaran.
    Buffer,
    /// Siaran langsung tanpa file (plus replay buffer kalau aktif).
    Live,
}

/// Memulai atau menghentikan sesi sesuai `mode`.
pub fn run(window: &MainWindow, sources: &Shared, commands: &Sender<Command>, mode: Mode) {
    let file = mode == Mode::Record;
    let running = if file { window.get_recording() } else { window.get_buffering() };
    let command = if running {
        window.set_status("Saving...".into());
        Command::Stop
    } else {
        let layers = sources.borrow().layers();
        if layers.is_empty() {
            window.set_status("Add a source first".into());
            return;
        }
        // Memulai sesi mengakhiri pemilihan region atau letak; preview kembali ke scene tersimpan.
        if window.get_selecting() != 0 {
            window.set_selecting(0);
            watch(window, sources, commands);
        }
        let mut settings = form::read(window);
        if mode == Mode::Buffer && settings.replay == 0 {
            window.set_status("Choose a replay length first".into());
            return;
        }
        storage::save(&settings);
        // Yang tersimpan tetap pilihan user; penyesuaian ini hanya untuk sesi ini.
        match mode {
            Mode::Record => {}
            Mode::Buffer => settings.stream = false,
            Mode::Live => settings.stream = true,
        }
        let seconds = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |t| t.as_secs());
        let path = file.then(|| settings.folder.join(format!("recording-{seconds}.mp4")));
        window.set_status("Starting...".into());
        Command::Start { path, settings, layers }
    };
    window.set_busy(true);
    let _ = commands.send(command);
}

/// Rekam audio saja: tanpa layar, hasilnya satu file MKA.
pub fn run_audio(window: &MainWindow, commands: &Sender<Command>) {
    let command = if window.get_recording() {
        window.set_status("Saving...".into());
        Command::Stop
    } else {
        let settings = form::read(window);
        storage::save(&settings);
        let seconds = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |t| t.as_secs());
        let path = settings.folder.join(format!("audio-{seconds}.mka"));
        window.set_audio_only(true);
        window.set_status("Starting...".into());
        Command::StartAudio { path, settings }
    };
    window.set_busy(true);
    let _ = commands.send(command);
}