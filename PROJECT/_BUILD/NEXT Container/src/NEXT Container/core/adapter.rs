//! Catalog review and one-use approvals for the visual D3D11 pilot.
//! A name match is only discovery. The adapter must present the observed digest.
use super::ontology;
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    sync::{Mutex, OnceLock},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

const PILOT: &str = "Smash_Legends.exe";
const RENDER_API: &str = "d3d11";
const TTL: u64 = 300;
const MAX_SESSIONS: usize = 64;
type Reply = (u16, Value);

fn digest(s: &str) -> Option<String> {
    (s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit())).then(|| s.to_ascii_uppercase())
}

#[derive(Debug, PartialEq, Eq)]
struct Identity {
    game_id: String,
    display_name: String,
    /// One (sha256, size) pair per pinned build of this executable.
    all: Vec<(String, u64)>,
    version: String,
}
impl Identity {
    // The release's first approved pair; `all` lists every approved one.
    fn sha256(&self) -> &str {
        &self.all[0].0
    }
    fn size(&self) -> u64 {
        self.all[0].1
    }
    fn approves(&self, sha256: &str, size: Option<u64>) -> bool {
        self.all
            .iter()
            .any(|(hash, bytes)| hash == sha256 && size.is_none_or(|s| s == *bytes))
    }
}

// Every identity pinned for this executable in `entry`. A catalog may pin
// more than one build of the same executable; each is a (hash, size) pair
// and a hash is never paired with two sizes for one name.
fn pins(entry: &Value, name: &str) -> Result<Vec<(String, u64)>, &'static str> {
    let hashes = entry["sha256"]
        .as_array()
        .filter(|h| !h.is_empty())
        .ok_or("missing-pinned-sha256")?;
    if entry["identity"]["status"] != "pinned" {
        return Err("identity-not-pinned");
    }
    if !entry["renderApis"]
        .as_array()
        .is_some_and(|a| a.iter().any(|v| v == RENDER_API))
    {
        return Err("unsupported-render-route");
    }
    let mut found = Vec::new();
    for evidence in entry["identity"]["evidence"]
        .as_array()
        .into_iter()
        .flatten()
    {
        if !evidence["executableName"]
            .as_str()
            .is_some_and(|s| s.eq_ignore_ascii_case(name))
        {
            continue;
        }
        let Some(hash) = evidence["hash"].as_str().and_then(digest) else {
            continue;
        };
        let Some(size) = evidence["sizeBytes"].as_u64().filter(|s| *s > 0) else {
            continue;
        };
        if !hashes
            .iter()
            .any(|h| h.as_str().is_some_and(|s| s.eq_ignore_ascii_case(&hash)))
        {
            continue;
        }
        if found.iter().any(|(pinned, _)| *pinned == hash) {
            // One digest describes one file: refuse to guess its size.
            return Err("ambiguous-identity-evidence");
        }
        found.push((hash, size));
    }
    if found.is_empty() {
        Err("missing-identity-evidence")
    } else {
        Ok(found)
    }
}

fn evaluate(
    name: &str,
    entry: &Value,
    version: String,
    seed: Option<&Value>,
) -> Result<Identity, &'static str> {
    let catalog = pins(entry, name)?;
    if !name.eq_ignore_ascii_case(PILOT) {
        return Err("outside-pilot");
    }
    // A mutable discovery catalog can revoke a pinned build but cannot add a
    // new executable, digest or size to this release's approved pilot: only
    // identities present in both the catalog and the bundled seed pass.
    let original = seed.ok_or("untrusted-identity")?;
    if entry["gameId"] != original["gameId"] {
        return Err("untrusted-identity");
    }
    let approved = pins(original, name)?;
    let all: Vec<_> = catalog
        .into_iter()
        .filter(|pair| approved.contains(pair))
        .collect();
    if all.is_empty() {
        return Err("untrusted-identity");
    }
    Ok(Identity {
        game_id: entry["gameId"]
            .as_str()
            .ok_or("missing-game-id")?
            .to_owned(),
        display_name: entry["displayName"]
            .as_str()
            .ok_or("missing-name")?
            .to_owned(),
        all,
        version,
    })
}

fn review(name: &str) -> Result<Identity, &'static str> {
    let (entry, version, seed) =
        ontology::attach_entry(name).map_err(|error| match error.as_str() {
            "not-found" => "not-found",
            "invalid-executable-name" => "invalid-executable-name",
            _ => "catalog-unavailable",
        })?;
    evaluate(name, &entry, version, seed.as_ref())
}

fn unavailable() -> Reply {
    (503, json!({"error":"adapter-unavailable"}))
}

fn eligibility(name: &str) -> Reply {
    match review(name) {
        Ok(id) => (
            200,
            json!({"schemaVersion":1,"attachEligible":true,"attachmentAuthorized":false,
            "executableName":PILOT,"gameId":id.game_id,"displayName":id.display_name,"catalogVersion":id.version,
            "pinnedHashes":id.all.iter().map(|(hash,_)|hash.clone()).collect::<Vec<_>>(),"pinnedSizeBytes":id.size(),"renderApi":RENDER_API,"reasons":[]}),
        ),
        Err("catalog-unavailable") => unavailable(),
        Err(reason) => (
            200,
            json!({"schemaVersion":1,"attachEligible":false,"attachmentAuthorized":false,
            "pinnedHashes":[],"reasons":[reason]}),
        ),
    }
}

fn capability() -> Option<String> {
    #[link(name = "bcrypt")]
    extern "system" {
        fn BCryptGenRandom(alg: *mut std::ffi::c_void, buf: *mut u8, len: u32, flags: u32) -> i32;
    }
    let mut bytes = [0u8; 16];
    // BCRYPT_USE_SYSTEM_PREFERRED_RNG takes a null provider and a writable buffer.
    let status = unsafe {
        BCryptGenRandom(
            std::ptr::null_mut(),
            bytes.as_mut_ptr(),
            bytes.len() as u32,
            2,
        )
    };
    (status == 0).then(|| format!("{:032X}", u128::from_be_bytes(bytes)))
}

#[derive(Default)]
struct Sessions(HashMap<String, (Identity, Instant)>);

impl Sessions {
    fn prune(&mut self, now: Instant) {
        self.0.retain(|_, (_, deadline)| *deadline > now);
    }
    fn issue(&mut self, id: Identity, now: Instant) -> Option<String> {
        self.prune(now);
        if self.0.len() >= MAX_SESSIONS {
            return None;
        }
        let cap = capability()?;
        if self.0.contains_key(&cap) {
            return None;
        }
        self.0
            .insert(cap.clone(), (id, now + Duration::from_secs(TTL)));
        Some(cap)
    }
    fn take(&mut self, cap: &str, now: Instant) -> Option<Identity> {
        self.prune(now);
        self.0.remove(cap).map(|(id, _)| id)
    }
}

fn sessions() -> &'static Mutex<Sessions> {
    static STATE: OnceLock<Mutex<Sessions>> = OnceLock::new();
    STATE.get_or_init(Mutex::default)
}

fn refused(reason: &str) -> Reply {
    (
        200,
        json!({"schemaVersion":1,"authorized":false,"reason":reason}),
    )
}

fn begin(request: &Value) -> Reply {
    let (Some(name), Some(sha)) = (
        request["executableName"].as_str(),
        request["sha256"].as_str(),
    ) else {
        return (400, json!({"error":"executableName and sha256 required"}));
    };
    let Some(hash) = digest(sha) else {
        return refused("invalid-sha256");
    };
    let id = match review(name) {
        Ok(id) => id,
        Err("catalog-unavailable") => return unavailable(),
        Err(reason @ ("not-found" | "invalid-executable-name")) => return refused(reason),
        Err(_) => return refused("not-attach-eligible"),
    };
    if !id.approves(&hash, None) {
        return refused("sha256-not-pinned");
    }
    if request
        .get("catalogVersion")
        .is_some_and(|v| v != &id.version)
    {
        return refused("catalog-changed");
    }
    if request
        .get("sizeBytes")
        .and_then(Value::as_u64)
        .is_some_and(|size| !id.approves(&hash, Some(size)))
    {
        return refused("size-mismatch");
    }
    let Ok(unix) = SystemTime::now().duration_since(UNIX_EPOCH) else {
        return unavailable();
    };
    let mut grant = json!({"schemaVersion":1,"authorized":true,"gameId":id.game_id,
        "executableName":PILOT,"renderApi":RENDER_API,"catalogVersion":id.version,
        "ttlSeconds":TTL,"expiresAtEpoch":unix.as_secs()+TTL});
    let Ok(mut state) = sessions().lock() else {
        return unavailable();
    };
    let Some(cap) = state.issue(id, Instant::now()) else {
        return unavailable();
    };
    grant["capability"] = Value::String(cap);
    // The approved attach may start a hook transition for this exact process.
    // It is only a request: Hook mode still needs frames proven in-game.
    if let Some(game) = grant["gameId"].as_str() {
        let pid = request["pid"].as_u64().and_then(|pid| u32::try_from(pid).ok()).unwrap_or(0);
        super::render_mode::attach_authorized(game, pid);
    }
    (200, grant)
}

fn finish(request: &Value, consume: bool) -> Reply {
    let Some(cap) = request["capability"]
        .as_str()
        .filter(|s| s.len() == 32 && s.bytes().all(|b| b.is_ascii_hexdigit()))
    else {
        return (400, json!({"error":"invalid capability"}));
    };
    // Remove first, under the same lock for consume and cancel. Even a
    // mismatched redemption cannot be replayed with different parameters.
    let saved = match sessions().lock() {
        Ok(mut state) => state.take(cap, Instant::now()),
        Err(_) => return unavailable(),
    };
    if !consume {
        return (200, json!({"schemaVersion":1,"ended":saved.is_some()}));
    }
    let consumed = saved.is_some_and(|id| {
        request["executableName"]
            .as_str()
            .is_some_and(|n| n.eq_ignore_ascii_case(PILOT))
            && request["sha256"].as_str().and_then(digest).is_some_and(|h| id.approves(&h, None))
            && review(PILOT).is_ok_and(|current| current == id)
    });
    (200, json!({"schemaVersion":1,"consumed":consumed}))
}

pub(super) fn route(method: &str, path: &str, body: &[u8]) -> Option<Reply> {
    let endpoint = path.strip_prefix("/v1/adapter/")?;
    if body.len() > 4096 {
        return Some((413, json!({"error":"request-bounds"})));
    }
    let post = |handler: fn(&Value) -> Reply| match serde_json::from_slice::<Value>(body) {
        Ok(request) if request.is_object() => handler(&request),
        _ => (400, json!({"error":"invalid-json"})),
    };
    Some(match (method, endpoint) {
        // One query for the current pilot. No scanning unrelated processes
        // or sending a local process inventory to the Container.
        ("GET", "eligibility") => eligibility(PILOT),
        ("POST", "eligibility") => post(|v| match v["executableName"].as_str() {
            Some(name) => eligibility(name),
            None => (400, json!({"error":"executableName required"})),
        }),
        ("POST", "session/begin") => post(begin),
        ("POST", "session/consume") => post(|v| finish(v, true)),
        ("POST", "session/end") => post(|v| finish(v, false)),
        ("GET", "session") => match sessions().lock() {
            Ok(mut state) => {
                state.prune(Instant::now());
                (200, json!({"schemaVersion":1,"active":state.0.len()}))
            }
            Err(_) => unavailable(),
        },
        _ => (404, json!({"error":"not-found"})),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::api;

    const HASH: &str = "7ECFB87F36A857B77DE50C15DA2FDB77D91D2DA2AB33A722364B26FC43E5DF1C";

    fn post(path: &str, body: Value) -> Value {
        let (status, reply) = route(
            "POST",
            &format!("/v1/adapter/{path}"),
            body.to_string().as_bytes(),
        )
        .unwrap();
        assert_eq!(status, 200);
        reply
    }

    #[test]
    fn only_the_pinned_pilot_passes_all_bundled_names() {
        let catalog: Value = serde_json::from_slice(include_bytes!(
            "../../Resources/ApplicationOntology/application-ontology-catalog.json"
        ))
        .unwrap();
        let mut allowed = Vec::new();
        for entry in catalog["entries"].as_array().unwrap() {
            for name in entry["executableNames"].as_array().unwrap() {
                let result = post("eligibility", json!({"executableName":name}));
                assert_eq!(result["attachmentAuthorized"], false);
                if result["attachEligible"] == true {
                    allowed.push(name.as_str().unwrap());
                } else {
                    assert!(!result["reasons"].as_array().unwrap().is_empty());
                    assert_eq!(
                        post(
                            "session/begin",
                            json!({"executableName":name,"sha256":HASH})
                        )["authorized"],
                        false
                    );
                }
            }
        }
        assert_eq!(allowed, [PILOT]);
        let result = eligibility("SMASH_LEGENDS.EXE").1;
        assert_eq!(result["gameId"], "5minlab.smash-legends");
        assert_eq!(result["pinnedHashes"], json!([HASH]));
        assert_eq!(result["pinnedSizeBytes"], 666624);
        assert_eq!(result["renderApi"], "d3d11");
        assert_eq!(
            result,
            route("GET", "/v1/adapter/eligibility", b"").unwrap().1
        );
        assert_eq!(eligibility("unknown.exe").1["reasons"][0], "not-found");
        for invalid in [
            "",
            r"C:\game\Smash_Legends.exe",
            "../Smash_Legends.exe",
            "Smash_Legends",
        ] {
            assert_eq!(
                eligibility(invalid).1["reasons"][0],
                "invalid-executable-name"
            );
        }
    }

    #[test]
    fn evidence_is_bound_to_one_executable_and_the_bundled_pin() {
        let (original, version, _) = ontology::attach_entry(PILOT).unwrap();
        let rejected = |entry: Value| {
            assert!(evaluate(PILOT, &entry, version.clone(), Some(&original)).is_err());
        };
        for (field, value) in [
            ("hash", json!("B".repeat(64))),
            ("executableName", json!("other.exe")),
            ("sizeBytes", json!(0)),
            ("sizeBytes", json!(88)),
        ] {
            let mut entry = original.clone();
            entry["identity"]["evidence"][0][field] = value;
            rejected(entry);
        }
        let mut entry = original.clone();
        entry["identity"]["status"] = json!("unknown");
        rejected(entry);
        let mut entry = original.clone();
        entry["renderApis"] = json!(["d3d12"]);
        rejected(entry);
        let mut entry = original.clone();
        entry["sha256"] = json!(["A".repeat(64)]);
        entry["identity"]["evidence"][0]["hash"] = json!("A".repeat(64));
        rejected(entry);
        let mut entry = original.clone();
        entry["identity"]["evidence"][0]["executableName"] = json!("other.exe");
        assert_eq!(
            evaluate("other.exe", &entry, version, Some(&entry)).unwrap_err(),
            "outside-pilot"
        );
    }

    #[test]
    fn catalog_may_pin_more_builds_than_this_release_approves() {
        let (original, version, _) = ontology::attach_entry(PILOT).unwrap();
        let newer = "B".repeat(64);
        let mut entry = original.clone();
        entry["sha256"] = json!([original["sha256"][0], newer]);
        entry["identity"]["evidence"] = json!([
            original["identity"]["evidence"][0],
            {"hash":newer,"executableName":PILOT,"sizeBytes":700000}
        ]);
        // The catalog pins a second build; this release still approves only its bundled one.
        let release = evaluate(PILOT, &entry, version.clone(), Some(&original)).unwrap();
        assert_eq!(release.all, vec![(HASH.to_owned(), 666624)]);
        assert!(!release.approves(&newer, None));
        // A release built with both pins approves each exact pair only.
        let both = evaluate(PILOT, &entry, version, Some(&entry)).unwrap();
        assert!(both.approves(&newer, Some(700000)));
        assert!(!both.approves(&newer, Some(666624)));
        // One digest still describes exactly one file.
        let mut clash = entry.clone();
        clash["identity"]["evidence"] = json!([
            original["identity"]["evidence"][0],
            {"hash":HASH,"executableName":PILOT,"sizeBytes":700000}
        ]);
        assert_eq!(
            evaluate(PILOT, &clash, "1.2.11".into(), Some(&original)).unwrap_err(),
            "ambiguous-identity-evidence"
        );
    }

    #[test]
    fn session_contract_rejects_bad_claims_and_replay() {
        let request = json!({"executableName":PILOT, "sha256":HASH.to_ascii_lowercase()});
        for (field, value, reason) in [
            ("sha256", json!("bad"), "invalid-sha256"),
            ("sha256", json!("A".repeat(64)), "sha256-not-pinned"),
            ("sizeBytes", json!(1), "size-mismatch"),
            ("catalogVersion", json!("0.0.1"), "catalog-changed"),
        ] {
            let mut bad = request.clone();
            bad[field] = value;
            let refused = post("session/begin", bad);
            assert_eq!(refused["authorized"], false);
            assert_eq!(refused["reason"], reason);
            assert!(refused.get("capability").is_none());
        }
        let grant = post("session/begin", request.clone());
        assert_eq!(grant["authorized"], true);
        assert_eq!(grant["ttlSeconds"], TTL);
        let claim = json!({"capability":grant["capability"],"executableName":PILOT,"sha256":HASH});
        assert_eq!(post("session/consume", claim.clone())["consumed"], true);
        assert_eq!(post("session/consume", claim.clone())["consumed"], false);
        assert_eq!(post("session/end", claim)["ended"], false);
        let other = post("session/begin", request);
        let mut wrong =
            json!({"capability":other["capability"],"executableName":"wrong.exe","sha256":HASH});
        assert_eq!(post("session/consume", wrong.clone())["consumed"], false);
        wrong["executableName"] = json!(PILOT);
        assert_eq!(post("session/consume", wrong)["consumed"], false);
    }

    #[test]
    fn monotonic_expiry_at_deadline_and_capacity() {
        let mut state = Sessions::default();
        let now = Instant::now();
        let first = state.issue(review(PILOT).unwrap(), now).unwrap();
        for _ in 1..MAX_SESSIONS {
            state.issue(review(PILOT).unwrap(), now).unwrap();
        }
        assert!(state.issue(review(PILOT).unwrap(), now).is_none());
        let deadline = now + Duration::from_secs(TTL);
        state.prune(deadline - Duration::from_millis(1));
        assert_eq!(state.0.len(), MAX_SESSIONS);
        assert!(state.take(&first, deadline).is_none());
        assert!(state.0.is_empty());
    }

    #[test]
    fn malformed_and_oversize_requests_do_not_escape_the_adapter_route() {
        assert_eq!(
            route("POST", "/v1/adapter/eligibility", b"no").unwrap().0,
            400
        );
        assert_eq!(
            route("POST", "/v1/adapter/session/begin", b"{}").unwrap().0,
            400
        );
        assert_eq!(
            route("POST", "/v1/adapter/session/end", b"{}").unwrap().0,
            400
        );
        assert_eq!(
            route("POST", "/v1/adapter/session/consume", &[0u8; 4097])
                .unwrap()
                .0,
            413
        );
        assert_eq!(route("GET", "/v1/adapter/other", b"").unwrap().0, 404);
        assert!(route("GET", "/v1/ontology/status", b"").is_none());
        let mut request = api::Request {
            method: "POST".into(),
            path: "/v1/adapter/session/begin".into(),
            headers: Default::default(),
            body: Vec::new(),
        };
        request.headers.push(("host".into(), "127.0.0.1".into()));
        assert_eq!(api::validate("POST", &request).unwrap_err().0, 415);
        request
            .headers
            .push(("content-type".into(), "application/json".into()));
        assert!(api::validate("POST", &request).is_ok());
        request
            .headers
            .push(("origin".into(), "http://localhost".into()));
        assert_eq!(api::validate("POST", &request).unwrap_err().0, 403);
    }

    #[test]
    fn concurrent_consumers_get_exactly_one_success() {
        let cap = post(
            "session/begin",
            json!({"executableName":PILOT,"sha256":HASH}),
        )["capability"]
            .clone();
        let request = json!({"capability":cap,"executableName":PILOT,"sha256":HASH});
        let barrier = std::sync::Barrier::new(2);
        std::thread::scope(|scope| {
            let consume = || {
                barrier.wait();
                post("session/consume", request.clone())["consumed"] == true
            };
            let other = scope.spawn(consume);
            assert_ne!(consume(), other.join().unwrap());
        });
    }

    // Run separately, with NEXT_ATTACH_TEST_DLL pointing at the built AttachBroker.Tests.dll.
    // Exercise the actual wire parser, validation, routing and response serializer
    // on an ephemeral port without starting any account, capture or overlay service.
    #[test]
    #[ignore = "requires the managed AttachBroker.Tests assembly"]
    fn managed_broker_http_contract() {
        use std::sync::atomic::{AtomicBool, Ordering};
        let dll = std::env::var_os("NEXT_ATTACH_TEST_DLL").expect("set NEXT_ATTACH_TEST_DLL");
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let port = listener.local_addr().unwrap().port();
        let done = AtomicBool::new(false);
        std::thread::scope(|scope| {
            let server = scope.spawn(|| {
                let mods = AtomicBool::new(true);
                while !done.load(Ordering::Acquire) {
                    let mut stream = match listener.accept() {
                        Ok((stream, _)) => stream,
                        Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                            api::wait_for_request(&listener);
                            continue;
                        }
                        Err(e) => panic!("{e}"),
                    };
                    api::configure_request_stream(&stream).unwrap();
                    let req = api::read_request(&mut stream).unwrap().unwrap();
                    assert!(req.path.starts_with("/v1/adapter/"));
                    api::validate(&req.method, &req).unwrap();
                    let (status, body) =
                        api::route(&req.method, &req.path, &req.body, &mods).unwrap();
                    api::answer(&mut stream, status, &body);
                }
            });
            // Capture the managed run so a contract failure shows its reason.
            let result = std::process::Command::new("dotnet")
                .arg(dll)
                .arg("--container-port")
                .arg(port.to_string())
                .output();
            done.store(true, Ordering::Release);
            server.join().unwrap();
            let result = result.expect("start dotnet");
            assert!(
                result.status.success(),
                "managed AttachBroker.Tests failed:\n{}",
                String::from_utf8_lossy(&result.stderr)
            );
        });
        assert_eq!(
            route("GET", "/v1/adapter/session", b"").unwrap().1["active"],
            0
        );
    }
}
