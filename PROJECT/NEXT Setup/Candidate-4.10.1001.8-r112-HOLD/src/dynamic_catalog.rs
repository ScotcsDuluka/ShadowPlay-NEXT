//! The V2 feed only discovers signed release metadata.
use crate::{dynamic_plan::*, fail, identity_descriptor as d, split_release as split, R};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD as B64, Engine};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};

pub(crate) const KEY:&str="4d988fdb5a632bdcbe1a9b112dfaefa0a9fdba7d0f18e617414b41dcf2f5abc266de177eb56a443973f2b18d29547ae3ee090b04da0429415fbe5939136100fb";
pub const VERSION: &str = env!("NEXT_DYNAMIC_VERSION");
pub(crate) fn sha(b: &[u8]) -> String {
    format!("{:x}", Sha256::digest(b))
}
fn digest(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|b| b.is_ascii_digit() || matches!(b, b'a'..=b'f'))
}
fn version(s: &str) -> R<Version> {
    if !crate::v_ok(s) {
        return Err(fail("version outside Windows range"));
    }
    Ok(Version::parse(s)?)
}
pub fn drive_id(url: &str) -> R<&str> {
    url.strip_prefix("https://drive.usercontent.google.com/download?id=")
        .and_then(|x| x.strip_suffix("&export=download"))
        .filter(|x| {
            (10..=128).contains(&x.len())
                && x.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
        })
        .ok_or_else(|| fail("unapproved download URL"))
}
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Package {
    pub role: String,
    pub channel: String,
    pub version: String,
    pub revision: String,
    pub download_url: String,
    pub sha256: String,
    pub size_bytes: u64,
    pub manifest_sha256: String,
    pub files: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub required_launcher: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub runtime_sha256: Option<String>,
}
impl Package {
    fn checked(&self, role: &str) -> R<Artifact> {
        let a = Artifact {
            version: version(&self.version)?,
            sha256: self.sha256.clone(),
            size: self.size_bytes,
        };
        if self.role != role
            || !a.valid()
            || a.size < 6
            || !digest(&self.manifest_sha256)
            || !(1..=100000).contains(&self.files)
            || !(1..=10).contains(&self.revision.len())
            || !self.revision.bytes().all(|b| b.is_ascii_digit())
            || (role != "build"
                && (self.channel != "GLOBAL"
                    || self.required_launcher.is_some()
                    || self.runtime_sha256.is_some()))
        {
            return Err(fail("invalid signed role"));
        }
        drive_id(&self.download_url)?;
        Ok(a)
    }
    pub fn path(&self, dir: &std::path::Path) -> std::path::PathBuf {
        dir.join(format!("{}.7z", self.sha256))
    }
}
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Pin {
    pub version: String,
    pub sha256: String,
    pub size_bytes: u64,
}
impl Pin {
    pub fn artifact(&self) -> R<Artifact> {
        let a = Artifact {
            version: version(&self.version)?,
            sha256: self.sha256.clone(),
            size: self.size_bytes,
        };
        if !a.valid() {
            return Err(fail("invalid signed artifact"));
        }
        Ok(a)
    }
}
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub(crate) struct Base {
    pub package_sha256: String,
    pub manifest_sha256: String,
    pub launcher: Pin,
    pub runtime: Pin,
}
#[derive(Serialize, Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub(crate) struct Detached {
    pub descriptor_b64: String,
    pub signature_b64: String,
}
pub(crate) struct VerifiedDescriptor {
    pub raw: Vec<u8>,
    pub sig: Vec<u8>,
    pub desc: d::Descriptor,
}
fn check_base_identity(id: &str, manifest: &str, launcher: &Artifact, runtime: &Artifact) -> R<()> {
    if !digest(manifest) || launcher.sha256 == runtime.sha256 {
        return Err(fail("invalid base manifest or aliased roles"));
    }
    if id == split::RC100_ID {
        let (l, r) = split::rc100_roles()?;
        if manifest != split::RC100_MANIFEST || launcher != &l || runtime != &r {
            return Err(fail("RC100 base identity mismatch"));
        }
    } else {
        let pair = serde_json::json!({"launcher":launcher.sha256,"runtime":runtime.sha256});
        if sha(&serde_json::to_vec(&pair)?) != id {
            return Err(fail("Global identity differs from signed role pair"));
        }
    }
    Ok(())
}

pub(crate) fn decode(s: &str) -> R<Vec<u8>> {
    let bytes = B64.decode(s)?;
    if B64.encode(&bytes) != s {
        return Err(fail("noncanonical base64url"));
    }
    Ok(bytes)
}
impl Detached {
    pub fn verify(&self, key: &str) -> R<VerifiedDescriptor> {
        let raw = decode(&self.descriptor_b64)?;
        let sig = decode(&self.signature_b64)?;
        if raw.len() > 4096 {
            return Err(fail("descriptor too long"));
        }
        let desc = d::verify_dynamic_detached(&raw, &sig, key)?;
        version(&desc.version)?;
        Ok(VerifiedDescriptor { raw, sig, desc })
    }
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Build {
    pub package: Package,
    pub descriptor: Detached,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Body {
    pub schema_version: u32,
    pub product: String,
    pub setup: Pin,
    pub launcher: Package,
    pub runtime: Package,
    pub runtime_fingerprint: String,
    pub global: Detached,
    pub builds: Vec<Build>,
    pub previous_bases: Vec<Base>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Envelope {
    catalog_b64: String,
    signature_b64: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Setup {
    signature: String,
    version: String,
    download_url: String,
    sha256: String,
    size_bytes: u64,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Source {
    download_url: String,
    sha256: String,
}
#[derive(Deserialize)]
struct Status {
    server_status: String,
    maintenance: bool,
    version: String,
}
impl Status {
    fn ensure(&self, v: &str) -> R<()> {
        if self.server_status != "online" || self.maintenance || self.version != v {
            return Err(fail("Version unavailable or in maintenance"));
        }
        Ok(())
    }
}
#[derive(Deserialize)]
pub struct Feed {
    #[serde(flatten)]
    source: ReleaseSource,
    launcher: Status,
    #[serde(default)]
    channels: Value,
}

pub(crate) fn setup_domain(v: &str, sha: &str, n: u64, url: &str, cat: &str) -> Vec<u8> {
    format!("ShadowPlay-NEXT-Dynamic-Setup-v1\0{v}\n{sha}\n{n}\n{url}\n{cat}").into_bytes()
}
// Shared signed pointers. The split client never selects packages from the
// legacy launcher/channels status rows, even when both formats are published.
#[derive(Deserialize)]
pub(crate) struct ReleaseSource {
    schema_version: u32,
    dynamic_setup: Setup,
    dynamic_catalog: Source,
}
impl ReleaseSource {
    pub(crate) fn metadata(&self, key: &str) -> R<()> {
        let s = &self.dynamic_setup;
        let input = setup_domain(
            &s.version,
            &s.sha256,
            s.size_bytes,
            &s.download_url,
            &self.dynamic_catalog.sha256,
        );
        let h = &s.signature;
        if h.len() != 128 || !h.is_ascii() || !digest(&h[..64]) || !digest(&h[64..]) {
            return Err(fail("invalid Setup signature encoding"));
        }
        let sig = (0..128)
            .step_by(2)
            .map(|i| u8::from_str_radix(&h[i..i + 2], 16))
            .collect::<Result<Vec<_>, _>>()?;
        if !d::verify_message(key, &input, &sig) {
            return Err(fail("Setup metadata signature invalid"));
        }
        Ok(())
    }
    pub fn authenticate(&self) -> R<()> {
        self.metadata(KEY)
    }
    pub fn parse(bytes: &[u8], outer: &str, size: u64, grant: Option<&Grant>) -> R<Self> {
        if bytes.len() > 65536 {
            return Err(fail("V2 too large"));
        }
        let v: Self = serde_json::from_slice(bytes)?;
        let s = &v.dynamic_setup;
        if v.schema_version != 2
            || s.version != VERSION
            || s.sha256 != outer
            || !digest(outer)
            || s.size_bytes != size
            || !(3..=32 * 1024 * 1024).contains(&size)
            || !digest(&v.dynamic_catalog.sha256)
        {
            return Err(fail(
                "V2 Setup identity differs. Reopen Launcher or obtain the latest Setup.",
            ));
        }
        drive_id(&s.download_url)?;
        v.catalog_id()?;
        if let Some(g) = grant {
            if g.setup_sha256 != outer || g.intent.catalog_sha256 != v.dynamic_catalog.sha256 {
                return Err(fail("V2 changed since authorization. Return to Launcher."));
            }
        }
        Ok(v)
    }
}
impl Feed {
    pub fn authenticate(&self) -> R<()> { self.source.authenticate() }
    pub fn catalog_id(&self) -> R<&str> { self.source.catalog_id() }
    pub fn parse(bytes: &[u8], outer: &str, size: u64, grant: Option<&Grant>) -> R<Self> {
        ReleaseSource::parse(bytes,outer,size,grant)?;
        let v: Self=serde_json::from_slice(bytes)?;
        if let Some(g)=grant {
            if g.intent.channel==Channel::Global {
                v.launcher.ensure(&v.launcher.version)?;
                if version(&v.launcher.version)?!=g.intent.version{return Err(fail("authorized Global version not available"))}
            } else {
            let name = match g.intent.channel {
                Channel::CbtTest => "cbt_test",
                Channel::Cbt1 => "cbt1",
                Channel::Stable => "stable",
                Channel::Beta => "beta",
                Channel::Obt => "obt",
                Channel::Global => unreachable!(),
            };
            let status: Status = serde_json::from_value(v.channels[name].clone())?;
            status.ensure(&status.version)?;
            if version(&status.version)? != g.intent.version {
                return Err(fail("authorized version not available"));
            }
            }
        }
        Ok(v)
    }
    #[cfg(test)]
    pub fn ensure_public_stable(&self, verified:&Verified)->R<()> {
        let b=verified.catalog.builds.get(&Channel::Stable).ok_or_else(||fail("Stable Build is not available yet"))?;
        let status:Status=serde_json::from_value(self.channels["stable"].clone()).map_err(|_|fail("Stable Build is not available yet"))?;
        status.ensure(&status.version)?;
        if version(&status.version)?!=b.artifact.version{return Err(fail("Stable version differs from signed release"))}
        Ok(())
    }
    pub fn verify(&self, bytes: &[u8]) -> R<Verified> { self.verify_with(bytes,KEY) }
    pub(crate) fn verify_with(&self, bytes: &[u8], key: &str) -> R<Verified> {
        let verified=self.source.verify_with(bytes,key)?;
        self.launcher.ensure(&verified.body.launcher.version)?;
        Ok(verified)
    }
}
impl ReleaseSource {
    pub fn catalog_id(&self) -> R<&str> {
        drive_id(&self.dynamic_catalog.download_url)
    }
    pub fn verify(&self, bytes: &[u8]) -> R<Verified> {
        self.verify_with(bytes, KEY)
    }
    pub(crate) fn verify_with(&self, bytes: &[u8], key: &str) -> R<Verified> {
        self.metadata(key)?;
        if bytes.len() > 65536 || sha(bytes) != self.dynamic_catalog.sha256 {
            return Err(fail("catalog SHA-256 mismatch"));
        }
        let signed: Envelope = serde_json::from_slice(bytes)?;
        let raw = decode(&signed.catalog_b64)?;
        let sig = decode(&signed.signature_b64)?;
        if !d::verify_signature(key, &domain(&raw), &sig) {
            return Err(fail("dynamic catalog signature invalid"));
        }
        let body: Body = serde_json::from_slice(&raw)?;
        if serde_json::to_vec(&serde_json::from_slice::<Value>(&raw)?)? != raw
            || body.schema_version != 1
            || body.product != "ShadowPlay NEXT"
            || body.builds.len() > 5
            || !digest(&body.runtime_fingerprint)
        {
            return Err(fail("noncanonical or invalid catalog"));
        }
        let setup = body.setup.artifact()?;
        if setup.sha256 != self.dynamic_setup.sha256
            || setup.size != self.dynamic_setup.size_bytes
            || body.setup.version != VERSION
        {
            return Err(fail("catalog is for another Setup"));
        }
        let launcher = body.launcher.checked("launcher")?;
        let runtime = body.runtime.checked("runtime")?;
        let global = body.global.verify(key)?;
        let gd = &global.desc;
        if gd.kind != "global"
            || gd.version != body.launcher.version
            || gd.runtime_sha256 != body.runtime_fingerprint
        {
            return Err(fail("global descriptor mismatch"));
        }
        check_base_identity(&gd.package_sha256, &gd.manifest_sha256, &launcher, &runtime)?;
        if gd.package_sha256 == split::RC100_ID {
            split::check_rc100_packages(&body.launcher, &body.runtime, &body.runtime_fingerprint)?;
        }
        let mut bases = BTreeSet::from([&gd.package_sha256]);
        for x in &body.previous_bases {
            if !digest(&x.package_sha256)
                || !digest(&x.manifest_sha256)
                || !bases.insert(&x.package_sha256)
            {
                return Err(fail("invalid signed predecessor"));
            }
            check_base_identity(
                &x.package_sha256,
                &x.manifest_sha256,
                &x.launcher.artifact()?,
                &x.runtime.artifact()?,
            )?;
        }
        let mut builds = BTreeMap::new();
        let mut descriptors = BTreeMap::new();
        let mut hashes = BTreeSet::from([launcher.sha256.clone(), runtime.sha256.clone()]);
        if hashes.len() != 2 {
            return Err(fail("role alias"));
        }
        for row in &body.builds {
            let p = &row.package;
            let channel = Channel::parse(&p.channel)?;
            if channel==Channel::Global{return Err(fail("Global cannot be a Build row"))}
            let artifact = p.checked("build")?;
            let min = version(
                p.required_launcher
                    .as_deref()
                    .ok_or("missing Launcher requirement")?,
            )?;
            let signed = row.descriptor.verify(key)?;
            let bd = &signed.desc;
            if min > launcher.version
                || p.runtime_sha256.as_ref() != Some(&runtime.sha256)
                || bd.kind != "build"
                || bd.version != p.version
                || bd.channel != p.channel
                || bd.package_sha256 != p.sha256
                || bd.base_sha256.as_ref() != Some(&gd.package_sha256)
                || bd.base_manifest_sha256.as_ref() != Some(&gd.manifest_sha256)
                || bd.runtime_sha256 != gd.runtime_sha256
                || !hashes.insert(p.sha256.clone())
                || builds.contains_key(&channel)
            {
                return Err(fail("duplicate or incompatible signed Build"));
            }
            builds.insert(
                channel,
                BuildArtifact {
                    channel,
                    artifact,
                    required_launcher: min,
                    runtime_sha256: runtime.sha256.clone(),
                },
            );
            descriptors.insert(channel, signed);
        }
        Ok(Verified {
            body,
            global,
            descriptors,
            catalog: Catalog {
                setup,
                launcher,
                runtime,
                builds,
            },
            digest: self.dynamic_catalog.sha256.clone(),
        })
    }
}
pub(crate) fn domain(raw: &[u8]) -> Vec<u8> {
    [b"Dynamic-Catalog-v1\0".as_slice(), raw].concat()
}
pub struct Verified {
    pub(crate) body: Body,
    pub(crate) global: VerifiedDescriptor,
    pub(crate) descriptors: BTreeMap<Channel, VerifiedDescriptor>,
    pub(crate) catalog: Catalog,
    pub(crate) digest: String,
}
