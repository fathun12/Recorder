use windows::Win32::Graphics::Direct3D11::{ID3D11Device, ID3D11DeviceContext, ID3D11Texture2D};

/// Texture berisi frame layar terbaru, terus diperbarui oleh capture.
#[derive(Clone)]
pub struct LatestFrame {
    pub(crate) device: ID3D11Device,
    pub(crate) context: ID3D11DeviceContext,
    pub(crate) texture: ID3D11Texture2D,
    pub(crate) width: u32,
    pub(crate) height: u32,
}

// Aman: multithread protection D3D11 diaktifkan sebelum nilai ini dibagikan.
unsafe impl Send for LatestFrame {}