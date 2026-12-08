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

    let (weak, list, sender) = (window.as_weak(), targets, commands.clone());
    window.on_toggle(move || {
        let Some(window) = weak.upgrade() else { return };
        let (status, command) = if window.get_recording() {
            ("Menyimpan...", Command::Stop)
        } else {
            let Some(target) = selected(&window, &list) else { return };
            let settings = form::read(&window);
            storage::save(&settings);
            let seconds = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |t| t.as_secs());
            let path = settings.folder.join(format!("rekaman-{seconds}.mp4"));
            ("Memulai...", Command::Start { path, settings, target })
        };
        window.set_status(status.into());
        window.set_busy(true);
        let _ = sender.send(command);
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