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
    pub(crate) fn validate(&self) -> Result<()> {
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
            ("duluka", Some("nvenc"), "h264") | ("ffmpeg", None, "marker-30")
        );
        let source_ok = match self.source.as_str() {
            "Synthetic" => self.desktop_test.is_none(),
            "Desktop" => self.engine_id == "duluka" && self.encoder.as_deref() == Some("nvenc")
                && self.desktop_test.as_ref().is_some_and(|p|p.valid()),
            _ => false,
        };
        if !supported || !source_ok || self.microphone || self.system_audio {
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
