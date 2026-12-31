//! Local UI-only transform for the pinned NVIDIA Angular bundle.
//! The raw vendor file remains immutable. No capture support claims are made by
//! this module; only the exact, reviewed presentation bytes are transformed.

use serde_json::Value;
use sha2::{Digest, Sha256};
use std::io;

pub const VENDOR_FILE: &str = "main.497d57969ef1c036.js";
pub const REPLAY_FILE: &str = "832.bd2a3a59d362eb64.js";
pub const NGX_FILE: &str = "177.51c6c837ebd192b5.js";
pub const PERF_FILE: &str = "137.b12ae6cf932a6e38.js";
const EDITS: &str = include_str!("../../Backend/src/Module/NativeUI/native-overlay-edits.json");

fn invalid(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.into())
}

fn field<'a>(value: &'a Value, name: &str) -> io::Result<&'a str> {
    value[name]
        .as_str()
        .ok_or_else(|| invalid(format!("native UI manifest missing {name}")))
}

fn digest(contents: &[u8]) -> String {
    format!("{:x}", Sha256::digest(contents))
}

pub fn transform(contents: &[u8]) -> io::Result<Vec<u8>> {
    transform_named(VENDOR_FILE, contents)
}

pub fn transform_named(filename: &str, contents: &[u8]) -> io::Result<Vec<u8>> {
    let root: Value =
        serde_json::from_str(EDITS).map_err(|_| invalid("invalid native UI manifest"))?;
    let manifest = if field(&root, "vendorFile")? == filename {
        &root
    } else {
        root["additionalBundles"]
            .as_array()
            .and_then(|bundles| {
                bundles
                    .iter()
                    .find(|bundle| bundle["vendorFile"] == filename)
            })
            .ok_or_else(|| invalid("native UI manifest filename mismatch"))?
    };
    if digest(contents) != field(manifest, "inputSha256")? {
        return Err(invalid(
            "unsupported vendor bundle SHA-256; native UI transform refused",
        ));
    }
    let mut source =
        String::from_utf8(contents.to_vec()).map_err(|_| invalid("vendor bundle is not UTF-8"))?;
    let edits = manifest["edits"]
        .as_array()
        .filter(|values| !values.is_empty())
        .ok_or_else(|| invalid("native UI manifest has no edits"))?;
    for edit in edits {
        let label = field(edit, "label")?;
        let anchor = field(edit, "anchor")?;
        let replacement = field(edit, "replacement")?;
        if anchor.is_empty() {
            return Err(invalid(format!("empty native UI anchor: {label}")));
        }
        let mut matches = source.match_indices(anchor);
        let first = matches
            .next()
            .map(|(index, _)| index)
            .ok_or_else(|| invalid(format!("missing native UI anchor: {label}")))?;
        if matches.next().is_some() {
            return Err(invalid(format!("ambiguous native UI anchor: {label}")));
        }
        source.replace_range(first..first + anchor.len(), replacement);
    }
    let output = source.into_bytes();
    if digest(&output) != field(manifest, "outputSha256")? {
        return Err(invalid("native UI transformed output SHA-256 mismatch"));
    }
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn unknown_vendor_bundle_is_rejected() {
        assert_eq!(
            transform(b"not the pinned bundle").unwrap_err().kind(),
            io::ErrorKind::InvalidData
        );
    }

    #[test]
    fn replay_panel_keeps_native_route_but_not_fake_provider_state() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        let raw = std::fs::read(root.join("Frontend/osc").join(REPLAY_FILE)).unwrap();
        let patched = transform_named(REPLAY_FILE, &raw).unwrap();
        let body = String::from_utf8(patched).unwrap();
        assert!(body.contains("onVideoCapureClicked"));
        assert!(body.contains("nativeUiPreview"));
        assert!(body.contains("mainMenu.NotAvailable"));
        assert!(transform_named(REPLAY_FILE, b"wrong").is_err());
        assert_eq!(
            digest(&raw),
            digest(&std::fs::read(root.join("Frontend/osc").join(REPLAY_FILE)).unwrap())
        );
    }

    #[test]
    fn native_deep_routes_keep_pinned_chunks_and_fail_closed() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        for filename in [NGX_FILE, PERF_FILE] {
            let raw = std::fs::read(root.join("Frontend/osc").join(filename)).unwrap();
            let patched = transform_named(filename, &raw).unwrap();
            let text = String::from_utf8(patched).unwrap();
            assert!(text.contains("nextUiOnly"));
            assert!(text.contains("mainMenu.NotAvailable"));
            assert!(transform_named(filename, b"wrong").is_err());
        }
    }
    #[test]
    fn native_fps_and_preview_transform_match_the_reviewed_output() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        let raw = std::fs::read(root.join("Frontend/osc").join(VENDOR_FILE)).unwrap();
        let manifest: Value = serde_json::from_str(EDITS).unwrap();
        let original_hash = digest(&raw);
        let patched = transform(&raw).unwrap();
        assert_ne!(raw, patched);
        assert_eq!(digest(&patched), field(&manifest, "outputSha256").unwrap());
        let text = String::from_utf8(patched).unwrap();
        for marker in [
            "Desktop FPS render",
            "Hook FPS render",
            "QUERY_OSC_GET_HOOK_FPS",
            "QUERY_OSC_SET_HOOK_FPS",
            "nv-hig-slider",
            "Rt.onOverlayFpsChange(value)",
            "QUERY_OSC_GET_FPS",
            "QUERY_OSC_SET_FPS",
            "nativeUiPreview",
            "mainMenu.NotAvailable",
            "gfnInfo:!1",
            "gfnMicrophone:!1",
        ] {
            assert!(text.contains(marker), "missing transformed marker {marker}");
        }
        assert_eq!(
            digest(&std::fs::read(root.join("Frontend/osc").join(VENDOR_FILE)).unwrap()),
            original_hash
        );
    }
}
