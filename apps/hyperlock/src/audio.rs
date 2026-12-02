use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Arc;
use std::time::Duration;

use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};
use rodio::{OutputStream, Sink, Source};

const SAMPLE_RATE: u32 = 44_100;
const CHANNELS: u16 = 1;
const RAMP_DURATION_MS: u32 = 150;
const RAMP_SAMPLES: f32 = (SAMPLE_RATE as f32) * (RAMP_DURATION_MS as f32) / 1000.0;

#[derive(Debug, Clone)]
struct NoiseControls {
    active: Arc<AtomicBool>,
    target_volume_bits: Arc<AtomicU32>,
}

impl NoiseControls {
    fn new(volume: f32) -> Self {
        Self {
            active: Arc::new(AtomicBool::new(false)),
            target_volume_bits: Arc::new(AtomicU32::new(volume.clamp(0.0, 1.0).to_bits())),
        }
    }

    fn set_active(&self, enabled: bool) {
        self.active.store(enabled, Ordering::Relaxed);
    }

    fn set_volume(&self, volume: f32) {
        let clamped = if volume.is_nan() {
            0.25
        } else {
            volume.clamp(0.0, 1.0)
        };
        self.target_volume_bits
            .store(clamped.to_bits(), Ordering::Relaxed);
    }

    fn target_gain(&self) -> f32 {
        if !self.active.load(Ordering::Relaxed) {
            return 0.0;
        }
        f32::from_bits(self.target_volume_bits.load(Ordering::Relaxed)).clamp(0.0, 1.0)
    }
}

/// Procedural brown noise source implementing `rodio::Source` with a 150ms fade ramp.
pub struct BrownNoiseSource {
    state: f32,
    current_gain: f32,
    rng: StdRng,
    controls: NoiseControls,
}

impl BrownNoiseSource {
    #[cfg(test)]
    pub fn new(volume: f32) -> Self {
        Self::with_controls(NoiseControls::new(volume))
    }

    fn with_controls(controls: NoiseControls) -> Self {
        Self {
            state: 0.0,
            current_gain: 0.0,
            rng: StdRng::from_entropy(),
            controls,
        }
    }

    #[cfg(test)]
    pub fn set_enabled(&self, enabled: bool) {
        self.controls.set_active(enabled);
    }
}

impl Iterator for BrownNoiseSource {
    type Item = f32;

    fn next(&mut self) -> Option<Self::Item> {
        let target = self.controls.target_gain();
        let step = 1.0 / RAMP_SAMPLES;
        if self.current_gain < target {
            self.current_gain = (self.current_gain + step).min(target);
        } else if self.current_gain > target {
            self.current_gain = (self.current_gain - step).max(target);
        }

        if self.current_gain <= f32::EPSILON && target <= 0.0 {
            self.state *= 0.99;
            return Some(0.0);
        }

        let white: f32 = self.rng.gen_range(-1.0_f32..=1.0_f32);
        self.state = (self.state + 0.02 * white) / 1.02;
        let brown = (self.state * 3.5).clamp(-1.0, 1.0);
        Some((brown * self.current_gain).clamp(-1.0, 1.0))
    }
}

impl Source for BrownNoiseSource {
    fn current_frame_len(&self) -> Option<usize> {
        None
    }

    fn channels(&self) -> u16 {
        CHANNELS
    }

    fn sample_rate(&self) -> u32 {
        SAMPLE_RATE
    }

    fn total_duration(&self) -> Option<Duration> {
        None
    }
}

/// Non-blocking audio controller owning the `rodio` stream on a dedicated thread.
pub struct AudioController {
    controls: NoiseControls,
    playing: bool,
    available: bool,
}

impl AudioController {
    pub fn new(initial_volume: f32) -> Self {
        let controls = NoiseControls::new(initial_volume);
        let thread_controls = controls.clone();
        let (ready_tx, ready_rx) = std::sync::mpsc::channel::<bool>();

        let spawn_res = std::thread::Builder::new()
            .name("hyperlock-audio".to_string())
            .spawn(move || {
                let Ok((_stream, stream_handle)) = OutputStream::try_default() else {
                    let _ = ready_tx.send(false);
                    return;
                };
                let Ok(sink) = Sink::try_new(&stream_handle) else {
                    let _ = ready_tx.send(false);
                    return;
                };
                sink.append(BrownNoiseSource::with_controls(thread_controls));
                sink.play();
                let _ = ready_tx.send(true);
                // Keep OutputStream and Sink alive for the lifetime of the daemon.
                loop {
                    std::thread::sleep(Duration::from_secs(60));
                }
            });

        let available = match spawn_res {
            Ok(_) => ready_rx
                .recv_timeout(Duration::from_millis(500))
                .unwrap_or(false),
            Err(_) => false,
        };

        Self {
            controls,
            playing: false,
            available,
        }
    }

    pub fn is_playing(&self) -> bool {
        self.playing
    }

    pub fn is_audio_available(&self) -> bool {
        self.available
    }

    pub fn toggle(&mut self) -> bool {
        self.set_playing(!self.playing);
        self.playing
    }

    pub fn set_playing(&mut self, enabled: bool) {
        self.playing = enabled;
        self.controls.set_active(enabled);
    }

    pub fn set_volume(&mut self, volume: f32) {
        self.controls.set_volume(volume);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn brown_noise_source_spec_and_smooth_150ms_ramp() {
        let mut source = BrownNoiseSource::new(0.5);
        assert_eq!(source.channels(), 1);
        assert_eq!(source.sample_rate(), 44_100);
        assert_eq!(source.total_duration(), None);

        // When disabled, samples remain silent.
        for _ in 0..100 {
            assert_eq!(source.next(), Some(0.0));
        }

        // When enabled, gain ramps gradually over 150ms (6615 samples) and stays bounded.
        source.set_enabled(true);
        let first_sample = source.next().expect("sample").abs();
        assert!(first_sample < 0.01);

        let mut max_abs = 0.0_f32;
        for _ in 0..7_000 {
            let s = source.next().expect("sample");
            assert!((-1.0..=1.0).contains(&s));
            max_abs = max_abs.max(s.abs());
        }
        assert!(max_abs > 0.0);

        // When disabled again, it ramps smoothly back to zero.
        source.set_enabled(false);
        for _ in 0..7_000 {
            let s = source.next().expect("sample");
            assert!((-1.0..=1.0).contains(&s));
        }
        assert_eq!(source.next(), Some(0.0));
    }
}
