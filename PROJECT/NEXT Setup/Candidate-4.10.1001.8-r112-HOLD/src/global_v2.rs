//! GLOBAL Stable discovery is independent per role. Split documents may veto
//! a release, but cannot mint an install grant, a descriptor or an Overlay lease.
use crate::{
    dynamic_catalog::{drive_id, sha, Package, ReleaseSource, Verified},
    dynamic_plan::{Channel, Grant, Version},
    fail, v_ok, R,
};
use serde::{
    de::{MapAccess, Visitor},
    Deserialize, Deserializer,
};
use std::{collections::BTreeSet, fmt};

pub const LAUNCHER_ID: &str = "1PFLhspXTi5Ora--bRs0LoJCLMwc4IPQ3";
pub const RUNTIME_ID: &str = "1p_hJb903c_Q2SOaJHFVjSpvquw0CjWGg";
pub const CHANNEL_ID: &str = "1lQgd0gEvwgXadSAcQ6GaZwJfrEGiL9i7";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Document {
    schema_version: u32,
    role: String,
    package: [Groups; 1],
}
#[derive(Deserialize)]
struct Groups {
    #[serde(rename = "GLOBAL")]
    global: Vec<Row>,
}
// A JSON Value map would silently collapse repeated channel names.
struct Row(String, Entry);
impl<'de> Deserialize<'de> for Row {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct Single;
        impl<'de> Visitor<'de> for Single {
            type Value = Row;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("one named release")
            }
            fn visit_map<M: MapAccess<'de>>(self, mut map: M) -> Result<Row, M::Error> {
                use serde::de::Error;
                let (name, [row]) = map
                    .next_entry::<String, [Entry; 1]>()?
                    .ok_or_else(|| M::Error::custom("missing channel"))?;
                if map.next_key::<serde::de::IgnoredAny>()?.is_some() {
                    return Err(M::Error::custom("ambiguous channel"));
                }
                Ok(Row(name, row))
            }
        }
        d.deserialize_map(Single)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    version: String,
    download_url: String,
    package_info: [Info; 1],
    visible: Option<String>,
    server_status: Option<String>,
    maintenance: Option<bool>,
    anti_rollback: Option<bool>,
    // Service display state is not authority to launch Overlay.
    #[serde(rename = "services")]
    _services: Option<serde::de::IgnoredAny>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Info {
    files: usize,
    sha256: String,
    manifest_sha256: String,
    size_bytes: u64,
    required_launcher_version: Option<String>,
    required_runtime_version: Option<String>,
}
fn version(s: &str) -> R<Version> {
    if !v_ok(s) {
        return Err(fail("Invalid Global V2 version"));
    }
    Ok(Version::parse(s)?)
}
fn hash(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|x| x.is_ascii_digit() || matches!(x, b'a'..=b'f'))
}
fn read(data: &[u8], role: &str, channel: &str) -> R<Entry> {
    if data.len() > 65536 {
        return Err(fail("Global V2 document too large"));
    }
    let doc: Document = serde_json::from_slice(data)
        .map_err(|_| fail(&format!("{role} unavailable: malformed Global V2 metadata")))?;
    let [groups] = doc.package;
    if doc.schema_version != 2 || doc.role != role || groups.global.len() > 64 {
        return Err(fail("Global V2 schema or role mismatch"));
    }
    let mut names = BTreeSet::new();
    let mut selected = None;
    for Row(name, row) in groups.global {
        if name.is_empty()
            || name.len() > 32
            || !name
                .bytes()
                .all(|x| x.is_ascii_alphanumeric() || matches!(x, b'-' | b'_'))
            || !names.insert(name.to_ascii_lowercase())
        {
            return Err(fail("Ambiguous Global V2 release"));
        }
        if name == channel {
            selected = Some(row)
        }
    }
    let row = selected.ok_or_else(|| fail(&format!("{role} {channel} unavailable")))?;
    let info = &row.package_info[0];
    if role == "build" {
        if !matches!(row.visible.as_deref(), Some("public" | "private"))
            || row.server_status.as_deref() != Some("online")
            || row.maintenance != Some(false)
            || row.anti_rollback != Some(true)
        {
            return Err(fail("Build unavailable: channel policy"));
        }
    } else if row.server_status.as_deref().is_some_and(|v| v != "online")
        || row.maintenance == Some(true)
        || row.anti_rollback == Some(false)
        || row.visible.as_deref().is_some_and(|v| v != "public")
        || info.required_launcher_version.is_some()
        || info.required_runtime_version.is_some()
    {
        return Err(fail("Global Stable unavailable"));
    }
    if version(&row.version).is_err()
        || drive_id(&row.download_url).is_err()
        || !(1..=100_000).contains(&info.files)
        || !(6..=2_147_483_648).contains(&info.size_bytes)
        || !hash(&info.sha256)
        || !hash(&info.manifest_sha256)
    {
        return Err(fail(&format!(
            "{role} {channel} unavailable: incomplete package metadata"
        )));
    }
    Ok(row)
}
impl Entry {
    fn matches(&self, p: &Package) -> bool {
        let i = &self.package_info[0];
        self.version == p.version
            && self.download_url == p.download_url
            && i.files == p.files
            && i.sha256 == p.sha256
            && i.manifest_sha256 == p.manifest_sha256
            && i.size_bytes == p.size_bytes
    }
}
#[derive(Debug, PartialEq, Eq, Clone)]
pub struct Snapshot {
    catalog: String,
    launcher: String,
    runtime: String,
    channel: Option<String>,
}

/// All I/O comes from fixed Drive IDs or an authenticated catalog pointer.
/// The old V2 envelope supplies only the signed Setup and catalog references.
/// Missing CH data must never block a fresh Global-only installation.
pub fn resolve(
    outer: &str,
    size: u64,
    grant: Option<&Grant>,
    now: u64,
    fetch: impl FnMut(&str) -> R<Vec<u8>>,
    source: impl FnOnce() -> R<Vec<u8>>,
) -> R<(Verified, Snapshot)> {
    resolve_with_key(outer,size,grant,now,fetch,source,crate::dynamic_catalog::KEY)
}

pub(crate) fn resolve_with_key(
    outer: &str,
    size: u64,
    grant: Option<&Grant>,
    now: u64,
    mut fetch: impl FnMut(&str) -> R<Vec<u8>>,
    source: impl FnOnce() -> R<Vec<u8>>,
    key: &str,
) -> R<(Verified, Snapshot)> {
    #[cfg(not(test))]
    if key!=crate::dynamic_catalog::KEY {return Err(fail("Unexpected release authority"))}
    if grant.is_some_and(|g| g.expires <= now || g.setup_sha256 != outer) {
        return Err(fail("Stale Container grant"));
    }
    let l = fetch(LAUNCHER_ID)?;
    let launcher = read(&l, "launcher", "Stable")?;
    let r = fetch(RUNTIME_ID)?;
    let runtime = read(&r, "runtime", "Stable")?;
    let mut channel = None;
    let mut requested = None;
    if let Some(g) = grant {
        match g.intent.channel {
            Channel::Global => {
                if version(&launcher.version)? != g.intent.version {
                    return Err(fail("Stale Global request"));
                }
            }
            ch @ (Channel::Cbt1 | Channel::CbtTest | Channel::Stable | Channel::Obt) => {
                let name = match ch {
                    Channel::Cbt1=>"CBT1", Channel::CbtTest=>"CBTTEST",
                    Channel::Stable=>"Stable", Channel::Obt=>"OBT", _=>unreachable!(),
                };
                let data = fetch(CHANNEL_ID)?;
                let build = read(&data, "build", name)?;
                let info = &build.package_info[0];
                // The archive carries a minimum Launcher version. The channel
                // pins the exact selected pair, including Runtime's own version.
                if version(&build.version)? != g.intent.version
                    || info.required_launcher_version.as_ref() != Some(&launcher.version)
                    || info.required_runtime_version.as_ref() != Some(&runtime.version)
                {
                    return Err(fail(
                        "Build unavailable: latest version or required Global pair changed",
                    ));
                }
                channel = Some(sha(&data));
                requested = Some((name, build));
            }
            _ => return Err(fail("Build channel unavailable")),
        }
    }
    let release = ReleaseSource::parse(&source()?, outer, size, grant)?;
    release.metadata(key)?;
    let verified = release.verify_with(&fetch(release.catalog_id()?)?,key)?;
    if !launcher.matches(&verified.body.launcher) || !runtime.matches(&verified.body.runtime) {
        return Err(fail(
            "Global unavailable: signed catalog differs from Stable",
        ));
    }
    if let Some((name, build)) = requested {
        if !verified
            .body
            .builds
            .iter()
            .any(|b| b.package.channel == (if name=="Stable" {"STABLE"} else {name}) && build.matches(&b.package))
        {
            return Err(fail(
                "Build unavailable: missing or different signed package",
            ));
        }
    }
    let snapshot = Snapshot {
        catalog: verified.digest.clone(),
        launcher: sha(&l),
        runtime: sha(&r),
        channel,
    };
    Ok((verified, snapshot))
}
