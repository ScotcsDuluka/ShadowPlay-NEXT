//! Versioned control-only protocol over inherited child stdin/stdout.
//! No pixels, audio, arbitrary executable paths, or shared public listener.
use serde::{Deserialize, Serialize};
use std::io::{self, Read, Write};
pub const VERSION: u32 = 1;
pub const MAX: usize = 8192;
pub const FRAMES: u64 = 60;
pub const RATE: u64 = 30;
pub const WIDTH: u32 = 640;
pub const HEIGHT: u32 = 360;
/// A single explicit display selection. The TEST lane never defaults to another
/// monitor or unbounded recording, and permits video-only capture.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DesktopTestPlan {
    pub monitor_id: String,
    pub luid: String,
    pub output: u32,
    pub width: u32,
    pub height: u32,
    pub rotation: i32,
    pub duration_ms: u64,
    #[serde(default,skip_serializing_if="Option::is_none")]
    pub recreate_after_frames: Option<u64>,
}
impl DesktopTestPlan {
    pub fn valid(&self) -> bool {
        !self.monitor_id.is_empty() && self.monitor_id.len() <= 512
            && !self.monitor_id.chars().any(char::is_control)
            && self.luid.len() == 16 && self.luid.bytes().all(|b|b.is_ascii_hexdigit())
            && self.rotation == 1
            && (128..=4096).contains(&self.width) && (128..=4096).contains(&self.height)
            && (self.width | self.height) & 1 == 0
            && (500..=5000).contains(&self.duration_ms)
            && self.recreate_after_frames.is_none_or(|n|(5..=30).contains(&n)&&self.duration_ms>=2500)
    }
}
pub const MAX_DESKTOP_TEST_FRAMES:u64 = 151;
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Binding {
    pub job_id: String,
    pub session_id: String,
}
pub fn valid_id(value: &str) -> bool {
    (1..=64).contains(&value.len())
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Envelope<T> {
    pub version: u32,
    pub body: T,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "type", deny_unknown_fields)]
pub enum Command {
    Stop { binding: Binding },
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "type", deny_unknown_fields)]
pub enum Event {
    Ready,
    Bound {
        binding: Binding,
    },
    Progress {
        binding: Binding,
        frames: u64,
    },
    Draining {
        binding: Binding,
    },
    Finalizing {
        binding: Binding,
    },
    Finalized {
        binding: Binding,
    },
    Verified {
        binding: Binding,
        frames: u64,
        decoded: u64,
        end_100ns: u64,
        audio_tracks: u64,
    },
    DesktopSourceLost { binding:Binding },
    DesktopSourceRecovered { binding:Binding },
    DesktopVerified {
        binding: Binding,
        target: DesktopTestPlan,
        frames: u64,
        decoded: u64,
        end_100ns: u64,
        audio_tracks: u64,
        max_frame_hold_100ns: u64,
        source_recreations: u64,
        scene_hits:[u64;2],
    },
    Cancelled {
        binding: Binding,
    },
    Failed {
        binding: Option<Binding>,
        reason: String,
    },
}
pub fn write<T: Serialize>(w: &mut impl Write, value: T) -> io::Result<()> {
    let bytes = serde_json::to_vec(&Envelope {
        version: VERSION,
        body: value,
    })
    .map_err(io::Error::other)?;
    if bytes.len() > MAX {
        return Err(io::Error::other("frame too large"));
    }
    w.write_all(&(bytes.len() as u32).to_le_bytes())?;
    w.write_all(&bytes)?;
    w.flush()
}
pub fn read<T: serde::de::DeserializeOwned>(r: &mut impl Read) -> io::Result<T> {
    let mut header = [0; 4];
    r.read_exact(&mut header)?;
    let len = u32::from_le_bytes(header) as usize;
    if len == 0 || len > MAX {
        return Err(io::Error::other("frame size"));
    }
    let mut data = vec![0; len];
    r.read_exact(&mut data)?;
    let env: Envelope<T> = serde_json::from_slice(&data).map_err(io::Error::other)?;
    if env.version != VERSION {
        return Err(io::Error::other("protocol version"));
    }
    Ok(env.body)
}
#[test]
fn envelope_and_limits() {
    let mut bytes = vec![];
    write(&mut bytes, Event::Ready).unwrap();
    assert!(matches!(
        read::<Event>(&mut bytes.as_slice()).unwrap(),
        Event::Ready
    ));
    assert!(read::<Event>(&mut ((MAX + 1) as u32).to_le_bytes().as_slice()).is_err());
    let mut bad = br#"{"version":2,"body":{"type":"Ready"}}"#.to_vec();
    let mut framed = (bad.len() as u32).to_le_bytes().to_vec();
    framed.append(&mut bad);
    assert!(read::<Event>(&mut framed.as_slice()).is_err());
}
