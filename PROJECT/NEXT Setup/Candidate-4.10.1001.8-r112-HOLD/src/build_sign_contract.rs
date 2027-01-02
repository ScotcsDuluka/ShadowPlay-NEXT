//! Build Sign v2. A verified descriptor is release metadata only.
//! The public pin comes from the Container, never from the installed envelope.
use super::{field, hex, json, verify_key, Digest, Sha256, Value};

const DOMAIN: &[u8] = b"ShadowPlay-NEXT-Build-Sign-v2\0";
const FIELDS: [&str; 13] = [
    "alg",
    "base_manifest_sha256",
    "base_sha256",
    "build",
    "channel",
    "kid",
    "kind",
    "manifest_sha256",
    "package_sha256",
    "product",
    "runtime_sha256",
    "schema",
    "version",
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Verified {
    channel: String,
    build: String,
    version: String,
    // Includes every signed commitment. A change invalidates the cached mode.
    descriptor_sha256: String,
}

impl Verified {
    pub(super) fn status(&self) -> Value {
        json!({"schema":2,"channel":self.channel,"build":self.build,"version":self.version})
    }

    // Keep the existing three-field identity DTO. Never send PROD/TEST to
    // an endpoint whose 'channel' actually means a legacy Build label.
    pub(super) fn legacy_status(&self) -> Value {
        let label = if self.build == "Stable" {
            "STABLE"
        } else {
            self.build.as_str()
        };
        json!({"state":"valid","channel":label,"release":self.version})
    }
}

pub(super) fn kid(pin: &str) -> Option<String> {
    if !hex(pin, 128) {
        return None;
    }
    let mut bytes = [0u8; 64];
    for (i, value) in bytes.iter_mut().enumerate() {
        *value = u8::from_str_radix(&pin[2 * i..2 * i + 2], 16).ok()?;
    }
    Some(format!("{:x}", Sha256::digest(bytes)))
}

pub(super) fn verify(raw: &[u8], sig: &[u8], pin: &str) -> Option<Verified> {
    if raw.is_empty() || raw.len() > 4096 || sig.len() != 64 {
        return None;
    }
    let mut message = DOMAIN.to_vec();
    message.extend_from_slice(raw);
    if !verify_key(pin, &message, sig) {
        return None;
    }

    let d: Value = serde_json::from_slice(raw).ok()?;
    if d.as_object()?.len() != FIELDS.len()
        || !FIELDS.iter().all(|k| d.get(*k).is_some())
        || serde_json::to_vec(&d).ok()?.as_slice() != raw
        || d["schema"].as_u64()? != 2
        || d["alg"] != "ES256"
        || d["kid"] != kid(pin)?
        || d["kind"] != "build"
        || d["product"] != "ShadowPlay NEXT"
    {
        return None;
    }
    let channel = field(&d, "channel")?;
    let build = field(&d, "build")?;
    let version = field(&d, "version")?;
    if !matches!(channel, "PROD" | "TEST")
        || !matches!(build, "Stable" | "OBT" | "CBT1" | "CBTTEST")
        || version.split('.').count() != 4
        || !version
            .split('.')
            .all(|p| p.parse::<u16>().is_ok_and(|n| n.to_string() == p))
    {
        return None;
    }
    for name in FIELDS.iter().filter(|k| k.ends_with("_sha256")) {
        if !hex(field(&d, name)?, 64) {
            return None;
        }
    }
    Some(Verified {
        channel: channel.into(),
        build: build.into(),
        version: version.into(),
        descriptor_sha256: format!("{:x}", Sha256::digest(raw)),
    })
}
