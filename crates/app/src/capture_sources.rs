use std::{cell::RefCell, rc::Rc};

use recorder_engine::{Target, TargetInfo};
use slint::{ModelRc, SharedString, StandardListViewItem, VecModel};

use crate::MainWindow;

pub type Shared = Rc<RefCell<CaptureSources>>;

/// Daftar sumber tangkapan (layar atau jendela) di panel Sources.
/// Satu sumber aktif sekaligus: baris yang dipilih.
#[derive(Default)]
pub struct CaptureSources {
    /// Layar dan jendela yang ada saat dialog dibuka.
    available: Vec<TargetInfo>,
    /// Isi dropdown dialog: indeks ke `available`, sudah disaring menurut jenis.
    choices: Vec<usize>,
    /// Sumber yang sudah ditambahkan; urutan sama dengan baris di panel.
    added: Vec<(Target, String)>,
}

impl CaptureSources {
    /// Sumber yang dipilih di panel; None kalau daftar kosong.
    pub fn active(&self, window: &MainWindow) -> Option<Target> {
        let row = usize::try_from(window.get_capture_index()).ok()?;
        self.added.get(row).map(|(target, _)| *target)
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
        state.added.push((first.target, first.name.clone()));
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

/// Tombol Add: menambahkan pilihan dropdown ke daftar dan menjadikannya aktif.
pub fn add(window: &MainWindow, shared: &Shared) -> bool {
    let mut guard = shared.borrow_mut();
    let state: &mut CaptureSources = &mut guard;
    let Some(&choice) =
        usize::try_from(window.get_target_index()).ok().and_then(|index| state.choices.get(index))
    else {
        return false;
    };
    let info = &state.available[choice];
    state.added.push((info.target, info.name.clone()));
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

fn show_list(window: &MainWindow, state: &CaptureSources) {
    let rows: Vec<StandardListViewItem> = state
        .added
        .iter()
        .map(|(_, name)| {
            let mut item = StandardListViewItem::default();
            item.text = name.as_str().into();
            item
        })
        .collect();
    window.set_capture_list(ModelRc::new(VecModel::from(rows)));
}