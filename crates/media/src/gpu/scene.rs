use std::mem::ManuallyDrop;

use recorder_core::command::Place;
use windows::{
    Win32::{
        Foundation::RECT,
        Graphics::{
            Direct3D11::*,
            Dxgi::{Common::*, IDXGIResource},
        },
    },
    core::{Error, Interface},
};

use crate::{Result, gpu::LatestFrame};

/// RGB penuh tanpa konversi warna, sama untuk semua sumber dan kanvas.
const RGB: DXGI_COLOR_SPACE_TYPE = DXGI_COLOR_SPACE_RGB_FULL_G22_NONE_P709;

/// Menggabungkan beberapa frame (dari device D3D11 yang berbeda) jadi satu kanvas BGRA di GPU.
/// Urutan sumber = urutan tumpukan: yang pertama paling bawah dan menentukan ukuran kanvas.
pub struct Scene {
    /// Kanvas hasil gabungan, di device sumber pertama.
    pub frame: LatestFrame,
    context: ID3D11VideoContext1,
    processor: ID3D11VideoProcessor,
    output: ID3D11VideoProcessorOutputView,
    inputs: Vec<ID3D11VideoProcessorInputView>,
}

// Aman: context device sumber pertama memakai multithread protection sebelum Scene dibuat.
unsafe impl Send for Scene {}
unsafe impl Sync for Scene {}

impl Scene {
    /// `frames` dan `places` sama panjang dan sama urutan.
    pub fn new(frames: &[LatestFrame], places: &[Place]) -> Result<Self> {
        let base = frames.first().ok_or("scene has no sources")?;
        if places.len() != frames.len() {
            return Err("scene layout does not match its sources".into());
        }
        let (width, height) = (base.width & !1, base.height & !1);
        let device: ID3D11VideoDevice = base.device.cast()?;
        let context: ID3D11VideoContext1 = base.context.cast()?;
        let rate = DXGI_RATIONAL { Numerator: 60, Denominator: 1 };
        let content = D3D11_VIDEO_PROCESSOR_CONTENT_DESC {
            InputFrameFormat: D3D11_VIDEO_FRAME_FORMAT_PROGRESSIVE,
            InputFrameRate: rate,
            InputWidth: width,
            InputHeight: height,
            OutputFrameRate: rate,
            OutputWidth: width,
            OutputHeight: height,
            Usage: D3D11_VIDEO_USAGE_OPTIMAL_QUALITY,
        };
        let output_desc = D3D11_VIDEO_PROCESSOR_OUTPUT_VIEW_DESC {
            ViewDimension: D3D11_VPOV_DIMENSION_TEXTURE2D,
            ..Default::default()
        };
        let input_desc = D3D11_VIDEO_PROCESSOR_INPUT_VIEW_DESC {
            ViewDimension: D3D11_VPIV_DIMENSION_TEXTURE2D,
            ..Default::default()
        };
        let canvas = create_canvas(base, width, height)?;
        let full = RECT { left: 0, top: 0, right: width as i32, bottom: height as i32 };

        // Aman: semua deskriptor adalah variabel lokal yang valid selama pemanggilan;
        // semua texture berasal dari device kanvas (yang lain dibuka lewat handle bersama).
        unsafe {
            let enumerator = device.CreateVideoProcessorEnumerator(&content)?;
            let mut caps = D3D11_VIDEO_PROCESSOR_CAPS::default();
            enumerator.GetVideoProcessorCaps(&mut caps)?;
            if frames.len() as u32 > caps.MaxInputStreams {
                return Err(format!("This GPU can combine at most {} sources", caps.MaxInputStreams).into());
            }
            let processor = device.CreateVideoProcessor(&enumerator, 0)?;
            context.VideoProcessorSetOutputTargetRect(&processor, true, Some(&full));
            context.VideoProcessorSetOutputColorSpace1(&processor, RGB);

            let mut output = None;
            device.CreateVideoProcessorOutputView(&canvas, &enumerator, &output_desc, Some(&mut output))?;

            let mut inputs = Vec::with_capacity(frames.len());
            for (index, (frame, place)) in frames.iter().zip(places).enumerate() {
                // Sumber pertama sudah di device kanvas; yang lain dibuka lewat handle bersama.
                let texture = if index == 0 { frame.texture.clone() } else { open_shared(base, frame)? };
                let mut view = None;
                device.CreateVideoProcessorInputView(&texture, &enumerator, &input_desc, Some(&mut view))?;
                inputs.push(view.ok_or_else(Error::empty)?);

                let stream = index as u32;
                let source = RECT { left: 0, top: 0, right: frame.width as i32, bottom: frame.height as i32 };
                let dest = dest_rect(*place, (width, height), (frame.width, frame.height));
                context.VideoProcessorSetStreamSourceRect(&processor, stream, true, Some(&source));
                context.VideoProcessorSetStreamDestRect(&processor, stream, true, Some(&dest));
                context.VideoProcessorSetStreamAutoProcessingMode(&processor, stream, false);
                context.VideoProcessorSetStreamColorSpace1(&processor, stream, RGB);
            }
            let output = output.ok_or_else(Error::empty)?;
            let frame = LatestFrame {
                device: base.device.clone(),
                context: base.context.clone(),
                texture: canvas,
                width,
                height,
            };
            Ok(Self { frame, context, processor, output, inputs })
        }
    }

    /// Menggambar semua sumber ke kanvas, yang pertama paling bawah.
    pub fn compose(&self) -> Result<()> {
        let mut streams: Vec<D3D11_VIDEO_PROCESSOR_STREAM> = self
            .inputs
            .iter()
            .map(|input| D3D11_VIDEO_PROCESSOR_STREAM {
                Enable: true.into(),
                pInputSurface: ManuallyDrop::new(Some(input.clone())),
                ..Default::default()
            })
            .collect();
        // Aman: view dan stream hidup selama blit; tiap referensi input dilepas sekali sesudahnya.
        unsafe {
            let result = self.context.VideoProcessorBlt(&self.processor, &self.output, 0, &streams);
            for stream in &mut streams {
                ManuallyDrop::drop(&mut stream.pInputSurface);
            }
            Ok(result?)
        }
    }
}

/// Texture kanvas BGRA di device sumber pertama.
fn create_canvas(base: &LatestFrame, width: u32, height: u32) -> Result<ID3D11Texture2D> {
    let mut desc = D3D11_TEXTURE2D_DESC::default();
    let mut canvas = None;
    // Aman: pointer menunjuk variabel lokal yang valid.
    unsafe {
        base.texture.GetDesc(&mut desc);
        desc.Width = width;
        desc.Height = height;
        desc.MipLevels = 1;
        desc.ArraySize = 1;
        desc.Usage = D3D11_USAGE_DEFAULT;
        desc.BindFlags = (D3D11_BIND_SHADER_RESOURCE.0 | D3D11_BIND_RENDER_TARGET.0) as u32;
        desc.CPUAccessFlags = 0;
        desc.MiscFlags = 0;
        base.device.CreateTexture2D(&desc, None, Some(&mut canvas))?;
    }
    Ok(canvas.ok_or_else(Error::empty)?)
}

/// Membuka texture milik device capture lain di device kanvas.
fn open_shared(base: &LatestFrame, frame: &LatestFrame) -> Result<ID3D11Texture2D> {
    // Aman: texture capture dibuat dengan flag SHARED, jadi handle-nya valid selama texture hidup.
    unsafe {
        let handle = frame.texture.cast::<IDXGIResource>()?.GetSharedHandle()?;
        let mut opened: Option<ID3D11Texture2D> = None;
        base.device.OpenSharedResource(handle, &mut opened)?;
        Ok(opened.ok_or_else(Error::empty)?)
    }
}

/// Letak sumber di kanvas: dimuat utuh (tanpa distorsi) di tengah kotak `place`.
fn dest_rect(place: Place, canvas: (u32, u32), source: (u32, u32)) -> RECT {
    let (canvas_w, canvas_h) = (canvas.0 as f32, canvas.1 as f32);
    let (box_w, box_h) = (place.width.clamp(0.0, 1.0) * canvas_w, place.height.clamp(0.0, 1.0) * canvas_h);
    let scale = (box_w / source.0.max(1) as f32).min(box_h / source.1.max(1) as f32);
    let (w, h) = (source.0 as f32 * scale, source.1 as f32 * scale);
    let x = place.x.clamp(0.0, 1.0) * canvas_w + (box_w - w) / 2.0;
    let y = place.y.clamp(0.0, 1.0) * canvas_h + (box_h - h) / 2.0;
    let (left, top) = (x as i32, y as i32);
    RECT { left, top, right: ((x + w) as i32).max(left + 2), bottom: ((y + h) as i32).max(top + 2) }
}