//! Explicitly selected WASAPI endpoints and session-aligned PCM tracks.
mod manager;
mod mix;
pub use mix::{MixSettings, StereoMixer, apply_gain};
mod sync;
#[cfg(feature = "tone-fixture")]
pub mod tone_fixture;
mod wasapi;
pub use duluka_session::Track;
pub use manager::*;
pub use sync::{Quality, Report};
pub use wasapi::{CaptureEndpoint, Wasapi};
#[derive(Debug, PartialEq, Eq)]
pub enum FormatError {
    ZeroChannels,
    IncompleteFrame,
}

/// Port of AudioPcm16.Convert for interleaved float samples.
/// Preserve the symmetric 32767 scale and midpoint rounding of the original.
/// Leave incomplete frames to the caller instead of silently losing samples.
pub fn pcm16(samples: &[f32], channels: u16) -> Result<Vec<i16>, FormatError> {
    if channels == 0 {
        return Err(FormatError::ZeroChannels);
    }
    if !samples.len().is_multiple_of(channels as usize) {
        return Err(FormatError::IncompleteFrame);
    }
    Ok(samples
        .iter()
        .map(|v| (v.clamp(-1., 1.) * 32767.).round_ties_even() as i16)
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stereo_preserves_order_and_clips() {
        assert_eq!(
            pcm16(&[-2., 2., -0.5, 0.5, 0., 1.], 2).unwrap(),
            [-32767, 32767, -16384, 16384, 0, 32767]
        );
    }
    #[test]
    fn mono_rounding_and_silence() {
        assert_eq!(
            pcm16(&[0.5 / 32767., 1.5 / 32767., f32::NAN, 0.], 1).unwrap(),
            [0, 2, 0, 0]
        );
    }
    #[test]
    fn reject_invalid_frames() {
        assert_eq!(pcm16(&[], 0), Err(FormatError::ZeroChannels));
        assert_eq!(pcm16(&[1.], 2), Err(FormatError::IncompleteFrame));
    }
}
#[cfg(test)]
#[path = "integration.rs"]
mod integration;
