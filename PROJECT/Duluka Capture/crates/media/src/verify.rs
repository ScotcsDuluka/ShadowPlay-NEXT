use super::*;
#[derive(Debug)]
pub struct Evidence {
    pub video_frames: u64,
    pub video_end: u64,
    pub audio_frames: Vec<u64>,
    pub audio_end: Vec<u64>,
    /// Owned-scene barcode counts; both variants must be present in a scene test.
    pub scene_hits: [u64;2],
}

pub fn verify(path: &Path, expected: Expected) -> Result<Evidence> {
    verify_inner(path,expected,false)
}
pub fn verify_owned_scene(path:&Path,expected:Expected)->Result<Evidence>{
    require(!expected.markers&&!expected.plan.system,"owned scene video with optional explicit mic")?;
    verify_inner(path,expected,true)
}
fn verify_inner(path: &Path, expected: Expected, owned_scene:bool) -> Result<Evidence> {
    expected.plan.validate()?;
    require(expected.frames > 0 && expected.end_100ns > 0, "empty plan")?;
    let meta = fs::symlink_metadata(path)?;
    require(meta.is_file() && meta.len() > 0, "not a regular file")?;
    let _rt = Runtime::start()?;
    let url = media_path(path)?;
    let mut proof = Evidence {
        video_frames: 0,
        video_end: 0,
        audio_frames: vec![],
        audio_end: vec![],
        scene_hits:[0,0],
    };
    let mut seen = [false; 3];
    let count = 1 + expected.plan.tracks().count() as u32;
    for i in 0..count {
        unsafe {
            let r = MFCreateSourceReaderFromURL(PCWSTR(url.as_ptr()), None)?;
            if i == 0 {
                match r.GetNativeMediaType(count, 0) {
                    Err(e) if e.code() == MF_E_INVALIDSTREAMNUMBER => {}
                    _ => return Err(Error::Invalid("unexpected stream")),
                }
            }
            r.SetStreamSelection(MF_SOURCE_READER_ALL_STREAMS.0 as u32, false)?;
            r.SetStreamSelection(i, true)?;
            let native = r.GetNativeMediaType(i, 0)?;
            let major = native.GetGUID(&MF_MT_MAJOR_TYPE)?;
            let subtype = native.GetGUID(&MF_MT_SUBTYPE)?;
            let channels = if major == MFMediaType_Video {
                require(
                    proof.video_frames == 0
                        && subtype == MFVideoFormat_H264
                        && native.GetUINT64(&MF_MT_FRAME_SIZE)? == expected.plan.size(),
                    "video type",
                )?;
                r.SetCurrentMediaType(i, None, &media(MFMediaType_Video, MFVideoFormat_NV12)?)?;
                0
            } else {
                let ch = native.GetUINT32(&MF_MT_AUDIO_NUM_CHANNELS)?;
                require(
                    major == MFMediaType_Audio
                        && subtype == MFAudioFormat_AAC
                        && native.GetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND)? == RATE
                        && ((ch == 1 && expected.plan.mic) || (ch == 2 && expected.plan.system)),
                    "audio type",
                )?;
                require(!seen[ch as usize], "duplicate audio")?;
                seen[ch as usize] = true;
                r.SetCurrentMediaType(i, None, &audio_type(ch as u16, false)?)?;
                ch
            };
            let mut decoded_ch = channels;
            let (mut frames, mut end, mut last) = (0u64, 0u64, None);
            loop {
                let (mut flags, mut ts, mut sample) = (0, 0, None);
                r.ReadSample(
                    i,
                    0,
                    None,
                    Some(&mut flags),
                    Some(&mut ts),
                    Some(&mut sample),
                )?;
                if flags == MF_SOURCE_READERF_CURRENTMEDIATYPECHANGED.0 as u32 && channels > 0 {
                    let fmt = r.GetCurrentMediaType(i)?;
                    require(
                        fmt.GetGUID(&MF_MT_SUBTYPE)? == MFAudioFormat_PCM
                            && fmt.GetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND)? == RATE
                            && fmt.GetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE)? == 16,
                        "PCM change",
                    )?;
                    decoded_ch = fmt.GetUINT32(&MF_MT_AUDIO_NUM_CHANNELS)?;
                    require(
                        decoded_ch == channels || (channels == 1 && decoded_ch == 2),
                        "channel change",
                    )?;
                    flags = 0;
                    if sample.is_none() {
                        continue;
                    }
                }
                if flags == MF_SOURCE_READERF_CURRENTMEDIATYPECHANGED.0 as u32 && channels == 0 {
                    let fmt = r.GetCurrentMediaType(i)?;
                    require(
                        fmt.GetGUID(&MF_MT_SUBTYPE)? == MFVideoFormat_NV12
                            && [
                                expected.plan.size(),
                                (u64::from(expected.plan.width) << 32)
                                    | u64::from(expected.plan.height.next_multiple_of(16)),
                            ]
                            .contains(&fmt.GetUINT64(&MF_MT_FRAME_SIZE)?),
                        "video change",
                    )?;
                    flags = 0;
                    if sample.is_none() {
                        continue;
                    }
                }
                let eos = flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0;
                require(
                    flags & !(MF_SOURCE_READERF_ENDOFSTREAM.0 as u32) == 0,
                    "decode flags",
                )?;
                if let Some(s) = sample {
                    require(ts >= 0 && last.is_none_or(|t| ts > t), "decode time")?;
                    last = Some(ts);
                    let buffer = s.ConvertToContiguousBuffer()?;
                    let len = buffer.GetCurrentLength()? as u64;
                    let duration = if channels == 0 {
                        require(
                            len >= u64::from(expected.plan.width)
                                * u64::from(expected.plan.height)
                                * 3
                                / 2,
                            "short video",
                        )?;
                        if expected.markers || owned_scene {
                            let mut ptr = std::ptr::null_mut();
                            buffer.Lock(&mut ptr, None, None)?;
                            // SAFETY: all eight probes lie in the first row of the validated NV12 plane.
                            let mut value = 0u64;
                            for bit in 0..8 {
                                let x = (2 * bit + 1) * expected.plan.width as usize / 16;
                                if *ptr.add(x) > 128 {
                                    value |= 1 << bit;
                                }
                            }
                            buffer.Unlock()?;
                            if owned_scene {
                                match value {0x55=>proof.scene_hits[0]+=1,0xaa=>proof.scene_hits[1]+=1,
                                    _=>return Err(Error::Invalid("owned scene marker mismatch"))}
                            }else{require(value == frames % 256, "frame marker")?;}
                        }
                        frames += 1;
                        require(frames <= expected.frames, "extra frame")?;
                        u64::try_from(s.GetSampleDuration()?)
                            .map_err(|_| Error::Invalid("duration"))?
                    } else {
                        let stride = u64::from(decoded_ch) * 2;
                        require(len > 0 && len % stride == 0, "short PCM")?;
                        frames += len / stride;
                        ticks(len / stride, RATE.into())
                            .map_err(|_| Error::Invalid("audio time"))?
                    };
                    require(duration > 0, "zero duration")?;
                    end = (ts as u64)
                        .checked_add(duration)
                        .ok_or(Error::Invalid("end"))?;
                    require(
                        end <= expected.end_100ns.saturating_add(SECOND),
                        "excess duration",
                    )?;
                } else if !eos {
                    return Err(Error::Incomplete);
                }
                if eos {
                    break;
                }
            }
            require(frames > 0, "empty stream")?;
            if channels == 0 {
                require(
                    frames == expected.frames
                        && end.abs_diff(expected.end_100ns) <= SECOND.div_ceil(30),
                    "video count or duration",
                )?;
                proof.video_frames = frames;
                proof.video_end = end;
            } else {
                proof.audio_frames.push(frames);
                proof.audio_end.push(end);
            }
        }
    }
    require(
        proof.video_frames == expected.frames
            && proof
                .audio_end
                .iter()
                .all(|end| end.abs_diff(proof.video_end) <= 400_000),
        "decoded A/V skew",
    )?;
    if owned_scene {require(proof.scene_hits.iter().all(|n|*n>0)
        && proof.scene_hits.iter().sum::<u64>()==proof.video_frames,"owned scene must show both variants")?;}
    Ok(proof)
}
