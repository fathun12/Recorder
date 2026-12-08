use std::{
    cell::RefCell,
    rc::Rc,
    sync::mpsc::Sender,
    time::{SystemTime, UNIX_EPOCH},
};

use recorder_engine::{Command, Target, TargetInfo};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};

use crate::{MainWindow, form, storage};

type Targets = Rc<RefCell<Vec<TargetInfo>>>;

/// Menghubungkan aksi di UI ke perintah engine.
pub fn connect(window: &MainWindow, commands: Sender<Command>) {
    let targets = Targets::default();
    refresh(window, &targets);
    watch(window, &targets, &commands);

    let (weak, list, sender) = (window.as_weak(), targets.clone(), commands.clone());
    window.on_refresh(move || {
        let Some(window) = weak.upgrade() else { return };
        refresh(&window, &list);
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
    window.on_volumes_changed(move || {
        let Some(window) = weak.upgrade() else { return };
        let settings = form::read(&window);
        let _ = commands.send(Command::SetVolume(0, settings.desktop));
        let _ = commands.send(Command::SetVolume(1, settings.mic));
    });
}

fn refresh(window: &MainWindow, targets: &Targets) {
    let list = recorder_engine::targets();
    let names: Vec<SharedString> = list.iter().map(|info| info.name.as_str().into()).collect();
    *targets.borrow_mut() = list;
    window.set_targets(ModelRc::new(VecModel::from(names)));
    window.set_target_index(0);
}

fn selected(window: &MainWindow, targets: &Targets) -> Option<Target> {
    targets.borrow().get(window.get_target_index() as usize).map(|info| info.target)
}

/// Memberi tahu engine sumber mana yang ditampilkan di preview.
fn watch(window: &MainWindow, targets: &Targets, commands: &Sender<Command>) {
    let target = selected(window, targets).filter(|_| window.get_show_preview());
    if target.is_none() {
        window.set_preview(Default::default());
    }
    let _ = commands.send(Command::Preview { target, cursor: window.get_show_cursor() });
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
        let Some(target) = selected(window, targets) else { return };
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
        Command::Start { path, settings, target }
    };
    window.set_busy(true);
    let _ = commands.send(command);
}