use crate::{Config, Result, Runtime};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{os::windows::ffi::OsStrExt, path::Path};
use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;

// Synthetic preview reserve only. Live recording needs its own storage budget.
const RESERVE: u64 = 16 * 1024 * 1024;
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Policy {
    mode: String,
    encoders: Vec<String>,
}

fn storage(dir: &Path) -> (Option<u64>, bool) {
    let path: Vec<_> = dir.as_os_str().encode_wide().chain(Some(0)).collect();
    let mut free = 0;
    let ok = unsafe {
        GetDiskFreeSpaceExW(
            path.as_ptr(),
            &mut free,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    };
    if ok == 0 {
        return (None, false);
    }
    let writable = tempfile::NamedTempFile::new_in(dir)
        .and_then(|f| f.close())
        .is_ok();
    (Some(free), writable)
}

fn resolve<'a>(
    config: &Config,
    policy: &'a Policy,
    space: (Option<u64>, bool),
    verified: &[&str],
) -> Result<&'a str> {
    config.validate()?;
    let manual = match policy.mode.as_str() {
        "Manual" if policy.encoders.len() == 1 => true,
        "Auto" if !policy.encoders.is_empty() => false,
        _ => return Err("invalid_encoder_policy"),
    };
    if policy.encoders.len() > 4
        || policy.encoders.iter().any(|e| {
            !matches!(
                e.as_str(),
                "nvenc" | "qsv" | "libx264" | "h264_nvenc" | "h264_qsv" | "h264_amf"
            )
        })
    {
        return Err("unsupported_encoder");
    }
    if space.0.ok_or("storage_unavailable")? < RESERVE {
        return Err("insufficient_space");
    }
    if !space.1 {
        return Err("output_not_writable");
    }
    policy
        .encoders
        .iter()
        .map(String::as_str)
        .find(|name| {
            verified.contains(name)
                && match config.encoder.as_deref() {
                    Some(selected) => selected == *name,
                    None => !matches!(*name, "nvenc" | "qsv"),
                }
        })
        .ok_or(if manual {
            "encoder_unverified"
        } else {
            "no_verified_encoder"
        })
}

impl Runtime {
    pub(crate) fn preview(&self, policy: Policy) -> Result<Value> {
        let config = self.config().ok_or("config_invalid")?;
        let dirs = &self.resources.as_ref().ok_or("runtime_unavailable")?.dirs;
        // Product preview uses only metadata from the explicitly saved Gallery
        // folder; no write probe or media enumeration in the user's directory.
        let product = if self.status().channel=="Product" { Some(crate::product_output::resolve()?) } else { None };
        let space = if let Some(ref p)=product {
            let wide:Vec<_>=p.binding.gallery_root.as_os_str().encode_wide().chain(Some(0)).collect();
            let mut free=0;
            let ok=unsafe{GetDiskFreeSpaceExW(wide.as_ptr(),&mut free,std::ptr::null_mut(),std::ptr::null_mut())}!=0;
            (ok.then_some(free), true)
        } else {
            let _guard=dirs.output_guard.as_ref().ok_or("storage_unavailable")?;
            storage(&dirs.root.join("Output").join(&config.output_folder))
        };
        // MFT registration does not establish adapter readiness.
        // Only the engine adapter can supply verified encoders, never the IPC client.
        let verified: &[&str] = if self
            .sessions
            .adapter_state(&config.engine_id, config.encoder.as_deref())
            == crate::session::EngineState::Ready
        {
            if config.encoder.as_deref()==Some("qsv") { &["qsv"] } else { &["nvenc"] }
        } else {
            &[]
        };
        let decision = resolve(config, &policy, space, verified);
        Ok(
            json!({"requested":{"config":config,"policy":policy},"resolved":decision.ok().map(|e|json!({"encoder":e,"source":config.source,"profile":config.profile,"engineId":config.engine_id,"configRevision":config.config_revision})),"actual":null,"reason":decision.err(),"storage":{"availableBytes":space.0,"reserveBytes":RESERVE,"writable":space.1}}),
        )
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn request(mode: &str, names: &[&str]) -> Policy {
        Policy {
            mode: mode.into(),
            encoders: names.iter().map(|n| n.to_string()).collect(),
        }
    }
    #[test]
    fn s05_headless_software_and_policy_order() {
        let c = Config {
            engine_id: "ffmpeg".into(),
            encoder: None,
            profile: "marker-30".into(),
            ..Config::default()
        };
        let space = (Some(RESERVE), true);
        let auto = request("Auto", &["h264_qsv", "libx264"]);
        assert_eq!(
            resolve(&c, &auto, space, &["libx264", "h264_nvenc"]),
            Ok("libx264")
        );
        assert_eq!(
            resolve(&c, &auto, space, &["libx264", "h264_qsv"]),
            Ok("h264_qsv")
        );
        assert_eq!(
            resolve(&c, &auto, space, &["h264_nvenc"]),
            Err("no_verified_encoder")
        );
        assert_eq!(
            resolve(&c, &request("Manual", &["h264_qsv"]), space, &["libx264"]),
            Err("encoder_unverified")
        );
        assert_eq!(
            resolve(&c, &request("Manual", &["libx264"]), space, &["libx264"]),
            Ok("libx264")
        );
    }
    #[test]
    fn s05_storage_failures() {
        let p = request("Manual", &["libx264"]);
        for (space, reason) in [
            ((Some(0), true), "insufficient_space"),
            ((None, false), "storage_unavailable"),
            ((Some(RESERVE), false), "output_not_writable"),
        ] {
            assert_eq!(
                resolve(&Config::default(), &p, space, &["libx264"]),
                Err(reason)
            );
        }
    }
}
