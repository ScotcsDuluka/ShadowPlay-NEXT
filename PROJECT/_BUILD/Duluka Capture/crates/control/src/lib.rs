//! Versioned control-only protocol over inherited child stdin/stdout.
//! No pixels, audio, arbitrary executable paths, or shared public listener.
use serde::{Deserialize, Serialize};
use std::io::{self, Read, Write};
#[cfg(feature="product-permit")] pub mod product_permit;
pub const VERSION: u32 = 1;
pub const MAX: usize = 8192;
pub const FRAMES: u64 = 60;
pub const RATE: u64 = 30;
pub const WIDTH: u32 = 640;
pub const HEIGHT: u32 = 360;
/// User-selected DEV video limits; revision is independent of the existing configRevision=2.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct ManualVideoSettings {
    pub revision:u64, pub fps:u32, pub bitrate_mbps:u32,
    #[serde(default)] pub capture_cursor:bool,
    #[serde(default)] pub audio:ManualAudioSettings,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum AudioTracks { Single, Separate }
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct ManualAudioSettings {
    pub system_volume:u32,
    pub mic_enabled:bool,
    pub mic_endpoint_id:Option<String>,
    pub mic_volume:u32,
    pub mic_boost_db:u32,
    pub tracks:AudioTracks,
}
impl Default for ManualAudioSettings {
    fn default()->Self{Self{system_volume:100,mic_enabled:false,mic_endpoint_id:None,mic_volume:100,mic_boost_db:0,tracks:AudioTracks::Single}}
}
impl ManualAudioSettings {
    pub fn valid(&self)->bool {
        self.system_volume<=100 && self.mic_volume<=100 && self.mic_boost_db<=30
            && self.mic_endpoint_id.as_ref().is_none_or(|id|!id.is_empty()&&id.len()<=512&&!id.chars().any(char::is_control))
            && (!self.mic_enabled||self.mic_endpoint_id.is_some())
    }
    pub fn track_count(&self,system:bool)->u64 {
        let n=u64::from(system)+u64::from(self.mic_enabled);
        if self.tracks==AudioTracks::Single {n.min(1)} else {n}
    }
}
#[cfg(feature="endpoint-list")]
pub fn capture_endpoints_json()->serde_json::Value {
    match duluka_audio::Wasapi::capture_endpoints(){
        Ok(list)=>serde_json::Value::Array(list.into_iter().take(64).filter(|e|!e.id.is_empty()&&e.id.len()<=512&&!e.id.chars().any(char::is_control)).map(|e|serde_json::json!({"id":e.id,"name":e.name.chars().take(128).collect::<String>(),"isDefault":e.is_default})).collect()),
        Err(_)=>serde_json::Value::Null
    }
}
impl Default for ManualVideoSettings {
    fn default()->Self { Self{revision:1,fps:30,bitrate_mbps:20,capture_cursor:false,audio:ManualAudioSettings::default()} }
}
impl ManualVideoSettings {
    pub fn valid(&self)->bool { (1..=(1u64<<53)-1).contains(&self.revision) && (30..=120).contains(&self.fps) && (1..=120).contains(&self.bitrate_mbps) && self.audio.valid() }
}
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
    #[serde(default,skip_serializing_if="Option::is_none")]
    pub video: Option<ManualVideoSettings>,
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
            && self.video.as_ref().is_none_or(|v|v.valid()&&self.recreate_after_frames.is_none())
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
