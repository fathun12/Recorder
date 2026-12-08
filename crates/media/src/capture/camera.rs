use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread::{self, JoinHandle},
    time::Duration,
};

use nokhwa::{
    Camera as Device,
    pixel_format::RgbAFormat,
    utils::{CameraFormat, CameraIndex, FrameFormat, RequestedFormat, RequestedFormatType},
};
use windows::{
    Win32::{
        Foundation::HMODULE,
        Graphics::{
            Direct3D::D3D_DRIVER_TYPE_HARDWARE,
            Direct3D11::*,
            Dxgi::{Common::*, IDXGIAdapter},
        },
    },
    core::{Error, Interface},
};

use crate::{Result, gpu::LatestFrame};

/// Hasil membuka kamera: frame pertama yang siap dipakai, atau pesan kegagalan.
type Opened = std::result::Result<LatestFrame, String>;

/// Webcam yang terus menulis frame terbaru ke satu texture D3D11, seperti capture layar.
pub struct Camera {
    pub frame: LatestFrame,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Camera {
    pub fn start(index: usize, shared: bool) -> Result<Self> {
        let stop = Arc::new(AtomicBool::new(false));
        let flag = stop.clone();
        let (ready, receiver) = mpsc::channel();
        // Kamera dibuka di thread sendiri: objek kameranya tidak boleh berpindah thread.
        let thread = thread::spawn(move || {
            if let Err(error) = run(index, shared, &ready, &flag) {
                let _ = ready.send(Err(error.to_string()));
            }
        });
        let frame = match receiver.recv_timeout(Duration::from_secs(10)) {
            Ok(Ok(frame)) => frame,
            Ok(Err(message)) => return Err(message.into()),
            Err(_) => {
                stop.store(true, Ordering::Relaxed);
                return Err("camera did not respond".into());
            }
        };
        Ok(Self { frame, stop, thread: Some(thread) })
    }
}

impl Drop for Camera {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn run(index: usize, shared: bool, ready: &mpsc::Sender<Opened>, stop: &AtomicBool) -> Result<()> {
    // Minta format terdekat dengan 720p 30 FPS; kamera memilih yang paling mendekati.
    let wanted = CameraFormat::new_from(1280, 720, FrameFormat::MJPEG, 30);
    let request = RequestedFormat::new::<RgbAFormat>(RequestedFormatType::Closest(wanted));
    let mut camera = Device::new(CameraIndex::Index(index as u32), request)?;
    camera.open_stream()?;

    let mut target: Option<LatestFrame> = None;
    while !stop.load(Ordering::Relaxed) {
        let image = camera.frame()?.decode_image::<RgbAFormat>()?;
        let (width, height) = (image.width(), image.height());
        let mut pixels = image.into_raw();
        // Library memberi RGBA, texture D3D11 kita BGRA.
        for pixel in pixels.chunks_exact_mut(4) {
            pixel.swap(0, 2);
        }
        // Ukuran texture dibuat genap (syarat NV12) dari frame pertama.
        if target.is_none() {
            let frame = create_frame(width & !1, height & !1, shared)?;
            let _ = ready.send(Ok(frame.clone()));
            target = Some(frame);
        }
        let Some(frame) = &target else { continue };
        if width & !1 != frame.width || height & !1 != frame.height {
            continue;
        }
        // Aman: `pixels` berisi height baris selebar width * 4 byte, cukup untuk texture
        // yang tidak lebih besar dari frame; multithread protection aktif di context.
        unsafe {
            frame.context.UpdateSubresource(&frame.texture, 0, None, pixels.as_ptr().cast(), width * 4, 0);
            // Tanpa Flush, device lain bisa membaca texture bersama yang belum selesai ditulis.
            if shared {
                frame.context.Flush();
            }
        }
    }
    Ok(())
}

/// Device D3D11 sendiri untuk kamera, dengan texture BGRA sebesar frame kamera.
fn create_frame(width: u32, height: u32, shared: bool) -> Result<LatestFrame> {
    let (mut device, mut context) = (None, None);
    // Aman: pointer menunjuk variabel lokal yang valid selama pemanggilan.
    unsafe {
        D3D11CreateDevice(
            None::<&IDXGIAdapter>,
            D3D_DRIVER_TYPE_HARDWARE,
            HMODULE::default(),
            D3D11_CREATE_DEVICE_BGRA_SUPPORT,
            None,
            D3D11_SDK_VERSION,
            Some(&mut device),
            None,
            Some(&mut context),
        )?;
    }
    let device: ID3D11Device = device.ok_or_else(Error::empty)?;
    let context: ID3D11DeviceContext = context.ok_or_else(Error::empty)?;
    // Aman: hanya mengubah mode penguncian context, seperti di capture layar.
    unsafe {
        let _ = context.cast::<ID3D11Multithread>()?.SetMultithreadProtected(true);
    }
    let desc = D3D11_TEXTURE2D_DESC {
        Width: width,
        Height: height,
        MipLevels: 1,
        ArraySize: 1,
        Format: DXGI_FORMAT_B8G8R8A8_UNORM,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        Usage: D3D11_USAGE_DEFAULT,
        BindFlags: (D3D11_BIND_SHADER_RESOURCE.0 | D3D11_BIND_RENDER_TARGET.0) as u32,
        CPUAccessFlags: 0,
        MiscFlags: if shared { D3D11_RESOURCE_MISC_SHARED.0 as u32 } else { 0 },
    };
    let mut texture = None;
    // Aman: `desc` dan `texture` adalah variabel lokal yang valid.
    unsafe { device.CreateTexture2D(&desc, None, Some(&mut texture))? };
    Ok(LatestFrame { device, context, texture: texture.ok_or_else(Error::empty)?, width, height })
}