use std::collections::VecDeque;

use recorder_core::clock::{CHANNELS, SAMPLE_RATE};
use wasapi::{
    AudioCaptureClient, AudioClient, Direction, Handle, SampleType, StreamMode, WaveFormat,
    initialize_mta,
};
use windows::Win32::System::Performance::{QueryPerformanceCounter, QueryPerformanceFrequency};

use crate::Result;

/// Jam yang sama dengan timestamp WASAPI (QPC dalam satuan 100 ns).
pub fn now_100ns() -> Result<i64> {
    let (mut count, mut frequency) = (0, 0);
    // Aman: pointer menunjuk variabel lokal.
    unsafe {
        QueryPerformanceCounter(&mut count)?;
        QueryPerformanceFrequency(&mut frequency)?;
    }
    Ok((count as i128 * 10_000_000 / frequency as i128) as i64)
}

#[derive(Clone, Copy, Debug)]
pub enum Source {
    Desktop,
    Microphone,
}

/// Perangkat audio default. Harus dibuat dan dipakai di thread yang sama.
pub struct AudioInput {
    client: AudioClient,
    capture: AudioCaptureClient,
    event: Handle,
    bytes: VecDeque<u8>,
}

impl AudioInput {
    pub fn start(source: Source) -> Result<Self> {
        initialize_mta().ok()?;
        // Audio desktop = loopback dari perangkat output.
        let device = match source {
            Source::Desktop => Direction::Render,
            Source::Microphone => Direction::Capture,
        };
        let mut client = AudioClient::new_default_device_client(device)?;
        let rate = SAMPLE_RATE as usize;
        let format = WaveFormat::new(32, 32, SampleType::Float, rate, CHANNELS, None);
        let mode = StreamMode::EventsShared { autoconvert: true, buffer_duration_hns: 200_000 };
        client.initialize_client(&format, Direction::Capture, mode, None)?;
        let event = client.set_get_eventhandle()?;
        let capture = client.get_audiocaptureclient()?;
        client.start_stream()?;
        Ok(Self { client, capture, event, bytes: VecDeque::new() })
    }

    /// Menunggu data lalu mengirim tiap paket beserta waktu rekamnya.
    pub fn read(&mut self, timeout_ms: u32, mut sink: impl FnMut(i64, &[f32])) -> Result<()> {
        // Timeout itu wajar: loopback tidak mengirim apa pun saat sunyi.
        let _ = self.event.wait_for_event(timeout_ms);
        while self.capture.get_next_packet_size()?.unwrap_or(0) > 0 {
            self.bytes.clear();
            let info = self.capture.read_from_device_to_deque(&mut self.bytes)?;
            let mut samples: Vec<f32> = self
                .bytes
                .make_contiguous()
                .chunks_exact(4)
                .map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
                .collect();
            if info.flags.silent {
                samples.fill(0.0);
            }
            sink(info.timestamp as i64, &samples);
        }
        Ok(())
    }
}

impl Drop for AudioInput {
    fn drop(&mut self) {
        let _ = self.client.stop_stream();
    }
}