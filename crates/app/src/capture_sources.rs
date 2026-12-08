use std::{cell::RefCell, rc::Rc};

use recorder_engine::{Crop, Layer, Place, Target, TargetInfo};
use slint::{ModelRc, SharedString, StandardListViewItem, VecModel};

use crate::MainWindow;

pub type Shared = Rc<RefCell<CaptureSources>>;

/// Letak bawaan sumber kedua dan seterusnya: pojok kanan bawah kanvas.
pub const CORNER: Place = Place { x: 0.65, y: 0.65, width: 0.33, height: 0.33 };

/// Satu lapisan scene: layar atau jendela, bagian yang diambil, dan letaknya di kanvas.
struct Added {
    target: Target,
    name: String,
    crop: Crop,
    place: Place,
}

/// Daftar sumber video di panel Sources. Semuanya masuk scene, yang pertama paling bawah.
/// Baris yang dipilih hanya menentukan sumber mana yang diubah (Region, Place, Remove).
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
    /// Seluruh scene. Sumber pertama selalu memenuhi kanvas.
    pub fn layers(&self) -> Vec<Layer> {
        self.added
            .iter()
            .enumerate()
            .map(|(index, added)| Layer {
                target: added.target,
                crop: added.crop,
                place: if index == 0 { Place::default() } else { added.place },
            })
            .collect()
    }

    /// Yang ditampilkan di preview: scene, kecuali saat memilih region, yaitu sumber terpilih utuh
    /// supaya area bisa digambar di atasnya.
    pub fn preview_layers(&self, window: &MainWindow) -> Vec<Layer> {
        if window.get_selecting() != 1 {
            return self.layers();
        }
        usize::try_from(window.get_capture_index())
            .ok()
            .and_then(|row| self.added.get(row))
            .map(|added| Layer { target: added.target, crop: Crop::default(), place: Place::default() })
            .into_iter()
            .collect()
    }
}

/// Urutan jenis sama dengan daftar di dialog Add Source (main.slint): 0 layar, 1 jendela.
fn matches_kind(target: Target, kind: i32) -> bool {
    matches!((target, kind), (Target::Monitor(_), 0) | (Target::Window(_), 1) | (Target::Camera(_), 2))
}

/// Daftar awal berisi layar pertama.
pub fn init(window: &MainWindow, shared: &Shared) {
    let mut guard = shared.borrow_mut();
    let state: &mut CaptureSources = &mut guard;
    state.available = recorder_engine::targets();
    if let Some(first) = state.available.first() {
        state.added.push(Added {
            target: first.target,
            name: first.name.clone(),
            crop: Crop::default(),
            place: CORNER,
        });
    }
    show_list(window, state);
    window.set_capture_index(if state.added.is_empty() { -1 } else { 0 });
}

/// Dialog Add Source dibuka: baca ulang layar dan jendela yang ada sekarang.
pub fn open_dialog(window: &MainWindow, shared: &Shared) {
    shared.borrow_mut().available = recorder_engine::targets();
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

/// Tombol Add: menambahkan pilihan dropdown sebagai lapisan paling atas.
pub fn add(window: &MainWindow, shared: &Shared) -> bool {
    let mut guard = shared.borrow_mut();
    let state: &mut CaptureSources = &mut guard;
    let Some(&choice) =
        usize::try_from(window.get_target_index()).ok().and_then(|index| state.choices.get(index))
    else {
        return false;
    };
    let info = &state.available[choice];
    state.added.push(Added {
        target: info.target,
        name: info.name.clone(),
        crop: Crop::default(),
        place: CORNER,
    });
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

/// Menyimpan bagian yang diambil untuk baris terpilih (Crop::default() = seluruh sumber).
pub fn set_crop(window: &MainWindow, shared: &Shared, crop: Crop) {
    edit(window, shared, |added| added.crop = crop);
}

/// Menyimpan letak di kanvas untuk baris terpilih.
pub fn set_place(window: &MainWindow, shared: &Shared, place: Place) {
    edit(window, shared, |added| added.place = place);
}

fn edit(window: &MainWindow, shared: &Shared, change: impl FnOnce(&mut Added)) {
    let mut guard = shared.borrow_mut();
    let state: &mut CaptureSources = &mut guard;
    let row = window.get_capture_index();
    let Some(added) = usize::try_from(row).ok().and_then(|row| state.added.get_mut(row)) else {
        return;
    };
    change(added);
    show_list(window, state);
    // Model baru bisa mengosongkan pilihan; kembalikan ke baris yang sama.
    window.set_capture_index(row);
}

fn show_list(window: &MainWindow, state: &CaptureSources) {
    let rows: Vec<StandardListViewItem> = state
        .added
        .iter()
        .map(|added| {
            let mut item = StandardListViewItem::default();
            item.text = if added.crop == Crop::default() {
                added.name.as_str().into()
            } else {
                format!("{} [region]", added.name).into()
            };
            item
        })
        .collect();
    window.set_capture_list(ModelRc::new(VecModel::from(rows)));
}