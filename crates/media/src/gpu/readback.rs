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

    /// Mengambil tiap piksel ke-n agar lebar tidak melebihi `max_width`.
    pub fn read(&self, frame: &LatestFrame, max_width: u32) -> Result<Image> {
        let step = frame.width.div_ceil(max_width).max(1);
        let (width, height) = (frame.width / step, frame.height / step);
        let mut rgba = Vec::with_capacity((width * height * 4) as usize);
        let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
        // Aman: indeks baris dan kolom selalu di dalam ukuran texture yang dipetakan.
        unsafe {
            frame.context.CopyResource(&self.staging, &frame.texture);
            frame.context.Map(&self.staging, 0, D3D11_MAP_READ, 0, Some(&mut mapped))?;
            for y in 0..height {
                let offset = (y * step) as usize * mapped.RowPitch as usize;
                let row = mapped.pData.cast::<u8>().add(offset);
                for x in 0..width {
                    let pixel = row.add((x * step * 4) as usize).cast::<[u8; 4]>().read();
                    rgba.extend_from_slice(&[pixel[2], pixel[1], pixel[0], 255]);
                }
            }
            frame.context.Unmap(&self.staging, 0);
        }
        Ok(Image { width, height, rgba })
    }
}