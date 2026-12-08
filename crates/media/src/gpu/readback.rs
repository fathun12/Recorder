use std::slice;

use recorder_core::command::Image;
use windows::{Win32::Graphics::Direct3D11::*, core::Error};

use crate::{Result, gpu::LatestFrame};

/// Mengecilkan frame di GPU lalu menyalin hasil kecilnya ke CPU, hanya untuk preview.
/// Pengecilan memakai mipmap (rata-rata 2x2 per tingkat); CPU hanya menukar urutan warna.
pub struct Readback {
    frame: LatestFrame,
    mips: ID3D11Texture2D,
    view: ID3D11ShaderResourceView,
    staging: ID3D11Texture2D,
    /// Tingkat mipmap yang dibaca (0 = ukuran asli).
    level: u32,
    width: u32,
    height: u32,
}

impl Readback {
    /// Memilih tingkat mipmap pertama yang lebarnya tidak melebihi `max_width`.
    pub fn new(frame: &LatestFrame, max_width: u32) -> Result<Self> {
        let mut level = 0;
        while (frame.width >> level) > max_width {
            level += 1;
        }
        let (width, height) = ((frame.width >> level).max(1), (frame.height >> level).max(1));
        let mut desc = D3D11_TEXTURE2D_DESC::default();
        let (mut mips, mut view, mut staging) = (None, None, None);
        // Aman: pointer menunjuk variabel lokal yang valid; semua texture dibuat dari device frame.
        unsafe {
            frame.texture.GetDesc(&mut desc);
            desc.MipLevels = level + 1;
            desc.ArraySize = 1;
            desc.Usage = D3D11_USAGE_DEFAULT;
            desc.BindFlags = (D3D11_BIND_SHADER_RESOURCE.0 | D3D11_BIND_RENDER_TARGET.0) as u32;
            desc.CPUAccessFlags = 0;
            desc.MiscFlags = D3D11_RESOURCE_MISC_GENERATE_MIPS.0 as u32;
            frame.device.CreateTexture2D(&desc, None, Some(&mut mips))?;
            let created = mips.as_ref().ok_or_else(Error::empty)?;
            frame.device.CreateShaderResourceView(created, None, Some(&mut view))?;

            desc.Width = width;
            desc.Height = height;
            desc.MipLevels = 1;
            desc.Usage = D3D11_USAGE_STAGING;
            desc.BindFlags = 0;
            desc.CPUAccessFlags = D3D11_CPU_ACCESS_READ.0 as u32;
            desc.MiscFlags = 0;
            frame.device.CreateTexture2D(&desc, None, Some(&mut staging))?;
        }
        Ok(Self {
            frame: frame.clone(),
            mips: mips.ok_or_else(Error::empty)?,
            view: view.ok_or_else(Error::empty)?,
            staging: staging.ok_or_else(Error::empty)?,
            level,
            width,
            height,
        })
    }

    pub fn read(&self) -> Result<Image> {
        let context = &self.frame.context;
        let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
        // Aman: semua resource berasal dari device yang sama; Map memberi alamat valid sampai Unmap.
        unsafe {
            context.CopySubresourceRegion(&self.mips, 0, 0, 0, 0, &self.frame.texture, 0, None);
            context.GenerateMips(&self.view);
            context.CopySubresourceRegion(&self.staging, 0, 0, 0, 0, &self.mips, self.level, None);
            context.Map(&self.staging, 0, D3D11_MAP_READ, 0, Some(&mut mapped))?;
        }
        let pitch = mapped.RowPitch as usize;
        let len = pitch * (self.height as usize - 1) + self.width as usize * 4;
        // Aman: lihat di atas; slice tidak dipakai setelah Unmap.
        let data = unsafe { slice::from_raw_parts(mapped.pData.cast::<u8>(), len) };
        let rgba = to_rgba(data, pitch, self.width, self.height);
        // Aman: texture yang sama yang tadi di-Map.
        unsafe { context.Unmap(&self.staging, 0) };
        Ok(Image { width: self.width, height: self.height, rgba })
    }
}

/// BGRA ke RGBA.
fn to_rgba(data: &[u8], pitch: usize, width: u32, height: u32) -> Vec<u8> {
    let row = width as usize * 4;
    let mut rgba = Vec::with_capacity(row * height as usize);
    for y in 0..height as usize {
        for pixel in data[y * pitch..y * pitch + row].chunks_exact(4) {
            rgba.extend_from_slice(&[pixel[2], pixel[1], pixel[0], 255]);
        }
    }
    rgba
}