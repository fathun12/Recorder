use std::{mem::ManuallyDrop, slice};

use windows::{
    Win32::{
        Foundation::RECT,
        Graphics::{Direct3D11::*, Dxgi::Common::*},
    },
    core::{Error, Interface},
};

use crate::{Result, gpu::LatestFrame};

/// BGRA ke NV12 BT.709 limited di GPU.
pub(crate) struct Nv12Converter {
    device: ID3D11VideoDevice,
    context: ID3D11VideoContext1,
    enumerator: ID3D11VideoProcessorEnumerator,
    processor: ID3D11VideoProcessor,
    input: ID3D11VideoProcessorInputView,
}

impl Nv12Converter {
    pub(crate) fn new(source: &LatestFrame, width: u32, height: u32) -> Result<Self> {
        let device: ID3D11VideoDevice = source.device.cast()?;
        let context: ID3D11VideoContext1 = source.context.cast()?;
        let rate = DXGI_RATIONAL { Numerator: 60, Denominator: 1 };
        let content = D3D11_VIDEO_PROCESSOR_CONTENT_DESC {
            InputFrameFormat: D3D11_VIDEO_FRAME_FORMAT_PROGRESSIVE,
            InputFrameRate: rate,
            InputWidth: source.width,
            InputHeight: source.height,
            OutputFrameRate: rate,
            OutputWidth: width,
            OutputHeight: height,
            Usage: D3D11_VIDEO_USAGE_OPTIMAL_QUALITY,
        };
        let view_desc = D3D11_VIDEO_PROCESSOR_INPUT_VIEW_DESC {
            ViewDimension: D3D11_VPIV_DIMENSION_TEXTURE2D,
            ..Default::default()
        };
        let rect = |width: u32, height: u32| RECT {
            left: 0,
            top: 0,
            right: width as i32,
            bottom: height as i32,
        };
        // Input hanya dipotong ke ukuran genap; scaling terjadi kalau output lebih kecil.
        let crop = rect(source.width & !1, source.height & !1);
        let rect = rect(width, height);

        // Aman: semua deskriptor adalah variabel lokal yang valid selama pemanggilan.
        unsafe {
            let enumerator = device.CreateVideoProcessorEnumerator(&content)?;
            let processor = device.CreateVideoProcessor(&enumerator, 0)?;
            let mut input = None;
            device.CreateVideoProcessorInputView(&source.texture, &enumerator, &view_desc, Some(&mut input))?;

            context.VideoProcessorSetStreamSourceRect(&processor, 0, true, Some(&crop));
            context.VideoProcessorSetStreamDestRect(&processor, 0, true, Some(&rect));
            context.VideoProcessorSetOutputTargetRect(&processor, true, Some(&rect));
            // Filter otomatis driver dimatikan agar gambar tidak diubah.
            context.VideoProcessorSetStreamAutoProcessingMode(&processor, 0, false);
            context.VideoProcessorSetStreamColorSpace1(&processor, 0, DXGI_COLOR_SPACE_RGB_FULL_G22_NONE_P709);
            context.VideoProcessorSetOutputColorSpace1(&processor, DXGI_COLOR_SPACE_YCBCR_STUDIO_G22_LEFT_P709);

            let input = input.ok_or_else(Error::empty)?;
            Ok(Self { device, context, enumerator, processor, input })
        }
    }

    /// `target` harus texture NV12 tunggal (bukan array) dengan bind render target.
    pub(crate) fn convert(&self, target: &ID3D11Texture2D) -> Result<()> {
        let desc = D3D11_VIDEO_PROCESSOR_OUTPUT_VIEW_DESC {
            ViewDimension: D3D11_VPOV_DIMENSION_TEXTURE2D,
            ..Default::default()
        };
        let mut view = None;
        // Aman: target dan enumerator berasal dari device yang sama.
        unsafe {
            self.device.CreateVideoProcessorOutputView(target, &self.enumerator, &desc, Some(&mut view))?;
        }
        let view = view.ok_or_else(Error::empty)?;
        let mut stream = D3D11_VIDEO_PROCESSOR_STREAM {
            Enable: true.into(),
            pInputSurface: ManuallyDrop::new(Some(self.input.clone())),
            ..Default::default()
        };
        // Aman: view dan stream hidup selama blit; referensi input dilepas sekali sesudahnya.
        unsafe {
            let result = self.context.VideoProcessorBlt(&self.processor, &view, 0, slice::from_ref(&stream));
            ManuallyDrop::drop(&mut stream.pInputSurface);
            Ok(result?)
        }
    }
}