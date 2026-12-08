use std::sync::Mutex;

use global_hotkey::{
    GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState,
    hotkey::{Code, HotKey},
};
use slint::ComponentHandle;

use crate::{MainWindow, actions};

/// F9 Rekam/Stop, F10 Jeda/Lanjut. Manager harus tetap hidup, kalau di-drop hotkey dilepas.
pub fn register(window: &MainWindow) -> global_hotkey::Result<GlobalHotKeyManager> {
    let manager = GlobalHotKeyManager::new()?;
    let record = HotKey::new(None, Code::F9);
    let pause = HotKey::new(None, Code::F10);
    let replay = HotKey::new(None, Code::F11);
    let (record_id, pause_id, replay_id) = (record.id(), pause.id(), replay.id());
    manager.register(record)?;
    manager.register(pause)?;
    manager.register(replay)?;

    // Handler berjalan di thread lain, jadi UI disentuh lewat event loop Slint.
    // Mutex supaya closure ini Sync.
    let weak = Mutex::new(window.as_weak());
    GlobalHotKeyEvent::set_event_handler(Some(move |event: GlobalHotKeyEvent| {
        if !matches!(event.state, HotKeyState::Pressed) {
            return;
        }
        let Ok(weak) = weak.lock() else { return };
        let _ = weak.upgrade_in_event_loop(move |window| {
            if event.id == record_id {
                actions::toggle_record(&window);
            } else if event.id == pause_id {
                actions::toggle_pause(&window);
            } else if event.id == replay_id {
                actions::save_replay(&window);
            }
        });
    }));
    Ok(manager)
}