//! Setup writer for the next Build identity. No entitlement or ticket conversion.
//! Global proofs and legacy transactions remain exclusively v1.
//! Never install this identity with a channel-only grant.
use super::{fail, final_root_identity, random_id, seal, Envelope, Path, R, Engine, URL_SAFE_NO_PAD};
use crate::identity_descriptor::verify_message;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

// Exact verifier copied from the reviewed Container candidate; keep byte parity.
#[path="build_sign_contract.rs"]
mod contract;
fn field<'a>(v: &'a Value, name: &str) -> Option<&'a str> { v.get(name)?.as_str() }
fn hex(v: &str, n: usize) -> bool {
    v.len() == n && v.bytes().all(|b| b.is_ascii_digit() || matches!(b, b'a'..=b'f'))
}
fn verify_key(pin: &str, message: &[u8], sig: &[u8]) -> bool {
    verify_message(pin, message, sig)
}

pub(crate) fn encode(root: &Path, raw: &[u8], sig: &[u8], pin: &str) -> R<Vec<u8>> {
    contract::verify(raw, sig, pin).ok_or("Build Sign v2 signature or descriptor invalid")?;
    let env = Envelope {
        schema: 2, descriptor_b64: URL_SAFE_NO_PAD.encode(raw),
        signature_b64: URL_SAFE_NO_PAD.encode(sig),
        root: final_root_identity(root)?, install_id: random_id()?,
    };
    let clear = serde_json::to_vec(&serde_json::to_value(&env)?)?;
    let cipher = seal(&clear)?;
    if cipher.len() > 65536 || super::unseal(&cipher)? != env {
        return Err(fail("Sealed Build Sign v2 failed readback"));
    }
    Ok(cipher)
}

// Only the verified dynamic transaction selects v2. Legacy entry points stay v1.
pub(crate) fn prepare_v2(root: &Path, raw: &[u8], sig: &[u8]) -> R<Vec<u8>> {
    encode(root, raw, sig, crate::dynamic_catalog::KEY)
}

/// Projection for the existing receipt validators. The original signed bytes
/// (including PROD / TEST) are retained for grant binding and sealing.
pub(crate) fn verify(raw: &[u8], sig: &[u8], key: &str) -> R<crate::identity_descriptor::Descriptor> {
    let verified = contract::verify(raw, sig, key).ok_or("Invalid Build Sign v2")?;
    let mut value: Value = serde_json::from_slice(raw)?;
    let object = value.as_object_mut().ok_or("Expected Build Sign object")?;
    for k in ["alg", "kid", "build"] { object.remove(k); }
    object.insert("channel".to_owned(), verified.legacy_status()["channel"].clone());
    Ok(serde_json::from_value(value)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "requires the frozen public verification vectors only"]
    fn p0_v2_interop() -> R<()> {
        let dir = std::path::PathBuf::from(std::env::var_os("ASTRA_P0").unwrap());
        let root = dir.join("Uninstalled");
        let v:Value = serde_json::from_slice(&std::fs::read(dir.join("qa/vectors.json"))?)?;
        let pin = v["xy"].as_str().unwrap();
        assert_ne!(pin, crate::dynamic_catalog::KEY);
        let mut passed = (0,0);
        for row in v["tests"].as_array().unwrap() {
            let raw = URL_SAFE_NO_PAD.decode(row["raw"].as_str().unwrap())?;
            let sig = URL_SAFE_NO_PAD.decode(row["sig"].as_str().unwrap())?;
            assert!(prepare_v2(&root, &raw, &sig).is_err());
            assert!(crate::identity_descriptor::verify_detached(&raw,&sig,pin).is_err());
            assert!(super::super::encode_for_root(&root,&raw,&sig).is_err());
            let result = encode(&root,&raw,&sig,pin);
            if row["valid"] == true {
                let cipher = result?;
                let env = super::super::unseal(&cipher)?;
                assert_eq!(env.schema, 2);
                assert!(hex(&env.install_id,32));
                assert_eq!(env.root, final_root_identity(&root)?);
                assert_eq!(URL_SAFE_NO_PAD.decode(env.descriptor_b64)?, raw);
                assert_eq!(URL_SAFE_NO_PAD.decode(env.signature_b64)?, sig);
                let identity=contract::verify(&raw,&sig,pin).unwrap();
                assert_ne!(identity.status()["channel"],identity.legacy_status()["channel"]);
                let mut broken=cipher;
                broken[20]^=1;
                assert!(super::super::unseal(&broken).is_err());
                passed.0+=1;
            } else {
                assert!(result.is_err(), "invalid fixture accepted: {}", row["name"]);
                passed.1+=1;
            }
        }
        println!("Container shared verifier + DPAPI, approved fixtures {}, rejected {}, release pin rejected all fixture keys",passed.0,passed.1);
        assert_eq!(passed,(8,22));
        Ok(())
    }
}
