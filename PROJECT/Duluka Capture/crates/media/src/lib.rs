//! One staged native MP4 per session. No process or device acquisition.
use duluka_audio::{Block, RATE, Track};
use duluka_session::{SECOND, ticks};
use std::{
    fs,
    marker::PhantomData,
    os::windows::ffi::OsStrExt,
    path::{Path, PathBuf},
    rc::Rc,
};
use windows::{
    Win32::{
        Media::MediaFoundation::*,
        Storage::FileSystem::{GetDiskFreeSpaceExW, MoveFileW},
        System::Com::*,
    },
    core::{GUID, PCWSTR},
};
mod timeline;
mod verify;
pub use timeline::{TimedMux, TimedPacket, TimedResult, TimingEvidence};
pub use verify::{Evidence, verify, verify_owned_scene};

#[derive(Debug)]
pub enum Error {
    Windows(windows::core::Error),
    Io(std::io::Error),
    Invalid(&'static str),
    Space,
    Incomplete,
}
impl From<windows::core::Error> for Error {
    fn from(e: windows::core::Error) -> Self {
        match e.code().0 as u32 {
            0x80070070 | 0x80070027 | 0x80030070 => Self::Space,
            _ => Self::Windows(e),
        }
    }
}
impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        match e.raw_os_error() {
            Some(112 | 39) => Self::Space,
            _ => Self::Io(e),
        }
    }
}
pub type Result<T> = std::result::Result<T, Error>;
fn require(ok: bool, why: &'static str) -> Result<()> {
    if ok { Ok(()) } else { Err(Error::Invalid(why)) }
}
fn wide(path: &Path) -> Result<Vec<u16>> {
    let mut name: Vec<_> = path.as_os_str().encode_wide().collect();
    require(!name.contains(&0), "path")?;
    name.push(0);
    Ok(name)
}
fn media_path(path: &Path) -> Result<Vec<u16>> {
    let full = fs::canonicalize(path.parent().ok_or(Error::Invalid("parent"))?)?
        .join(path.file_name().ok_or(Error::Invalid("name"))?);
    let mut name = wide(&full)?;
    // SourceReader interprets the Win32 extended path prefix as a network URL.
    if name.starts_with(&[92, 92, 63, 92]) && name.get(5) == Some(&58) {
        name.drain(..4);
    }
    Ok(name)
}
struct Runtime(PhantomData<Rc<()>>);
impl Runtime {
    fn start() -> Result<Self> {
        // SAFETY: paired on this thread. Runtime is neither Send nor Sync.
        unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
            if let Err(e) = MFStartup(MF_VERSION, MFSTARTUP_FULL) {
                CoUninitialize();
                return Err(e.into());
            }
        }
        Ok(Self(PhantomData))
    }
}
impl Drop for Runtime {
    fn drop(&mut self) {
        unsafe {
            let _ = MFShutdown();
            CoUninitialize();
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Plan {
    pub width: u32,
    pub height: u32,
    pub system: bool,
    pub mic: bool,
}
impl Plan {
    fn tracks(self) -> impl Iterator<Item = (Track, u16)> {
        [(Track::System, 2, self.system), (Track::Mic, 1, self.mic)]
            .into_iter()
            .filter(|v| v.2)
            .map(|v| (v.0, v.1))
    }
    fn size(self) -> u64 {
        (u64::from(self.width) << 32) | u64::from(self.height)
    }
    fn validate(self) -> Result<()> {
        require(
            (128..=4096).contains(&self.width)
                && (128..=4096).contains(&self.height)
                && (self.width | self.height) & 1 == 0,
            "dimensions",
        )
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Expected {
    pub plan: Plan,
    pub frames: u64,
    pub end_100ns: u64,
    pub markers: bool,
}
fn media(major: GUID, sub: GUID) -> Result<IMFMediaType> {
    unsafe {
        let t = MFCreateMediaType()?;
        t.SetGUID(&MF_MT_MAJOR_TYPE, &major)?;
        t.SetGUID(&MF_MT_SUBTYPE, &sub)?;
        Ok(t)
    }
}
fn audio_type(ch: u16, aac: bool) -> Result<IMFMediaType> {
    let t = media(
        MFMediaType_Audio,
        if aac {
            MFAudioFormat_AAC
        } else {
            MFAudioFormat_PCM
        },
    )?;
    let channels = u32::from(ch);
    unsafe {
        t.SetUINT32(&MF_MT_AUDIO_NUM_CHANNELS, channels)?;
        t.SetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND, RATE)?;
        t.SetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE, 16)?;
        if aac {
            t.SetUINT32(
                &MF_MT_AUDIO_AVG_BYTES_PER_SECOND,
                if ch == 1 { 12000 } else { 20000 },
            )?;
            t.SetUINT32(&MF_MT_AAC_PAYLOAD_TYPE, 0)?
        } else {
            t.SetUINT32(&MF_MT_AUDIO_BLOCK_ALIGNMENT, 2 * channels)?;
            t.SetUINT32(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, 2 * channels * RATE)?
        }
    }
    Ok(t)
}
fn nals(data: &[u8]) -> impl Iterator<Item = &[u8]> {
    let mut remaining = data;
    std::iter::from_fn(move || {
        let start = remaining.windows(3).position(|n| n == [0, 0, 1])? + 3;
        let body = &remaining[start..];
        let end = body
            .windows(3)
            .position(|n| n == [0, 0, 1])
            .unwrap_or(body.len());
        remaining = &body[end..];
        let mut nal = &body[..end];
        while nal.last() == Some(&0) {
            nal = &nal[..nal.len() - 1]
        }
        Some(nal)
    })
}
fn header(data: &[u8]) -> Result<Vec<u8>> {
    let mut bytes = vec![];
    for kind in [7, 8, 5] {
        let nal = nals(data)
            .find(|n| n.first().is_some_and(|b| b & 31 == kind))
            .ok_or(Error::Invalid("missing SPS/PPS/IDR"))?;
        require(nal.len() >= 2, "short NAL")?;
        if kind != 5 {
            bytes.extend([0, 0, 0, 1]);
            bytes.extend(nal);
        }
    }
    Ok(bytes)
}

pub struct Mux {
    writer: IMFSinkWriter,
    _runtime: Runtime,
    stage: PathBuf,
    plan: Plan,
    video: u32,
    streams: [Option<u32>; 2],
    audio_end: [u64; 2],
    frames: u64,
    end: u64,
    reserve: u64,
    failed: bool,
}
impl Mux {
    /// dir is a new per-job directory under the caller's validated output root.
    pub fn start(
        dir: &Path,
        plan: Plan,
        first: &[u8],
        pts: u64,
        duration: u64,
        reserve: u64,
    ) -> Result<Self> {
        let mut mux = Self::prepare(dir,plan,first,reserve,false,30,2_000_000)?;
        mux.video(first,pts,duration)?;
        Ok(mux)
    }
    fn prepare(dir:&Path, plan:Plan, first:&[u8], reserve:u64, manual_audio:bool, fps:u32, bitrate:u32)->Result<Self> {
        plan.validate()?;
        require((30..=120).contains(&fps) && (1_000_000..=120_000_000).contains(&bitrate),"video settings")?;
        let sequence = header(first)?;
        let rt = Runtime::start()?;
        fs::create_dir(dir)?;
        let stage = fs::canonicalize(dir)?.join("pending.mp4");
        space(&stage, reserve, first.len())?;
        let url = media_path(&stage)?;
        unsafe {
            let mut attrs = None;
            if manual_audio {
                // A static DXGI image may have no successor packet yet. Never
                // wait for it synchronously on the single session pump.
                MFCreateAttributes(&mut attrs,1)?;
                attrs.as_ref().ok_or(Error::Invalid("writer attributes"))?
                    .SetUINT32(&MF_SINK_WRITER_DISABLE_THROTTLING,1)?;
            }
            let writer = MFCreateSinkWriterFromURL(PCWSTR(url.as_ptr()), None, attrs.as_ref())?;
            let h = media(MFMediaType_Video, MFVideoFormat_H264)?;
            h.SetUINT64(&MF_MT_FRAME_SIZE, plan.size())?;
            h.SetUINT64(&MF_MT_FRAME_RATE, (u64::from(fps) << 32) | 1)?;
            h.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, (1u64 << 32) | 1)?;
            h.SetUINT32(&MF_MT_INTERLACE_MODE, 2)?;
            h.SetUINT32(&MF_MT_AVG_BITRATE, bitrate)?;
            h.SetBlob(&MF_MT_MPEG_SEQUENCE_HEADER, &sequence)?;
            let video = writer.AddStream(&h)?;
            let mut streams = [None; 2];
            for (track, ch) in plan.tracks() {
                streams[track as usize] = Some(writer.AddStream(&audio_type(ch, true)?)?);
            }
            writer.SetInputMediaType(video, &h, None)?;
            for (track, ch) in plan.tracks() {
                writer.SetInputMediaType(
                    streams[track as usize].unwrap(),
                    &audio_type(ch, false)?,
                    None,
                )?;
            }
            writer.BeginWriting()?;
            let mux = Self {
                writer,
                _runtime: rt,
                stage,
                plan,
                video,
                streams,
                audio_end: [0; 2],
                frames: 0,
                end: 0,
                reserve,
                failed: false,
            };
            Ok(mux)
        }
    }
    fn submit(&mut self, id: u32, bytes: &[u8], pts: u64, duration: u64, key: bool) -> Result<()> {
        require(!self.failed, "writer failed")?;
        self.failed = true;
        space(&self.stage, self.reserve, bytes.len())?;
        require(
            !bytes.is_empty()
                && bytes.len() <= u32::MAX as usize
                && duration > 0
                && pts.saturating_add(duration) <= i64::MAX as u64,
            "sample",
        )?;
        unsafe {
            let buf = MFCreateMemoryBuffer(bytes.len() as u32)?;
            let mut dest = std::ptr::null_mut();
            buf.Lock(&mut dest, None, None)?;
            // SAFETY: buffer allocated with exactly bytes.len() writable bytes, unlocked before submission.
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), dest, bytes.len());
            buf.Unlock()?;
            buf.SetCurrentLength(bytes.len() as u32)?;
            let s = MFCreateSample()?;
            s.AddBuffer(&buf)?;
            s.SetSampleTime(pts as i64)?;
            s.SetSampleDuration(duration as i64)?;
            if key {
                s.SetUINT32(&MFSampleExtension_CleanPoint, 1)?;
            }
            self.writer.WriteSample(id, &s)?;
        }
        self.failed = false;
        Ok(())
    }
    pub fn video(&mut self, bytes: &[u8], pts: u64, duration: u64) -> Result<()> {
        require(
            pts >= self.end && (bytes.starts_with(&[0, 0, 1]) || bytes.starts_with(&[0, 0, 0, 1])),
            "video order or format",
        )?;
        let key = nals(bytes).any(|n| n.first().is_some_and(|b| b & 31 == 5));
        self.submit(self.video, bytes, pts, duration, key)?;
        self.frames += 1;
        self.end = pts + duration;
        Ok(())
    }
    pub fn audio(&mut self, b: &Block) -> Result<()> {
        let i = b.track as usize;
        let id = self.streams[i].ok_or(Error::Invalid("disabled audio"))?;
        let ch = if b.track == Track::System { 2 } else { 1 };
        require(
            b.channels == ch
                && b.samples.len().is_multiple_of(ch as usize)
                && b.start_100ns >= self.audio_end[i],
            "audio format or order",
        )?;
        let dur = b
            .end_100ns
            .checked_sub(b.start_100ns)
            .ok_or(Error::Invalid("audio duration"))?;
        let expected = ticks((b.samples.len() / ch as usize) as u64, RATE.into())
            .map_err(|_| Error::Invalid("audio size"))?;
        require(dur.abs_diff(expected) <= 1, "audio duration")?;
        let bytes: Vec<_> = b.samples.iter().flat_map(|v| v.to_le_bytes()).collect();
        self.submit(id, &bytes, b.start_100ns, dur, false)?;
        self.audio_end[i] = b.end_100ns;
        Ok(())
    }
    /// Finalize drains the AAC transforms. A successful HRESULT alone never publishes.
    pub fn finalize(self) -> Result<PathBuf> {
        if self.failed {
            return Err(Error::Incomplete);
        }
        unsafe {
            self.writer.Finalize()?;
        }
        for (t, _) in self.plan.tracks() {
            require(
                self.audio_end[t as usize] > 0
                    && self.audio_end[t as usize].abs_diff(self.end) <= 400_000,
                "input A/V skew",
            )?
        }
        let path = self.stage.clone();
        drop(self);
        fs::OpenOptions::new().write(true).open(&path)?.sync_all()?;
        Ok(path)
    }
}
fn space(path: &Path, reserve: u64, needed: usize) -> Result<()> {
    let dir = wide(path.parent().ok_or(Error::Invalid("output"))?)?;
    let mut available = 0;
    unsafe { GetDiskFreeSpaceExW(PCWSTR(dir.as_ptr()), Some(&mut available), None, None)? };
    if available.saturating_sub(reserve) < needed as u64 {
        return Err(Error::Space);
    }
    Ok(())
}
/// Retry a sealed staging file using the original expected counts. Never overwrite a user file.
pub fn recover(dir: &Path, expected: Expected) -> Result<Evidence> {
    let stage = dir.join("pending.mp4");
    let dest = dir.join("recording.mp4");
    if !stage.try_exists()? {
        return verify(&dest, expected);
    }
    let evidence = verify(&stage, expected)?;
    let old = wide(&stage)?;
    let new = wide(&dest)?;
    unsafe { MoveFileW(PCWSTR(old.as_ptr()), PCWSTR(new.as_ptr()))? }
    Ok(evidence)
}

/// The TEST owner only publishes a finalized file after the whole decoded
/// video has the agreed neutral changing marker. No user scene is inferred.
pub fn recover_owned_scene(dir:&Path,expected:Expected)->Result<Evidence>{
    let stage=dir.join("pending.mp4");let dest=dir.join("recording.mp4");
    if dest.exists(){return Err(Error::Invalid("owned scene output already exists"))}
    let proof=verify_owned_scene(&stage,expected)?;
    let old=wide(&stage)?;let new=wide(&dest)?;
    unsafe{MoveFileW(PCWSTR(old.as_ptr()),PCWSTR(new.as_ptr()))?}
    Ok(proof)
}

#[test]
fn exhausted_budget() {
    let file = std::env::temp_dir().join("pending.mp4");
    assert!(matches!(space(&file, u64::MAX, 1), Err(Error::Space)));
    assert!(matches!(
        Error::from(std::io::Error::from_raw_os_error(112)),
        Error::Space
    ));
}
