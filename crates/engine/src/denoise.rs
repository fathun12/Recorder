use nnnoiseless::DenoiseState;
use recorder_core::clock::CHANNELS;

/// RNNoise bekerja dalam frame 480 sampel (10 ms pada 48 kHz) per channel.
const FRAME: usize = DenoiseState::FRAME_SIZE;
/// RNNoise memakai skala 16-bit, sedangkan audio kita -1.0 sampai 1.0.
const SCALE: f32 = 32768.0;

/// Peredam noise untuk audio 48 kHz interleaved. Tiap channel diproses sendiri.
/// Keluaran tertinggal sampai sekitar 20 ms dari masukan (sisa frame dan latensi RNNoise).
pub struct Denoiser {
    states: Vec<Box<DenoiseState<'static>>>,
    /// Sampel yang belum membentuk satu frame penuh, per channel.
    pending: Vec<Vec<f32>>,
}

impl Denoiser {
    pub fn new() -> Self {
        let channels = CHANNELS as usize;
        Self {
            states: (0..channels).map(|_| DenoiseState::new()).collect(),
            pending: vec![Vec::new(); channels],
        }
    }

    /// Memproses sampel interleaved. Hasilnya kelipatan satu frame per channel, bisa kosong.
    pub fn process(&mut self, samples: &[f32]) -> Vec<f32> {
        let channels = self.states.len();
        for frame in samples.chunks_exact(channels) {
            for (pending, sample) in self.pending.iter_mut().zip(frame) {
                pending.push(sample * SCALE);
            }
        }
        let frames = self.pending[0].len() / FRAME;
        let mut out = vec![0.0f32; frames * FRAME * channels];
        let mut buffer = [0.0f32; FRAME];
        for channel in 0..channels {
            for index in 0..frames {
                let input = &self.pending[channel][index * FRAME..(index + 1) * FRAME];
                self.states[channel].process_frame(&mut buffer, input);
                for (n, value) in buffer.iter().enumerate() {
                    out[(index * FRAME + n) * channels + channel] = (value / SCALE).clamp(-1.0, 1.0);
                }
            }
            self.pending[channel].drain(..frames * FRAME);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn outputs_whole_frames_and_keeps_the_rest() {
        let channels = CHANNELS as usize;
        let mut denoiser = Denoiser::new();
        assert!(denoiser.process(&vec![0.0; 100 * channels]).is_empty());
        // 100 + 900 = 1000 frame audio: dua frame RNNoise penuh keluar, 40 sisanya menunggu.
        assert_eq!(denoiser.process(&vec![0.0; 900 * channels]).len(), 2 * FRAME * channels);
    }
}