use recorder_core::command::{Target, TargetInfo};
use nokhwa::utils::ApiBackend;
use windows_capture::{monitor::Monitor, window::Window};

/// Layar (utama paling atas) lalu jendela yang bisa direkam.
pub fn targets() -> Vec<TargetInfo> {
    let primary = Monitor::primary().ok().map(|monitor| monitor.as_raw_hmonitor() as usize);
    let mut monitors = Monitor::enumerate().unwrap_or_default();
    monitors.sort_by_key(|monitor| Some(monitor.as_raw_hmonitor() as usize) != primary);

    let screens = monitors.iter().enumerate().map(|(index, monitor)| TargetInfo {
        target: Target::Monitor(monitor.as_raw_hmonitor() as usize),
        name: format!("Screen {}: {}", index + 1, monitor.name().unwrap_or_default()),
    });
    let windows = Window::enumerate().unwrap_or_default().into_iter().filter_map(|window| {
        let title = window.title().ok().filter(|title| !title.is_empty())?;
        Some(TargetInfo {
            target: Target::Window(window.as_raw_hwnd() as usize),
            name: title.chars().take(40).collect(),
        })
    });
    screens.chain(windows).chain(cameras()).collect()
}

/// Webcam. Dicari di thread sendiri karena library kamera menginisialisasi COM sendiri
/// dan bisa bentrok dengan mode COM thread UI.
fn cameras() -> Vec<TargetInfo> {
    let found = std::thread::spawn(|| nokhwa::query(ApiBackend::Auto)).join();
    found
        .ok()
        .and_then(Result::ok)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|info| {
            let index = info.index().as_index().ok()? as usize;
            Some(TargetInfo {
                target: Target::Camera(index),
                name: format!("Camera: {}", info.human_name()),
            })
        })
        .collect()
}