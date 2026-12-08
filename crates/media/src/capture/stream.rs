use std::{sync::mpsc, time::Duration};

use recorder_core::command::{Crop, Target};
use windows::{
    Win32::Graphics::Direct3D11::*,
    core::{Error, Interface},
};
use windows_capture::{
    capture::{CaptureControl, Context, GraphicsCaptureApiHandler},
    frame::Frame,
    graphics_capture_api::InternalCaptureControl,
    monitor::Monitor,
    settings::*,
    window::Window,
};

use crate::gpu::LatestFrame;

/// Bagian frame yang diambil: x, y, lebar, tinggi (piksel).
type Region = (u32, u32, u32, u32);

struct Handler {
    device: ID3D11Device,
    context: ID3D11DeviceContext,
    latest: Option<LatestFrame>,
    ready: mpsc::Sender<LatestFrame>,
    crop: Crop,
    /// Texture tujuan harus bisa dibuka device lain (dipakai scene).
    shared: bool,
    /// Ditetapkan dari frame pertama.
    region: Region,
}

// Aman: objek D3D11 hanya dipakai dengan multithread protection aktif.
unsafe impl Send for Handler {}

/// Bagian frame yang direkam: potongan (pecahan frame), dijepit ke ukuran frame dan dibuat
/// genap (syarat NV12). Lebar atau tinggi 0 berarti sampai tepi frame.
fn region_of(crop: Crop, width: u32, height: u32) -> Region {
    let pixels = |fraction: f32, size: u32| (fraction.clamp(0.0, 1.0) * size as f32) as u32;
    let x = pixels(crop.x, width).min(width.saturating_sub(2)) & !1;
    let y = pixels(crop.y, height).min(height.saturating_sub(2)) & !1;
    let w = if crop.width <= 0.0 { width - x } else { pixels(crop.width, width).min(width - x) };
    let h = if crop.height <= 0.0 { height - y } else { pixels(crop.height, height).min(height - y) };
    (x, y, (w & !1).max(2), (h & !1).max(2))
}

impl Handler {
    /// Texture tujuan berukuran sebesar region, bukan sebesar layar penuh.
    fn create_latest(&self, source: &ID3D11Texture2D) -> Result<LatestFrame, Error> {
        let mut desc = D3D11_TEXTURE2D_DESC::default();
        let mut texture = None;
        // Aman: pointer menunjuk variabel lokal yang valid.
        unsafe {
            source.GetDesc(&mut desc);
            desc.Width = self.region.2;
            desc.Height = self.region.3;
            desc.Usage = D3D11_USAGE_DEFAULT;
            desc.BindFlags = (D3D11_BIND_SHADER_RESOURCE.0 | D3D11_BIND_RENDER_TARGET.0) as u32;
            desc.CPUAccessFlags = 0;
            desc.MiscFlags = if self.shared { D3D11_RESOURCE_MISC_SHARED.0 as u32 } else { 0 };
            self.device.CreateTexture2D(&desc, None, Some(&mut texture))?;
        }
        Ok(LatestFrame {
            device: self.device.clone(),
            context: self.context.clone(),
            texture: texture.ok_or_else(Error::empty)?,
            width: desc.Width,
            height: desc.Height,
        })
    }
}

impl GraphicsCaptureApiHandler for Handler {
    type Flags = (mpsc::Sender<LatestFrame>, Crop, bool);
    type Error = Error;

    fn new(ctx: Context<Self::Flags>) -> Result<Self, Error> {
        // Aman: hanya mengubah mode penguncian context.
        unsafe {
            let _ = ctx.device_context.cast::<ID3D11Multithread>()?.SetMultithreadProtected(true);
        }
        let (ready, crop, shared) = ctx.flags;
        Ok(Self {
            device: ctx.device,
            context: ctx.device_context,
            latest: None,
            ready,
            crop,
            shared,
            region: (0, 0, 0, 0),
        })
    }

    fn on_frame_arrived(
        &mut self,
        frame: &mut Frame,
        _: InternalCaptureControl,
    ) -> Result<(), Error> {
        let source = frame.as_raw_texture();
        let mut desc = D3D11_TEXTURE2D_DESC::default();
        // Aman: pointer menunjuk variabel lokal yang valid.
        unsafe { source.GetDesc(&mut desc) };
        let first = self.latest.is_none();
        if first {
            self.region = region_of(self.crop, desc.Width, desc.Height);
            self.latest = Some(self.create_latest(source)?);
        }
        if let Some(latest) = &self.latest {
            let (x, y, width, height) = self.region;
            // Jendela bisa berubah ukuran: area salin dibatasi ukuran frame sekarang.
            let area = D3D11_BOX {
                left: x,
                top: y,
                front: 0,
                right: (x + width).min(desc.Width),
                bottom: (y + height).min(desc.Height),
                back: 1,
            };
            if area.right > area.left && area.bottom > area.top {
                // Aman: kedua texture berasal dari device yang sama; area di dalam batas keduanya.
                unsafe {
                    self.context.CopySubresourceRegion(
                        &latest.texture, 0, 0, 0, 0, source, 0, Some(&area),
                    );
                    // Tanpa Flush, device lain bisa membaca texture bersama yang belum selesai ditulis.
                    if self.shared {
                        self.context.Flush();
                    }
                }
            }
            if first {
                let _ = self.ready.send(latest.clone());
            }
        }
        Ok(())
    }
}

pub struct ScreenCapture {
    control: Option<CaptureControl<Handler, Error>>,
    pub frame: LatestFrame,
    _camera: Option<super::camera::Camera>,
}

impl ScreenCapture {
    pub fn start(target: Target, cursor: bool, crop: Crop, shared: bool) -> crate::Result<Self> {
        if let Target::Camera(index) = target {
            let camera = super::camera::Camera::start(index, shared)?;
            let frame = camera.frame.clone();
            return Ok(Self { control: None, _camera: Some(camera), frame });
        }
        let (ready, receiver) = mpsc::channel();
        let cursor = if cursor {
            CursorCaptureSettings::WithCursor
        } else {
            CursorCaptureSettings::WithoutCursor
        };
        // Makro karena layar dan jendela berbeda tipe.
        macro_rules! run {
            ($item:expr) => {
                Handler::start_free_threaded(Settings::new(
                    $item,
                    cursor,
                    DrawBorderSettings::WithoutBorder,
                    SecondaryWindowSettings::Default,
                    MinimumUpdateIntervalSettings::Default,
                    DirtyRegionSettings::Default,
                    ColorFormat::Bgra8,
                    (ready, crop, shared),
                ))?
            };
        }
        let control = match target {
            Target::Monitor(handle) => run!(Monitor::from_raw_hmonitor(handle as *mut _)),
            Target::Window(handle) => run!(Window::from_raw_hwnd(handle as *mut _)),
            Target::Camera(_) => return Err("camera is handled before this point".into()),
        };
        let frame = receiver
            .recv_timeout(Duration::from_secs(5))
            .map_err(|_| "no frames received (is the window minimized?)")?;
        Ok(Self { control: Some(control), _camera: None, frame })
    }
}

impl Drop for ScreenCapture {
    fn drop(&mut self) {
        if let Some(control) = self.control.take() {
            // Gagal berhenti tidak boleh membatalkan rekaman (misalnya jendela sudah ditutup).
            let _ = control.stop();
        }
    }
}