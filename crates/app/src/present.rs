use recorder_engine::Event;

use crate::MainWindow;

/// Menampilkan kabar engine di UI.
pub fn show(window: &MainWindow, event: Event) {
    match event {
        Event::Started { buffer } => {
            window.set_recording(!buffer);
            window.set_buffering(buffer);
            window.set_busy(false);
            window.set_notice("".into());
        }
        Event::Paused(paused) => {
            window.set_paused(paused);
            if paused {
                window.set_status("Paused".into());
                window.set_desktop_level(0.0);
                window.set_mic_level(0.0);
            }
        }
        Event::Preview(image) => {
            // Preview yang terlambat datang diabaikan kalau sudah dimatikan.
            if window.get_show_preview() {
                let mut buffer =
                    slint::SharedPixelBuffer::<slint::Rgba8Pixel>::new(image.width, image.height);
                buffer.make_mut_bytes().copy_from_slice(&image.rgba);
                window.set_preview(slint::Image::from_rgba8(buffer));
            }
        }
        Event::Progress { seconds, levels } => {
            // Saat sedang menyimpan, tulisan status jangan ditimpa.
            if !window.get_busy() {
                let label = if window.get_buffering() { "Buffering" } else { "Recording" };
                let text = format!("{label} {:02}:{:02}", seconds / 60, seconds % 60);
                window.set_status(text.into());
            }
            window.set_desktop_level(meter(levels[0]));
            window.set_mic_level(meter(levels[1]));
        }
        Event::Saved { path, dropped } => {
            idle(window, format!("Saved: {} (dropped {dropped})", path.display()));
        }
        Event::Stopped => idle(window, "Replay buffer stopped".into()),
        Event::Replay(Ok(path)) => window.set_notice(format!("Replay saved: {}", path.display()).into()),
        Event::Replay(Err(message)) => window.set_notice(format!("Replay failed: {message}").into()),
        Event::Failed(message) => idle(window, format!("Failed: {message}")),
    }
}

fn idle(window: &MainWindow, status: String) {
    window.set_recording(false);
    window.set_buffering(false);
    window.set_paused(false);
    window.set_busy(false);
    window.set_desktop_level(0.0);
    window.set_mic_level(0.0);
    window.set_status(status.into());
}

/// Skala dB -60..0 menjadi 0..1.
fn meter(peak: f32) -> f32 {
    ((20.0 * peak.max(1e-6).log10() + 60.0) / 60.0).clamp(0.0, 1.0)
}