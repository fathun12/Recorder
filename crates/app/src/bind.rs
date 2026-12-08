use std::{
    sync::mpsc::Sender,
    time::{SystemTime, UNIX_EPOCH},
};

use recorder_engine::{Command, Crop, Target, Volume};
use slint::{ComponentHandle, Model};

use crate::{MainWindow, audio_sources, capture_sources, form, region, storage};

type Targets = capture_sources::Shared;

/// Menghubungkan aksi di UI ke perintah engine.
pub fn connect(window: &MainWindow, commands: Sender<Command>) {
    let targets = Targets::default();
    capture_sources::init(window, &targets);
    watch(window, &targets, &commands);
    region::connect(window, &targets, &commands);

    let (weak, list) = (window.as_weak(), targets.clone());
    window.on_add_requested(move || {
        let Some(window) = weak.upgrade() else { return };
        capture_sources::open_dialog(&window, &list);
    });

    let (weak, list) = (window.as_weak(), targets.clone());
    window.on_add_kind_changed(move |kind| {
        let Some(window) = weak.upgrade() else { return };
        capture_sources::fill_choices(&window, &list, kind);
    });

    let (weak, list, sender) = (window.as_weak(), targets.clone(), commands.clone());
    window.on_add_confirmed(move || {
        let Some(window) = weak.upgrade() else { return };
        if capture_sources::add(&window, &list) {
            watch(&window, &list, &sender);
        }
    });

    let (weak, list, sender) = (window.as_weak(), targets.clone(), commands.clone());
    window.on_remove_requested(move || {
        let Some(window) = weak.upgrade() else { return };
        capture_sources::remove(&window, &list);
        watch(&window, &list, &sender);
    });

    let (weak, list, sender) = (window.as_weak(), targets.clone(), commands.clone());
    window.on_source_changed(move || {
        let Some(window) = weak.upgrade() else { return };
        watch(&window, &list, &sender);
    });

    let (weak, list, sender) = (window.as_weak(), targets.clone(), commands.clone());
    window.on_toggle(move || {
        let Some(window) = weak.upgrade() else { return };
        if !window.get_buffering() {
            run(&window, &list, &sender, Mode::Record);
        }
    });

    let (weak, list, sender) = (window.as_weak(), targets.clone(), commands.clone());
    window.on_live_toggled(move || {
        let Some(window) = weak.upgrade() else { return };
        if !window.get_recording() {
            run(&window, &list, &sender, Mode::Live);
        }
    });

    let (weak, list, sender) = (window.as_weak(), targets, commands.clone());
    window.on_buffer_toggled(move || {
        let Some(window) = weak.upgrade() else { return };
        if !window.get_recording() {
            run(&window, &list, &sender, Mode::Buffer);
        }
    });

    let (weak, sender) = (window.as_weak(), commands.clone());
    window.on_audio_record_toggled(move || {
        let Some(window) = weak.upgrade() else { return };
        run_audio(&window, &sender);
    });

    let sender = commands.clone();
    window.on_replay_requested(move || {
        let _ = sender.send(Command::SaveReplay);
    });

    let (weak, sender) = (window.as_weak(), commands.clone());
    window.on_pause_toggled(move || {
        let Some(window) = weak.upgrade() else { return };
        let _ = sender.send(Command::Pause(!window.get_paused()));
    });

    let weak = window.as_weak();
    window.on_audio_add_requested(move || {
        let Some(window) = weak.upgrade() else { return };
        audio_sources::open_dialog(&window);
    });

    let weak = window.as_weak();
    window.on_audio_add_confirmed(move || {
        let Some(window) = weak.upgrade() else { return };
        audio_sources::add(&window);
    });

    let weak = window.as_weak();
    window.on_audio_removed(move |index| {
        let Some(window) = weak.upgrade() else { return };
        audio_sources::remove(&window, index);
    });

    let weak = window.as_weak();
    window.on_source_edited(move |source, gain, muted, denoise| {
        let Some(window) = weak.upgrade() else { return };
        let source = source as usize;
        // Model menyimpan nilai terbaru; form::read membacanya saat settings disimpan.
        let rows = window.get_sources();
        if let Some(mut row) = rows.row_data(source) {
            row.volume = gain;
            row.muted = muted;
            row.denoise = denoise;
            rows.set_row_data(source, row);
        }
        let _ = commands.send(Command::SetVolume(source, Volume { gain, muted }));
    });
}

fn selected(window: &MainWindow, targets: &Targets) -> Option<(Target, Crop)> {
    targets.borrow().active(window)
}

/// Memberi tahu engine sumber mana yang ditampilkan di preview.
pub fn watch(window: &MainWindow, targets: &Targets, commands: &Sender<Command>) {
    let active = selected(window, targets).filter(|_| window.get_show_preview());
    if active.is_none() {
        window.set_preview(Default::default());
    }
    let _ = commands.send(Command::Preview {
        target: active.map(|(target, _)| target),
        cursor: window.get_show_cursor(),
        // Saat memilih region, preview menampilkan sumber utuh supaya area bisa digambar di atasnya.
        crop: if window.get_selecting() {
            Crop::default()
        } else {
            active.map(|(_, crop)| crop).unwrap_or_default()
        },
    });
}

/// Jenis sesi yang dimulai dari tombol.
#[derive(Clone, Copy, PartialEq)]
enum Mode {
    /// Rekam ke file; ikut siaran kalau opsi stream dicentang.
    Record,
    /// Hanya replay buffer, tanpa file dan tanpa siaran.
    Buffer,
    /// Siaran langsung tanpa file (plus replay buffer kalau aktif).
    Live,
}

/// Memulai atau menghentikan sesi sesuai `mode`.
fn run(window: &MainWindow, targets: &Targets, commands: &Sender<Command>, mode: Mode) {
    let file = mode == Mode::Record;
    let running = if file { window.get_recording() } else { window.get_buffering() };
    let command = if running {
        window.set_status("Saving...".into());
        Command::Stop
    } else {
        let Some((target, crop)) = selected(window, targets) else {
            window.set_status("Add a source first".into());
            return;
        };
        // Memulai sesi mengakhiri pemilihan region; preview kembali memakai region tersimpan.
        if window.get_selecting() {
            window.set_selecting(false);
            watch(window, targets, commands);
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
        Command::Start { path, settings, target, crop }
    };
    window.set_busy(true);
    let _ = commands.send(command);
}

/// Rekam audio saja: tanpa layar, hasilnya satu file MKA.
fn run_audio(window: &MainWindow, commands: &Sender<Command>) {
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