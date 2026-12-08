use std::sync::Mutex;

use slint::ComponentHandle;
use tray_icon::{
    Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent,
    menu::{Menu, MenuEvent, MenuItem},
};

use crate::{MainWindow, actions};

const SHOW: &str = "show";
const RECORD: &str = "record";
const PAUSE: &str = "pause";
const REPLAY: &str = "replay";
const QUIT: &str = "quit";

/// Ikon tray dengan menu. Hasilnya harus disimpan selama aplikasi jalan.
pub fn create(window: &MainWindow) -> Result<TrayIcon, Box<dyn std::error::Error>> {
    let menu = Menu::new();
    let items = [
        MenuItem::with_id(SHOW, "Show", true, None),
        MenuItem::with_id(RECORD, "Record / Stop", true, None),
        MenuItem::with_id(PAUSE, "Pause / Resume", true, None),
        MenuItem::with_id(REPLAY, "Save replay", true, None),
        MenuItem::with_id(QUIT, "Quit", true, None),
    ];
    for item in &items {
        menu.append(item)?;
    }
    let tray = TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_menu_on_left_click(false)
        .with_tooltip("Recorder")
        .with_icon(icon()?)
        .build()?;

    // Handler berjalan di thread lain; UI disentuh lewat event loop Slint.
    let weak = Mutex::new(window.as_weak());
    MenuEvent::set_event_handler(Some(move |event: MenuEvent| {
        let id = event.id.0;
        if id == QUIT {
            let _ = slint::invoke_from_event_loop(|| {
                let _ = slint::quit_event_loop();
            });
            return;
        }
        let Ok(weak) = weak.lock() else { return };
        let _ = weak.upgrade_in_event_loop(move |window| match id.as_str() {
            SHOW => {
                let _ = window.show();
            }
            RECORD => actions::toggle_record(&window),
            PAUSE => actions::toggle_pause(&window),
            REPLAY => actions::save_replay(&window),
            _ => {}
        });
    }));

    // Klik kiri pada ikon menampilkan jendela.
    let weak = Mutex::new(window.as_weak());
    TrayIconEvent::set_event_handler(Some(move |event: TrayIconEvent| {
        let TrayIconEvent::Click {
            button: MouseButton::Left,
            button_state: MouseButtonState::Up,
            ..
        } = event
        else {
            return;
        };
        let Ok(weak) = weak.lock() else { return };
        let _ = weak.upgrade_in_event_loop(|window| {
            let _ = window.show();
        });
    }));
    Ok(tray)
}

/// Lingkaran merah, digambar di kode supaya tidak butuh file gambar.
fn icon() -> Result<Icon, tray_icon::BadIcon> {
    const SIZE: u32 = 32;
    let center = (SIZE as f32 - 1.0) / 2.0;
    let mut rgba = Vec::with_capacity((SIZE * SIZE * 4) as usize);
    for y in 0..SIZE {
        for x in 0..SIZE {
            let (dx, dy) = (x as f32 - center, y as f32 - center);
            let inside = dx * dx + dy * dy <= 14.0 * 14.0;
            rgba.extend_from_slice(if inside { &[220, 40, 40, 255] } else { &[0, 0, 0, 0] });
        }
    }
    Icon::from_rgba(rgba, SIZE, SIZE)
}