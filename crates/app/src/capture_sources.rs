use std::{cell::RefCell, rc::Rc};

use recorder_engine::{Crop, Target, TargetInfo};
use slint::{ModelRc, SharedString, StandardListViewItem, VecModel};

use crate::MainWindow;

pub type Shared = Rc<RefCell<CaptureSources>>;

/// Satu sumber di panel: layar atau jendela, dengan potongan (region) kalau ada.
struct Added {
    target: Target,
    name: String,
    crop: Crop,
}

/// Daftar sumber tangkapan (layar atau jendela) di panel Sources.
/// Satu sumber aktif sekaligus: baris yang dipilih.
#[derive(Default)]
pub struct CaptureSources {
    /// Layar dan jendela yang ada saat dialog dibuka.
    available: Vec<TargetInfo>,
    /// Isi dropdown dialog: indeks ke `available`, sudah disaring menurut jenis.
    choices: Vec<usize>,
    /// Sumber yang sudah ditambahkan; urutan sama dengan baris di panel.
    added: Vec<Added>,
}

impl CaptureSources {
    /// Sumber dan potongan yang dipilih di panel; None kalau daftar kosong.
    pub fn active(&self, window: &MainWindow) -> Option<(Target, Crop)> {
        let row = usize::try_from(window.get_capture_index()).ok()?;
        self.added.get(row).map(|added| (added.target, added.crop))
    }
}

/// Urutan jenis sama dengan daftar di dialog Add Source (main.slint): 0 layar, 1 jendela.
fn matches_kind(target: Target, kind: i32) -> bool {
    matches!((target, kind), (Target::Monitor(_), 0) | (Target::Window(_), 1))
}

/// Daftar awal berisi layar pertama, seperti pilihan bawaan sebelumnya.
pub fn init(window: &MainWindow, shared: &Shared) {
    let mut guard = shared.borrow_mut();
    let state: &mut CaptureSources = &mut guard;
    state.available = recorder_engine::targets();
    if let Some(first) = state.available.first() {
        state.added.push(Added {
            target: first.target,
            name: first.name.clone(),
            crop: Crop::default(),
        });
    }
    show_list(window, state);
    window.set_capture_index(if state.added.is_empty() { -1 } else { 0 });
}

/// Dialog Add Source dibuka: baca ulang layar dan jendela, kosongkan isian region.
pub fn open_dialog(window: &MainWindow, shared: &Shared) {
    shared.borrow_mut().available = recorder_engine::targets();
    window.set_crop_x("".into());
    window.set_crop_y("".into());
    window.set_crop_width("".into());
    window.set_crop_height("".into());
    fill_choices(window, shared, 0);
}

/// Mengisi dropdown dialog dengan layar atau jendela yang cocok dengan `kind`.
pub fn fill_choices(window: &MainWindow, shared: &Shared, kind: i32) {
    let mut guard = shared.borrow_mut();
    let state: &mut CaptureSources = &mut guard;
    state.choices = (0..state.available.len())
        .filter(|&index| matches_kind(state.available[index].target, kind))
        .collect();
    let names: Vec<SharedString> =
        state.choices.iter().map(|&index| state.available[index].name.as_str().into()).collect();
    window.set_targets(ModelRc::new(VecModel::from(names)));
    window.set_add_kind(kind);
    window.set_target_index(0);
}

/// Tombol Add: menambahkan pilihan dropdown (dengan region kalau diisi) dan menjadikannya aktif.
pub fn add(window: &MainWindow, shared: &Shared) -> bool {
    let mut guard = shared.borrow_mut();
    let state: &mut CaptureSources = &mut guard;
    let Some(&choice) =
        usize::try_from(window.get_target_index()).ok().and_then(|index| state.choices.get(index))
    else {
        return false;
    };
    let crop = read_crop(window);
    let info = &state.available[choice];
    state.added.push(Added { target: info.target, name: label(&info.name, crop), crop });
    show_list(window, state);
    window.set_capture_index(state.added.len() as i32 - 1);
    window.set_add_open(false);
    true
}

/// Tombol Remove: membuang baris terpilih; pilihan pindah ke baris terdekat.
pub fn remove(window: &MainWindow, shared: &Shared) {
    let mut guard = shared.borrow_mut();
    let state: &mut CaptureSources = &mut guard;
    let Ok(row) = usize::try_from(window.get_capture_index()) else { return };
    if row >= state.added.len() {
        return;
    }
    state.added.remove(row);
    show_list(window, state);
    let last = state.added.len() as i32 - 1;
    window.set_capture_index(window.get_capture_index().min(last));
}

/// Isian yang kosong atau bukan angka dianggap 0.
fn read_crop(window: &MainWindow) -> Crop {
    let number = |text: SharedString| text.trim().parse::<u32>().unwrap_or(0);
    Crop {
        x: number(window.get_crop_x()),
        y: number(window.get_crop_y()),
        width: number(window.get_crop_width()),
        height: number(window.get_crop_height()),
    }
}

fn label(name: &str, crop: Crop) -> String {
    if crop == Crop::default() {
        name.to_string()
    } else {
        format!("{name} [{},{} {}x{}]", crop.x, crop.y, crop.width, crop.height)
    }
}

fn show_list(window: &MainWindow, state: &CaptureSources) {
    let rows: Vec<StandardListViewItem> = state
        .added
        .iter()
        .map(|added| {
            let mut item = StandardListViewItem::default();
            item.text = added.name.as_str().into();
            item
        })
        .collect();
    window.set_capture_list(ModelRc::new(VecModel::from(rows)));
}