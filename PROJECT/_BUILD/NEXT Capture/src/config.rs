use crate::{paths, Result};
use serde::{Deserialize, Serialize};
use std::{
    fs::OpenOptions,
    io::{Read, Write},
    os::windows::fs::OpenOptionsExt,
    path::Path,
};
use windows_sys::Win32::Storage::FileSystem::FILE_FLAG_OPEN_REPARSE_POINT;

const MAX_BYTES: u64 = 64 * 1024;
const MAX_REVISION: u64 = (1 << 53) - 1;
pub(crate) fn load_manual_video(root:&Path)->Result<Option<duluka_control::ManualVideoSettings>>{
    let f=root.join("manual-video.json");
    if !paths::check_file(&f)? {return Ok(None)}
    let file=OpenOptions::new().read(true).custom_flags(FILE_FLAG_OPEN_REPARSE_POINT).open(f).map_err(|_|"video_config_unreadable")?;
    paths::check_handle(&file)?;
    let mut data=Vec::new();file.take(4097).read_to_end(&mut data).map_err(|_|"video_config_unreadable")?;
    if data.len()>4096{return Err("video_config_invalid")}
    let v:duluka_control::ManualVideoSettings=serde_json::from_slice(&data).map_err(|_|"video_config_invalid")?;
    if !v.valid(){return Err("video_config_invalid")}
    Ok(Some(v))
}
pub(crate) fn save_manual_video(root:&Path,previous:&duluka_control::ManualVideoSettings,next:&duluka_control::ManualVideoSettings)->Result<()>{
    let stored=load_manual_video(root)?;
    if stored.clone().unwrap_or_default()!=*previous || previous.revision.checked_add(1)!=Some(next.revision) || !next.valid(){return Err("video_config_conflict")}
    let mut tmp=tempfile::NamedTempFile::new_in(root).map_err(|_|"video_config_unwritable")?;
    serde_json::to_writer_pretty(tmp.as_file_mut(),next).map_err(|_|"video_config_unwritable")?;
    tmp.write_all(b"\n").and_then(|_|tmp.as_file_mut().sync_all()).map_err(|_|"video_config_unwritable")?;
    let f=root.join("manual-video.json");
    if stored.is_some(){tmp.persist(f).map_err(|_|"video_config_unwritable")?;}else{tmp.persist_noclobber(f).map_err(|_|"video_config_unwritable")?;}
    Ok(())
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Config {
    pub schema_version: u32,
    pub config_revision: u64,
    pub engine_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub encoder: Option<String>,
    pub source: String,
    pub profile: String,
    pub system_audio: bool,
    pub microphone: bool,
    pub output_folder: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub production_output: Option<crate::OutputBinding>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub desktop_test: Option<duluka_control::DesktopTestPlan>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            schema_version: 1,
            config_revision: 1,
            engine_id: "duluka".into(),
            encoder: Some("nvenc".into()),
            source: "Synthetic".into(),
            profile: "h264".into(),
            system_audio: false,
            microphone: false,
            output_folder: "Synthetic".into(),
            production_output: None,
            desktop_test: None,
        }
    }
}

impl Config {
    pub(crate) fn validate_for_session(&self, dev_manual: bool) -> Result<()> {
        if dev_manual && cfg!(feature="dev-manual")
            && self.source=="Desktop" && self.production_output.is_none()
            && self.desktop_test.as_ref().is_some_and(|p|p.recreate_after_frames.is_none()) {
            return self.validate_plan(true);
        }
        self.validate()
    }
    pub(crate) fn manual_audio_tracks(&self)->u64 {
        self.desktop_test.as_ref().and_then(|p|p.video.as_ref()).map_or(u64::from(self.system_audio),|v|v.audio.track_count(self.system_audio))
    }
    pub(crate) fn validate(&self) -> Result<()> {
        if crate::product_lane::configured(self) {return self.validate_plan(false)}
        if self.production_output.is_some() && self.desktop_test.is_some() {return Err("product_configuration_unverified")}
        self.validate_plan(false)
    }
    fn validate_plan(&self, allow_system: bool) -> Result<()> {
        if self.schema_version != 1 {
            return Err("unsupported_config_version");
        }
        if !(1..=MAX_REVISION).contains(&self.config_revision) {
            return Err("invalid_config_revision");
        }
        let supported = matches!(
            (
                self.engine_id.as_str(),
                self.encoder.as_deref(),
                self.profile.as_str()
            ),
            ("duluka", Some("nvenc" | "qsv"), "h264") | ("ffmpeg", None, "marker-30")
        );
        let source_ok = match self.source.as_str() {
            "Synthetic" => self.desktop_test.is_none() && self.encoder.as_deref()!=Some("qsv"),
            "Desktop" => self.engine_id == "duluka" && matches!(self.encoder.as_deref(), Some("nvenc" | "qsv"))
                && self.desktop_test.as_ref().is_some_and(|p|p.valid()),
            _ => false,
        };
        let mic_consistent=if allow_system {
            self.microphone==self.desktop_test.as_ref().and_then(|p|p.video.as_ref()).is_some_and(|v|v.audio.mic_enabled)
        } else {!self.microphone};
        if !supported || !source_ok || !mic_consistent || (self.system_audio && !allow_system) {
            return Err("unsupported_plan");
        }
        if self.production_output.as_ref().is_some_and(|b| !b.validate()) { return Err("invalid_gallery_binding"); }
        if !paths::valid_folder(&self.output_folder) {
            return Err("invalid_output_folder");
        }
        Ok(())
    }

    pub(crate) fn load(root: &Path) -> Result<Option<Self>> {
        let dest = root.join("config.json");
        if !paths::check_file(&dest)? {
            return Ok(None);
        }
        let file = OpenOptions::new()
            .read(true)
            .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
            .open(dest)
            .map_err(|_| "config_unreadable")?;
        paths::check_handle(&file)?;
        let mut bytes = Vec::new();
        file.take(MAX_BYTES + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| "config_unreadable")?;
        if bytes.len() as u64 > MAX_BYTES {
            return Err("config_too_large");
        }

        // Read the version first. Future versions need not have the V1 fields.
        #[derive(Deserialize)]
        struct Version {
            #[serde(rename = "schemaVersion")]
            schema: u32,
        }
        let version: Version = serde_json::from_slice(&bytes).map_err(|_| "config_invalid")?;
        if version.schema != 1 {
            return Err("unsupported_config_version");
        }
        let config: Self = serde_json::from_slice(&bytes).map_err(|_| "config_invalid")?;
        config.validate()?;
        Ok(Some(config))
    }

    pub(crate) fn save(&self, root: &Path, previous: Option<&Config>) -> Result<()> {
        self.validate()?;
        let mut tmp = tempfile::NamedTempFile::new_in(root).map_err(|_| "config_unwritable")?;
        serde_json::to_writer_pretty(tmp.as_file_mut(), self).map_err(|_| "config_unwritable")?;
        tmp.write_all(b"\n")
            .and_then(|_| tmp.as_file().sync_all())
            .map_err(|_| "config_unwritable")?;
        let dest = root.join("config.json");
        if let Some(old) = previous {
            if self.config_revision != old.config_revision + 1
                || Self::load(root)?.as_ref() != Some(old)
            {
                return Err("config_conflict");
            }
            tmp.persist(dest).map_err(|_| "config_unwritable")?;
        } else {
            tmp.persist_noclobber(dest)
                .map_err(|_| "config_unwritable")?;
        }
        Ok(())
    }
}

#[test]
fn manual_video_sidecar_bounds_revision_and_persistence() {
    let dir=tempfile::tempdir().unwrap();
    let before=duluka_control::ManualVideoSettings::default();
    assert!(load_manual_video(dir.path()).unwrap().is_none());
    // CAP032/CAP033 sidecars deserialize preserving existing values and default new controls.
    std::fs::write(dir.path().join("manual-video.json"),r#"{"revision":1,"fps":30,"bitrateMbps":20}"#).unwrap();
    assert_eq!(load_manual_video(dir.path()).unwrap(),Some(before.clone()));
    let mut after=before.clone();after.revision+=1;after.fps=75;after.bitrate_mbps=40;after.capture_cursor=true;after.audio.system_volume=62;after.audio.mic_enabled=true;after.audio.mic_endpoint_id=Some("fixture-device".into());after.audio.mic_volume=37;after.audio.mic_boost_db=15;after.audio.tracks=duluka_control::AudioTracks::Separate;
    save_manual_video(dir.path(),&before,&after).unwrap();
    assert_eq!(load_manual_video(dir.path()).unwrap(),Some(after.clone()));
    assert!(save_manual_video(dir.path(),&before,&after).is_err());
    let mut invalid=after.clone();invalid.revision+=1;invalid.fps=121;
    assert!(save_manual_video(dir.path(),&after,&invalid).is_err());
    invalid.fps=120;invalid.bitrate_mbps=0;
    assert!(save_manual_video(dir.path(),&after,&invalid).is_err());
    invalid.bitrate_mbps=50;invalid.audio.mic_boost_db=31;
    assert!(save_manual_video(dir.path(),&after,&invalid).is_err());
    invalid.audio.mic_boost_db=10;invalid.audio.mic_endpoint_id=None;
    assert!(save_manual_video(dir.path(),&after,&invalid).is_err());
    assert_eq!(after.audio.track_count(true),2);let mut single=after.audio.clone();single.tracks=duluka_control::AudioTracks::Single;assert_eq!(single.track_count(true),1);
    assert_eq!(load_manual_video(dir.path()).unwrap(),Some(after));
}
