use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::mixer::Volume;

/// Jenis sumber audio (urutan sama dengan nomor `kind` di main.slint).
#[derive(Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub enum AudioKind {
    /// Semua suara sistem.
    #[default]
    Desktop,
    Mic,
    /// Suara satu aplikasi, dipilih lewat nama proses.
    App,
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct AudioSourceConfig {
    pub kind: AudioKind,
    /// Nama proses (misalnya discord.exe); hanya untuk jenis App.
    pub app: String,
    pub volume: Volume,
    /// Peredam noise (RNNoise); berlaku mulai sesi rekam berikutnya.
    pub denoise: bool,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub folder: PathBuf,
    pub fps: u32,
    pub hevc: bool,
    /// CQ NVENC: makin kecil makin tajam.
    pub quality: u32,
    /// Tinggi output; 0 berarti resolusi asli.
    pub height: u32,
    pub cursor: bool,
    /// Lama replay buffer dalam detik; 0 berarti mati.
    pub replay: u32,
    pub preview: bool,
    /// Sumber audio; urutan = baris di mixer.
    pub audio: Vec<AudioSourceConfig>,
    /// Siaran langsung ikut sesi rekam kalau true.
    pub stream: bool,
    /// Alamat server tanpa kunci, misalnya rtmp://host/app.
    pub stream_url: String,
    pub stream_key: String,
    /// Bitrate siaran dalam kbps.
    pub stream_kbps: u32,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            folder: PathBuf::new(),
            fps: 60,
            hevc: false,
            quality: 19,
            height: 0,
            cursor: true,
            replay: 0,
            preview: true,
            audio: vec![
                AudioSourceConfig { kind: AudioKind::Desktop, ..Default::default() },
                AudioSourceConfig { kind: AudioKind::Mic, ..Default::default() },
            ],
            stream: false,
            stream_url: String::new(),
            stream_key: String::new(),
            stream_kbps: 6000,
        }
    }
}

impl Settings {
    /// Ukuran video: hanya mengecilkan, dan selalu genap (syarat NV12).
    pub fn output_size(&self, width: u32, height: u32) -> (u32, u32) {
        if self.height == 0 || self.height >= height {
            return (width & !1, height & !1);
        }
        ((width * self.height / height) & !1, self.height & !1)
    }

    /// Alamat lengkap siaran (server + kunci). None kalau siaran mati.
    pub fn stream_address(&self) -> Result<Option<String>, String> {
        if !self.stream {
            return Ok(None);
        }
        let url = self.stream_url.trim().trim_end_matches('/');
        if !(url.starts_with("rtmp://") || url.starts_with("rtmps://")) {
            return Err("Stream URL must start with rtmp:// or rtmps://".into());
        }
        let key = self.stream_key.trim();
        Ok(Some(if key.is_empty() { url.to_string() } else { format!("{url}/{key}") }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scales_down_only() {
        let settings = Settings { height: 720, ..Default::default() };
        assert_eq!(settings.output_size(1920, 1080), (1280, 720));
        assert_eq!(settings.output_size(800, 601), (800, 600));
    }

    #[test]
    fn builds_stream_address() {
        let mut settings = Settings {
            stream: true,
            stream_url: "rtmp://host/app/".into(),
            stream_key: " key ".into(),
            ..Default::default()
        };
        assert_eq!(settings.stream_address(), Ok(Some("rtmp://host/app/key".to_string())));
        settings.stream_url = "host".into();
        assert!(settings.stream_address().is_err());
        settings.stream = false;
        assert_eq!(settings.stream_address(), Ok(None));
    }
}