use std::f32::consts::PI;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

pub const SAMPLE_RATE: u32 = 44_100;
const CHANNELS: u16 = 1;
const BITS_PER_SAMPLE: u16 = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChimeKind {
    FocusComplete,
    BreakComplete,
}

static FOCUS_COMPLETE_WAV: OnceLock<Vec<u8>> = OnceLock::new();
static BREAK_COMPLETE_WAV: OnceLock<Vec<u8>> = OnceLock::new();

/// Returns cached 44.1 kHz 16-bit mono WAV bytes for the requested chime.
/// The returned `'static` slice remains valid for the process lifetime,
/// making it safe for async playback APIs such as Win32 `PlaySoundW(SND_MEMORY | SND_ASYNC)`.
pub fn chime_wav_bytes(kind: ChimeKind) -> &'static [u8] {
    match kind {
        ChimeKind::FocusComplete => {
            FOCUS_COMPLETE_WAV.get_or_init(|| synthesize_focus_complete_wav())
        }
        ChimeKind::BreakComplete => {
            BREAK_COMPLETE_WAV.get_or_init(|| synthesize_break_complete_wav())
        }
    }
}

/// Ensures the WAV file for `kind` exists on disk under the Hyperlock cache directory
/// and returns its path for CLI players on macOS / Linux.
pub fn cached_chime_wav_path(kind: ChimeKind) -> Result<PathBuf, String> {
    let base = dirs::cache_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join("hyperlock")
        .join("chimes");
    fs::create_dir_all(&base).map_err(|e| format!("failed to create chimes cache dir: {e}"))?;
    let filename = match kind {
        ChimeKind::FocusComplete => "focus-complete-v1.wav",
        ChimeKind::BreakComplete => "break-complete-v1.wav",
    };
    let path = base.join(filename);
    let bytes = chime_wav_bytes(kind);
    write_wav_if_needed(&path, bytes)?;
    Ok(path)
}

fn write_wav_if_needed(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let up_to_date = fs::metadata(path)
        .map(|meta| meta.len() == bytes.len() as u64)
        .unwrap_or(false);
    if !up_to_date {
        fs::write(path, bytes).map_err(|e| format!("failed to write chime WAV: {e}"))?;
    }
    Ok(())
}

fn synthesize_focus_complete_wav() -> Vec<u8> {
    // ~650 ms warm ascending two-note interval (C5 -> G5), gentle envelope.
    let total_samples = ((SAMPLE_RATE as f32) * 0.65).round() as usize;
    let mut mix = vec![0.0_f32; total_samples];

    add_warm_tone(&mut mix, 0.00, 0.64, 523.25, 0.22, 0.24, 0.16, 0.04);
    add_warm_tone(&mut mix, 0.14, 0.51, 783.99, 0.22, 0.20, 0.12, 0.03);

    encode_pcm16_mono_wav(&mix)
}

fn synthesize_break_complete_wav() -> Vec<u8> {
    // ~380 ms gentle single higher bell chime (A5) to distinguish break end cleanly.
    let total_samples = ((SAMPLE_RATE as f32) * 0.38).round() as usize;
    let mut mix = vec![0.0_f32; total_samples];

    add_warm_tone(&mut mix, 0.00, 0.38, 880.00, 0.22, 0.11, 0.14, 0.05);

    encode_pcm16_mono_wav(&mix)
}

#[allow(clippy::too_many_arguments)]
fn add_warm_tone(
    mix: &mut [f32],
    start_secs: f32,
    duration_secs: f32,
    freq_hz: f32,
    amplitude: f32,
    decay_tau_secs: f32,
    h2_ratio: f32,
    h3_ratio: f32,
) {
    let sr = SAMPLE_RATE as f32;
    let start_idx = (start_secs * sr).round() as usize;
    let len = (duration_secs * sr).round() as usize;
    let end_idx = start_idx.saturating_add(len).min(mix.len());
    let attack_secs = 0.012_f32;
    let release_secs = 0.018_f32;

    for (offset, sample_out) in mix[start_idx..end_idx].iter_mut().enumerate() {
        let t = (offset as f32) / sr;
        let attack = if t < attack_secs {
            0.5 * (1.0 - (PI * t / attack_secs).cos())
        } else {
            1.0
        };
        let time_left = (duration_secs - t).max(0.0);
        let release = if time_left < release_secs {
            0.5 * (1.0 - (PI * time_left / release_secs).cos())
        } else {
            1.0
        };
        let env = attack * release * (-t / decay_tau_secs).exp();

        let phase = 2.0 * PI * freq_hz * t;
        let harmonic_sum =
            phase.sin() + h2_ratio * (2.0 * phase).sin() + h3_ratio * (3.0 * phase).sin();
        let norm = 1.0 + h2_ratio + h3_ratio;
        *sample_out += amplitude * env * (harmonic_sum / norm);
    }
}

fn encode_pcm16_mono_wav(samples: &[f32]) -> Vec<u8> {
    let data_bytes = (samples.len() * 2) as u32;
    let riff_size = 36_u32.saturating_add(data_bytes);
    let byte_rate = SAMPLE_RATE * u32::from(CHANNELS) * u32::from(BITS_PER_SAMPLE / 8);
    let block_align = CHANNELS * (BITS_PER_SAMPLE / 8);

    let mut out = Vec::with_capacity(44 + data_bytes as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&riff_size.to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16_u32.to_le_bytes()); // PCM fmt chunk size
    out.extend_from_slice(&1_u16.to_le_bytes()); // PCM format = 1
    out.extend_from_slice(&CHANNELS.to_le_bytes());
    out.extend_from_slice(&SAMPLE_RATE.to_le_bytes());
    out.extend_from_slice(&byte_rate.to_le_bytes());
    out.extend_from_slice(&block_align.to_le_bytes());
    out.extend_from_slice(&BITS_PER_SAMPLE.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_bytes.to_le_bytes());

    for &s in samples {
        let clamped = s.clamp(-0.98, 0.98);
        let pcm = (clamped * i16::MAX as f32).round() as i16;
        out.extend_from_slice(&pcm.to_le_bytes());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read_u16_le(bytes: &[u8], offset: usize) -> u16 {
        u16::from_le_bytes([bytes[offset], bytes[offset + 1]])
    }

    fn read_u32_le(bytes: &[u8], offset: usize) -> u32 {
        u32::from_le_bytes([
            bytes[offset],
            bytes[offset + 1],
            bytes[offset + 2],
            bytes[offset + 3],
        ])
    }

    #[test]
    fn synthesized_wavs_have_valid_riff_wave_headers_and_audio_payload() {
        let focus = chime_wav_bytes(ChimeKind::FocusComplete);
        let brk = chime_wav_bytes(ChimeKind::BreakComplete);

        for (wav, min_bytes) in [(focus, 40_000usize), (brk, 25_000usize)] {
            assert!(wav.len() > min_bytes);
            assert_eq!(&wav[0..4], b"RIFF");
            assert_eq!(read_u32_le(wav, 4) as usize, wav.len() - 8);
            assert_eq!(&wav[8..12], b"WAVE");
            assert_eq!(&wav[12..16], b"fmt ");
            assert_eq!(read_u32_le(wav, 16), 16);
            assert_eq!(read_u16_le(wav, 20), 1); // PCM
            assert_eq!(read_u16_le(wav, 22), 1); // Mono
            assert_eq!(read_u32_le(wav, 24), SAMPLE_RATE);
            assert_eq!(read_u16_le(wav, 34), 16); // 16-bit
            assert_eq!(&wav[36..40], b"data");
            let data_len = read_u32_le(wav, 40) as usize;
            assert_eq!(data_len, wav.len() - 44);
            assert!(data_len > 0);

            // Verify moderate non-zero non-clipping PCM energy
            let max_abs = wav[44..]
                .chunks_exact(2)
                .map(|c| i16::from_le_bytes([c[0], c[1]]).unsigned_abs())
                .max()
                .unwrap_or(0);
            assert!(max_abs > 1000 && max_abs < 20_000);
        }

        // Focus chime (~650 ms) is longer than break chime (~380 ms)
        assert!(focus.len() > brk.len());

        // Cached static slice returns same pointer
        assert_eq!(
            chime_wav_bytes(ChimeKind::FocusComplete).as_ptr(),
            focus.as_ptr()
        );
    }
}
