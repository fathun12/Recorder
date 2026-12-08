use std::sync::mpsc::Sender;

use recorder_engine::{Command, Volume};
use slint::{ComponentHandle, Model};

use crate::{
    MainWindow, audio_sources, capture_sources, region,
    session::{self, Mode, watch},
};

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
            session::run(&window, &list, &sender, Mode::Record);
        }
    });

    let (weak, list, sender) = (window.as_weak(), targets.clone(), commands.clone());
    window.on_live_toggled(move || {
        let Some(window) = weak.upgrade() else { return };
        if !window.get_recording() {
            session::run(&window, &list, &sender, Mode::Live);
        }
    });

    let (weak, list, sender) = (window.as_weak(), targets, commands.clone());
    window.on_buffer_toggled(move || {
        let Some(window) = weak.upgrade() else { return };
        if !window.get_recording() {
            session::run(&window, &list, &sender, Mode::Buffer);
        }
    });

    let (weak, sender) = (window.as_weak(), commands.clone());
    window.on_audio_record_toggled(move || {
        let Some(window) = weak.upgrade() else { return };
        session::run_audio(&window, &sender);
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