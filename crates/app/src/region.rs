use std::sync::mpsc::Sender;

use recorder_engine::{Command, Crop, Place};
use slint::ComponentHandle;

use crate::{
    MainWindow,
    capture_sources::{self, Shared},
    session::watch,
};

/// Seretan lebih kecil dari ini (pecahan lebar atau tinggi gambar) dianggap klik biasa.
const MIN_SIZE: f32 = 0.02;
/// Nilai `selecting` di main.slint.
const CROP: i32 = 1;
const PLACE: i32 = 2;

/// Menghubungkan tombol Region dan Place serta seretan di preview.
pub fn connect(window: &MainWindow, sources: &Shared, commands: &Sender<Command>) {
    let (weak, list, sender) = (window.as_weak(), sources.clone(), commands.clone());
    window.on_region_requested(move || {
        let Some(window) = weak.upgrade() else { return };
        let hint = "Drag on the preview to select the part of the source to record. \
                    Click without dragging to use the whole source.";
        toggle(&window, CROP, hint, &list, &sender);
    });

    let (weak, list, sender) = (window.as_weak(), sources.clone(), commands.clone());
    window.on_place_requested(move || {
        let Some(window) = weak.upgrade() else { return };
        let hint = "Drag on the preview to place the selected source. \
                    Click without dragging to reset its position.";
        toggle(&window, PLACE, hint, &list, &sender);
    });

    let (weak, list, sender) = (window.as_weak(), sources.clone(), commands.clone());
    window.on_region_dragged(move |x1, y1, x2, y2| {
        let Some(window) = weak.upgrade() else { return };
        let area = drag_box(x1, y1, x2, y2);
        match window.get_selecting() {
            CROP => {
                let crop = area.map_or_else(Crop::default, |(x, y, width, height)| Crop { x, y, width, height });
                capture_sources::set_crop(&window, &list, crop);
            }
            PLACE => {
                let place = area
                    .map_or(capture_sources::CORNER, |(x, y, width, height)| Place { x, y, width, height });
                capture_sources::set_place(&window, &list, place);
            }
            _ => return,
        }
        window.set_selecting(0);
        window.set_notice("".into());
        watch(&window, &list, &sender);
    });
}

/// Masuk atau keluar dari mode memilih; preview menyesuaikan.
fn toggle(window: &MainWindow, mode: i32, hint: &str, list: &Shared, sender: &Sender<Command>) {
    if window.get_selecting() == mode {
        window.set_selecting(0);
        window.set_notice("".into());
    } else {
        if !window.get_show_preview() {
            window.set_notice("Turn on the preview in Settings first".into());
            return;
        }
        window.set_selecting(mode);
        window.set_notice(hint.into());
    }
    watch(window, list, sender);
}

/// Dua titik seretan (pecahan gambar, boleh di luar 0..1) menjadi kotak x, y, lebar, tinggi.
/// None kalau seretannya terlalu kecil.
fn drag_box(x1: f32, y1: f32, x2: f32, y2: f32) -> Option<(f32, f32, f32, f32)> {
    let [x1, y1, x2, y2] =
        [x1, y1, x2, y2].map(|value| if value.is_finite() { value.clamp(0.0, 1.0) } else { 0.0 });
    let (width, height) = ((x1 - x2).abs(), (y1 - y2).abs());
    (width >= MIN_SIZE && height >= MIN_SIZE).then_some((x1.min(x2), y1.min(y2), width, height))
}