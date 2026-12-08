use std::slice;

use recorder_core::command::Image;
use windows::{Win32::Graphics::Direct3D11::*, core::Error};

use crate::{Result, gpu::LatestFrame};

/// Menyalin frame ke CPU dalam ukuran kecil, hanya untuk preview.
pub struct Readback {
    staging: ID3D11Texture2D,
}

impl Readback {
    pub fn new(frame: &LatestFrame) -> Result<Self> {
        let mut desc = D3D11_TEXTURE2D_DESC::default();
        let mut staging = None;
        // Aman: pointer menunjuk variabel lokal yang valid.
        unsafe {
            frame.texture.GetDesc(&mut desc);
            desc.Usage = D3D11_USAGE_STAGING;
            desc.BindFlags = 0;
            desc.CPUAccessFlags = D3D11_CPU_ACCESS_READ.0 as u32;
            desc.MiscFlags = 0;
            frame.device.CreateTexture2D(&desc, None, Some(&mut staging))?;
        }
        Ok(Self { staging: staging.ok_or_else(Error::empty)? })
    }

    /// Mengecilkan dengan merata-ratakan blok piksel agar lebar tidak melebihi `max_width`.
    pub fn read(&self, frame: &LatestFrame, max_width: u32) -> Result<Image> {
        let step = frame.width.div_ceil(max_width).max(1);
        let (width, height) = (frame.width / step, frame.height / step);
        let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
        let pitch = {
            // Aman: Map memberi alamat valid sampai Unmap; panjang slice dibatasi
            // ke baris terakhir yang benar-benar terpakai.
            unsafe {
                frame.context.CopyResource(&self.staging, &frame.texture);
                frame.context.Map(&self.staging, 0, D3D11_MAP_READ, 0, Some(&mut mapped))?;
            }
            mapped.RowPitch as usize
        };
        let len = pitch * (frame.height as usize - 1) + frame.width as usize * 4;
        // Aman: lihat di atas; slice tidak dipakai setelah Unmap.
        let data = unsafe { slice::from_raw_parts(mapped.pData.cast::<u8>(), len) };
        let rgba = average(data, pitch, width, height, step);
        // Aman: texture yang sama yang tadi di-Map.
        unsafe { frame.context.Unmap(&self.staging, 0) };
        Ok(Image { width, height, rgba })
    }
}

/// BGRA ke RGBA; tiap piksel hasil = rata-rata blok `step` x `step`.
fn average(data: &[u8], pitch: usize, width: u32, height: u32, step: u32) -> Vec<u8> {
    let (step, area) = (step as usize, (step * step) as u32);
    let mut rgba = Vec::with_capacity((width * height * 4) as usize);
    for y in 0..height as usize {
        for x in 0..width as usize {
            let mut sum = [0u32; 3];
            for dy in 0..step {
                let start = (y * step + dy) * pitch + x * step * 4;
                for pixel in data[start..start + step * 4].chunks_exact(4) {
                    sum[0] += pixel[2] as u32;
                    sum[1] += pixel[1] as u32;
                    sum[2] += pixel[0] as u32;
                }
            }
            rgba.extend_from_slice(&[(sum[0] / area) as u8, (sum[1] / area) as u8, (sum[2] / area) as u8, 255]);
        }
    }
    rgba
}