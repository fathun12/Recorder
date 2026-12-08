use std::sync::mpsc::Sender;

use recorder_engine::{Command, Crop};
use slint::ComponentHandle;

use crate::{
    MainWindow,
    bind::watch,
    capture_sources::{self, Shared},
};

/// Seretan lebih kecil dari ini (pecahan lebar atau tinggi gambar) dianggap klik biasa.
const MIN_SIZE: f32 = 0.02;

/// Menghubungkan tombol Region dan seretan di preview.
pub fn connect(window: &MainWindow, sources: &Shared, commands: &Sender<Command>) {
    let (weak, list, sender) = (window.as_weak(), sources.clone(), commands.clone());
    window.on_region_requested(move || {
        let Some(window) = weak.upgrade() else { return };
        if !window.get_selecting() && !window.get_show_preview() {
            window.set_notice("Turn on the preview in Settings to select a region".into());
            return;
        }
        let selecting = !window.get_selecting();
        window.set_selecting(selecting);
        let hint = if selecting {
            "Drag on the preview to select the region. Click without dragging to use the whole source."
        } else {
            ""
        };
        window.set_notice(hint.into());
        // Saat memilih, watch() menampilkan sumber utuh; saat batal, region tersimpan.
        watch(&window, &list, &sender);
    });

    let (weak, list, sender) = (window.as_weak(), sources.clone(), commands.clone());
    window.on_region_dragged(move |x1, y1, x2, y2| {
        let Some(window) = weak.upgrade() else { return };
        capture_sources::set_crop(&window, &list, crop_of(x1, y1, x2, y2));
        window.set_selecting(false);
        window.set_notice("".into());
        watch(&window, &list, &sender);
    });
}

/// Dua titik seretan (pecahan gambar, boleh di luar 0..1) menjadi potongan.
/// Seretan terlalu kecil berarti tanpa potongan.
fn crop_of(x1: f32, y1: f32, x2: f32, y2: f32) -> Crop {
    let [x1, y1, x2, y2] = [x1, y1, x2, y2].map(|v| if v.is_finite() { v.clamp(0.0, 1.0) } else { 0.0 });
    let (width, height) = ((x1 - x2).abs(), (y1 - y2).abs());
    if width < MIN_SIZE || height < MIN_SIZE {
        return Crop::default();
    }
    Crop { x: x1.min(x2), y: y1.min(y2), width, height }
}