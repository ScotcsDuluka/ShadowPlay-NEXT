//! Read-only inspection of the explicitly approved, owned loopback test recording.
//! Reports numeric tone evidence only, never plays or emits captured PCM.
use std::{env, os::windows::ffi::OsStrExt, path::PathBuf};
use windows::{
    Win32::{Media::MediaFoundation::*, System::Com::*},
    core::PCWSTR,
};
struct Rt;
impl Drop for Rt {
    fn drop(&mut self) {
        unsafe {
            let _ = MFShutdown();
            CoUninitialize()
        }
    }
}
#[test]
#[ignore = "requires exact previously authorized loopback test file"]
fn actual_loopback_contains_owned_997hz_tone() -> Result<(), Box<dyn std::error::Error>> {
    let path = PathBuf::from(env::var_os("NEXT_P13_TONE_FILE").expect("explicit fixture file"));
    assert!(
        path.is_absolute()
            && matches!(
                path.file_name().and_then(|p| p.to_str()),
                Some("recording.mp4" | "pending.mp4")
            )
    );
    let url: Vec<_> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    unsafe {
        CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
        MFStartup(MF_VERSION, MFSTARTUP_FULL)?;
        let _rt = Rt;
        let reader = MFCreateSourceReaderFromURL(PCWSTR(url.as_ptr()), None)?;
        let audio_id = (0..2)
            .find(|i| {
                reader.GetNativeMediaType(*i, 0).is_ok_and(|t| {
                    t.GetGUID(&MF_MT_MAJOR_TYPE)
                        .is_ok_and(|g| g == MFMediaType_Audio)
                })
            })
            .expect("one audio stream");
        let native = reader.GetNativeMediaType(audio_id, 0)?;
        assert_eq!(native.GetGUID(&MF_MT_MAJOR_TYPE)?, MFMediaType_Audio);
        assert_eq!(native.GetGUID(&MF_MT_SUBTYPE)?, MFAudioFormat_AAC);
        assert_eq!(native.GetUINT32(&MF_MT_AUDIO_NUM_CHANNELS)?, 2);
        reader.SetStreamSelection(MF_SOURCE_READER_ALL_STREAMS.0 as u32, false)?;
        reader.SetStreamSelection(audio_id, true)?;
        let fmt = MFCreateMediaType()?;
        fmt.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio)?;
        fmt.SetGUID(&MF_MT_SUBTYPE, &MFAudioFormat_PCM)?;
        fmt.SetUINT32(&MF_MT_AUDIO_NUM_CHANNELS, 2)?;
        fmt.SetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND, 48000)?;
        fmt.SetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE, 16)?;
        fmt.SetUINT32(&MF_MT_AUDIO_BLOCK_ALIGNMENT, 4)?;
        fmt.SetUINT32(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, 192000)?;
        reader.SetCurrentMediaType(audio_id, None, &fmt)?;
        let mut n = 0usize;
        let mut energy = [0f64; 2];
        let mut re = [0f64; 2];
        let mut im = [0f64; 2];
        let mut blocks = 0usize;
        let mut tone_blocks = 0usize;
        let mut all_energy = 0f64;
        let mut best_ratio = 0f64;
        let mut channel_counts = [0usize; 2];
        let mut all_n = 0usize;
        let step = std::f64::consts::TAU * 997.0 / 48000.0;
        loop {
            let (mut flags, mut sample) = (0, None);
            reader.ReadSample(audio_id, 0, None, Some(&mut flags), None, Some(&mut sample))?;
            if flags & MF_SOURCE_READERF_CURRENTMEDIATYPECHANGED.0 as u32 != 0 {
                let actual = reader.GetCurrentMediaType(audio_id)?;
                assert_eq!(actual.GetGUID(&MF_MT_SUBTYPE)?, MFAudioFormat_PCM);
                assert_eq!(actual.GetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND)?, 48000);
                assert_eq!(actual.GetUINT32(&MF_MT_AUDIO_NUM_CHANNELS)?, 2);
                assert_eq!(actual.GetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE)?, 16);
            }
            if let Some(sample) = sample {
                let buffer = sample.ConvertToContiguousBuffer()?;
                let len = buffer.GetCurrentLength()? as usize;
                let mut ptr = std::ptr::null_mut();
                buffer.Lock(&mut ptr, None, None)?;
                let bytes = std::slice::from_raw_parts(ptr, len);
                assert_eq!(len % 4, 0);
                for frame in bytes.chunks_exact(4) {
                    let phase = step * n as f64;
                    let (sin, cos) = phase.sin_cos();
                    for c in 0..2 {
                        let x =
                            i16::from_le_bytes([frame[2 * c], frame[2 * c + 1]]) as f64 / 32768.0;
                        energy[c] += x * x;
                        re[c] += x * cos;
                        im[c] += x * sin;
                    }
                    n += 1;
                    if n == 4800 {
                        let mut any = false;
                        for c in 0..2 {
                            let ratio = if energy[c] > 0.0 {
                                2.0 * (re[c] * re[c] + im[c] * im[c]) / (n as f64 * energy[c])
                            } else {
                                0.0
                            };
                            best_ratio = best_ratio.max(ratio);
                            if ratio > 0.45 && (energy[c] / n as f64).sqrt() > 0.001 {
                                channel_counts[c] += 1;
                                any = true;
                            }
                        }
                        if any {
                            tone_blocks += 1;
                        }
                        blocks += 1;
                        all_energy += (energy[0] + energy[1]) / 2.0;
                        all_n += n;
                        n = 0;
                        energy = [0.0; 2];
                        re = [0.0; 2];
                        im = [0.0; 2];
                    }
                }
                buffer.Unlock()?;
            }
            if flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 {
                break;
            }
            assert!(all_n <= 48000 * 6, "unexpectedly long fixture");
        }
        let rms = (all_energy / all_n as f64).sqrt();
        println!(
            "decoded PCM windows={blocks}, 997Hz dominant windows={tone_blocks}, RMS={rms:.6}"
        );
        println!(
            "stereo dominant windows={channel_counts:?}, max 997Hz energy ratio={best_ratio:.3}"
        );
        assert!(
            blocks >= 20 && tone_blocks >= blocks / 2 && rms > 0.001,
            "loopback test tone missing"
        );
    }
    Ok(())
}

#[test]
#[ignore = "numeric read-only diagnostic for owned pending test footage"]
fn pending_video_numeric() -> Result<(), Box<dyn std::error::Error>> {
    let path = PathBuf::from(env::var_os("NEXT_P13_TONE_FILE").expect("explicit owned fixture"));
    assert!(
        path.is_absolute()
            && matches!(
                path.file_name().and_then(|p| p.to_str()),
                Some("pending.mp4" | "recording.mp4")
            )
    );
    let url: Vec<_> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    unsafe {
        CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
        MFStartup(MF_VERSION, MFSTARTUP_FULL)?;
        let _rt = Rt;
        let reader = MFCreateSourceReaderFromURL(PCWSTR(url.as_ptr()), None)?;
        let stream = (0..2)
            .find(|i| {
                reader.GetNativeMediaType(*i, 0).is_ok_and(|t| {
                    t.GetGUID(&MF_MT_MAJOR_TYPE)
                        .is_ok_and(|g| g == MFMediaType_Video)
                })
            })
            .expect("video stream");
        reader.SetStreamSelection(MF_SOURCE_READER_ALL_STREAMS.0 as u32, false)?;
        reader.SetStreamSelection(stream, true)?;
        let fmt = MFCreateMediaType()?;
        fmt.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
        fmt.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_NV12)?;
        reader.SetCurrentMediaType(stream, None, &fmt)?;
        let mut first = None;
        let mut last = 0;
        let mut end = 0;
        let mut n = 0;
        let mut changes = 0;
        let mut last_sig = None;
        loop {
            let (mut flags, mut stamp, mut sample) = (0, 0, None);
            reader.ReadSample(
                stream,
                0,
                None,
                Some(&mut flags),
                Some(&mut stamp),
                Some(&mut sample),
            )?;
            if let Some(s) = sample {
                first.get_or_insert(stamp);
                last = stamp;
                end = stamp + s.GetSampleDuration()?;
                n += 1;
                let b = s.ConvertToContiguousBuffer()?;
                let len = b.GetCurrentLength()? as usize;
                let mut ptr = std::ptr::null_mut();
                b.Lock(&mut ptr, None, None)?;
                let bytes = std::slice::from_raw_parts(ptr, len);
                let mut sig = 0u64;
                for i in 0..64 {
                    sig = sig
                        .wrapping_mul(131)
                        .wrapping_add(u64::from(bytes[i * (len / 128)]));
                }
                b.Unlock()?;
                if last_sig.is_some_and(|x| x != sig) {
                    changes += 1;
                }
                last_sig = Some(sig);
            }
            if flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 {
                break;
            }
            assert!(n < 1000, "bounded fixture");
        }
        println!(
            "numeric video: frames={n}, first100ns={first:?}, last100ns={last}, end100ns={end}, sampled changes={changes}"
        );
    }
    Ok(())
}
