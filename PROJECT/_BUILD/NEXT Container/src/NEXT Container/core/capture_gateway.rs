//! Per-user Capture gateway. The executable/channel is derived from the fixed
//! installation layout; request IDs survive forwarding. No automatic Start, no replay.
use next_capture::ipc::GatewayClient;
use serde_json::{json, Value};
use std::{
    env,
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Arc,
    },
    thread,
    time::{Duration, Instant},
};

#[derive(Clone)]
pub(super) struct Gateway {
    client: GatewayClient,
    mutation_allowed: bool,
    // Only populated in the opt-in smoke build, for the exact DEV owner
    // started by the validation runner. Never supplied by an HTTP client.
    dev_runtime: Option<String>,
    dev_desktop: bool,
    product: bool,
}
static REQUEST: AtomicU64 = AtomicU64::new(0);
fn id() -> String {
    format!(
        "container-{}-{}",
        std::process::id(),
        REQUEST.fetch_add(1, Ordering::Relaxed)
    )
}
fn unknown(code: &str) -> (u16, Value) {
    (
        if code == "timeout" { 504 } else { 503 },
        json!({"ok":false,"recordingKnown":false,"recordingState":"Unknown","error":{"code":code}}),
    )
}
impl Gateway {
    pub fn fixed() -> Option<Self> {
        let exe = env::current_exe().ok()?;
        let module = exe.parent()?;
        if !module
            .file_name()
            .is_some_and(|n| n.eq_ignore_ascii_case("NEXT Container"))
            || !exe
                .file_name()
                .is_some_and(|n| n.eq_ignore_ascii_case("NEXT Container User.exe"))
        {
            return None;
        }
        let root = module.parent()?;
        Self::new(
            root.join("NEXT Capture").join("NEXT Capture.exe"),
            env::var_os("SHADOWPLAY_NEXT_DATA").is_some(),
        )
        .ok()
    }
    fn new(expected: PathBuf, sandbox: bool) -> Result<Self, &'static str> {
        let dev_desktop = cfg!(feature = "dev-manual") && !sandbox
            && expected.ends_with("Build-DEV/NEXT Capture/NEXT Capture.exe");
        let dev_runtime = if cfg!(feature = "dev-synthetic-smoke")
            && !sandbox && expected.ends_with("Build-DEV/NEXT Capture/NEXT Capture.exe")
        {
            env::var("NEXT_CAPTURE_DEV_SMOKE_RUNTIME").ok()
                .filter(|id| id.len() == 32 && id.bytes().all(|b| b.is_ascii_hexdigit()))
        } else {
            None
        };
        let product = !sandbox && next_capture::product_lane::installed_product(&expected);
        let client = GatewayClient::new(expected)?;
        // Only a sandbox TEST runtime currently advertises a validated command
        // adapter. Real source recording remains disabled until separately wired.
        let mutation_allowed = cfg!(test) && sandbox && client.channel() == "TEST";
        Ok(Self {
            client,
            mutation_allowed,
            dev_runtime,
            dev_desktop,
            product,
        })
    }
    fn matches_dev_owner(&self, s: &Value) -> bool {
        (self.dev_desktop || cfg!(feature = "dev-synthetic-smoke"))
            && self.client.channel() == "DEV"
            && (if self.dev_desktop {
                s["devManualVideo"] == true && s["runtimeId"].as_str().is_some_and(|v| !v.is_empty())
            } else {self.dev_runtime.as_deref().is_some_and(|id| s["runtimeId"] == id)})
            && s["channel"] == "DEV" && s["engineId"] == "duluka"
            && (s["encoder"] == "nvenc" || (self.dev_desktop && s["encoder"] == "qsv")) && s["configRevision"] == (if self.dev_desktop { 2 } else { 1 })
    }
    fn dev_command(&self, command: &str, args: &Value, s: &Value) -> bool {
        if !self.matches_dev_owner(s) { return false; }
        match command {
            "Start" => s["recordingState"] == "Idle" && s["canStart"] == true
                && args["runtimeId"] == s["runtimeId"] && args["expectedConfigRevision"] == s["configRevision"]
                && args["expectedRevision"] == s["revision"] && args["kind"] == "ManualRecording",
            "UpdateConfig" if self.dev_desktop => {
                let settings=&args["settings"];let video=&settings["desktopTest"]["video"];
                s["recordingState"]=="Idle" && s["activeJob"].is_null() && s["canStart"]==true
                    && args.as_object().is_some_and(|a|a.len()==3) && args["runtimeId"]==s["runtimeId"] && args["expectedConfigRevision"]==s["configRevision"]
                    && settings["engineId"]=="duluka" && settings["encoder"]==s["encoder"] && settings["profile"]=="h264"
                    && settings["source"]=="Desktop" && settings["outputFolder"]=="Desktop"
                    && ({let a=&video["audio"];
                        video.as_object().is_some_and(|v|v.len()==5)&&video["captureCursor"].is_boolean()
                        &&a.as_object().is_some_and(|v|v.len()==6)&&settings["microphone"]==a["micEnabled"]&&a["micEnabled"].is_boolean()
                        &&a["systemVolume"].as_u64().is_some_and(|n|n<=100)&&a["micVolume"].as_u64().is_some_and(|n|n<=100)
                        &&a["micBoostDb"].as_u64().is_some_and(|n|n<=30)&&matches!(a["tracks"].as_str(),Some("Single"|"Separate"))
                        &&(a["micEndpointId"].is_null()&&a["micEnabled"]==false||a["micEndpointId"].as_str().is_some_and(|id|!id.is_empty()&&id.len()<=512&&!id.chars().any(char::is_control)))
                    })
                    && video["revision"].as_u64().is_some_and(|r|r>1&&r<(1u64<<53))
                    && video["fps"].as_u64().is_some_and(|n|(30..=120).contains(&n))
                    && video["bitrateMbps"].as_u64().is_some_and(|n|(1..=120).contains(&n))
                // The Capture owner separately compares every non-video field and exact video revision.
            },
            "Stop" => s["activeJob"]["source"] == (if self.dev_desktop { "Desktop" } else { "Synthetic" })
                && s["activeJob"]["jobId"].is_string() && args["jobId"] == s["activeJob"]["jobId"],
            _ => false,
        }
    }
    fn product_command(&self, command:&str,args:&Value,s:&Value,allowed:bool)->bool{
        self.product && self.client.channel()=="Product" && product_command(command,args,s,allowed)
    }
    fn snapshot(&self) -> Result<Value, &'static str> {
        let r = self.client.call(&id(), "Status", json!({}))?;
        if r["status"] != "Ok" {
            return Err("snapshot_unavailable");
        }
        let mut data = r["data"].clone();
        if !data.is_object() {
            return Err("invalid_response");
        }
        let known = data["recordingState"] != "Unknown";
        data["recordingKnown"] = json!(known);
        data["commandReady"] = json!((self.mutation_allowed || self.matches_dev_owner(&data)) && data["canStart"] == true);
        Ok(data)
    }
    pub fn route(
        &self,
        method: &str,
        path: &str,
        body: &[u8],
        native: bool,
    ) -> Option<(u16, Value)> {
        self.route_with_permit(method,path,body,native,None)
    }
    pub fn route_with_permit(&self,method:&str,path:&str,body:&[u8],native:bool,permit:Option<&crate::core::build_gate::Permit>)->Option<(u16,Value)>{
        let authorized=||permit.is_some_and(|p|!p.dev()&&p.allowed());
        if method == "GET" && path == "/v1/capture/status" {
            return Some(
                self.snapshot()
                    .map(|mut data| {if self.product {data["commandReady"]=json!(authorized()&&data["productManualVideo"]==true&&data["canStart"]==true);}else if !cfg!(test){data["commandReady"]=json!(false);} (200,json!({"ok":true,"snapshot":data}))})
                    .unwrap_or_else(unknown),
            );
        }
        if method == "GET" && path == "/v1/capture/capabilities" {
            return Some(
                self.client
                    .call(&id(), "GetCapabilities", json!({}))
                    .map(|r| (200, r))
                    .unwrap_or_else(unknown),
            );
        }
        if method != "POST" || path != "/v1/capture/request" {
            return None;
        }
        if !native {
            return Some((
                403,
                json!({"ok":false,"error":{"code":"native_client_required"}}),
            ));
        }
        if body.len() > 8192 {
            return Some((400, json!({"ok":false,"error":{"code":"invalid_request"}})));
        }
        let Ok(root) = serde_json::from_slice::<Value>(body) else {
            return Some((400, json!({"ok":false,"error":{"code":"invalid_request"}})));
        };
        let Some(obj) = root.as_object() else {
            return Some((400, json!({"ok":false,"error":{"code":"invalid_request"}})));
        };
        if obj.len() != 3 {
            return Some((400, json!({"ok":false,"error":{"code":"invalid_request"}})));
        }
        let (Some(request_id), Some(command), Some(args)) = (
            root["requestId"].as_str(),
            root["command"].as_str(),
            root.get("body"),
        ) else {
            return Some((400, json!({"ok":false,"error":{"code":"invalid_request"}})));
        };
        if !matches!(
            command,
            "Status"
                | "GetCapabilities"
                | "GetConfig"
                | "PreviewPlan"
                | "GetResult"
                | "ListGalleryReceipts"
                | "GetGalleryReceipt"
                | "Start"
                | "Stop"
                | "UpdateConfig"
        ) || !args.is_object()
        {
            return Some((400, json!({"ok":false,"error":{"code":"invalid_request"}})));
        }
        // Runtime admission is independent of feature switches, even if this
        // gateway is reached without the outer Container HTTP policy.
        if !cfg!(test) && matches!(command,"Start"|"UpdateConfig"|"ListGalleryReceipts"|"GetGalleryReceipt")
            && !(self.product&&authorized()){
            return Some((403,json!({"ok":false,"error":{"code":"build_access_denied"}})));
        }
        // A pre-existing DEV job from an older runtime may drain safely. This
        // never starts or changes a job; the fixed owner and exact job ID still
        // validate the command, even in a release built without DEV features.
        if !cfg!(test)&&!self.product&&command=="Stop" {
            if self.client.channel()!="DEV"||!self.snapshot().is_ok_and(|s|drain_existing_dev(args,&s)){
                return Some((403,json!({"ok":false,"error":{"code":"capture_not_enabled"}})));
            }
            return Some(self.client.call(request_id,command,args.clone()).map(|r|(200,r)).unwrap_or_else(unknown));
        }
        // Receipt data includes an owned local path. It is limited to the
        // same isolated TEST owner lane and native callers as verified capture.
        if matches!(command, "ListGalleryReceipts" | "GetGalleryReceipt") && !self.mutation_allowed && !(self.product&&authorized()) {
            return Some((403, json!({"ok":false,"error":{"code":"gallery_receipt_not_enabled"}})));
        }
        if matches!(command, "Start" | "Stop" | "UpdateConfig") && !self.mutation_allowed
            && !((self.dev_desktop || self.dev_runtime.is_some())
                && self.snapshot().is_ok_and(|s| self.dev_command(command, args, &s)))
            && !(self.product&&self.snapshot().is_ok_and(|s|self.product_command(command,args,&s,authorized())))
        {
            return Some((
                403,
                json!({"ok":false,"error":{"code":"capture_not_enabled"}}),
            ));
        }
        if self.product && matches!(command,"Start"|"UpdateConfig"|"ListGalleryReceipts"|"GetGalleryReceipt") && !authorized(){
            return Some((403,json!({"ok":false,"error":{"code":"build_access_denied"}})));
        }
        Some(
            self.client
                .call(request_id, command, args.clone())
                .map(|r| (200, r))
                .unwrap_or_else(unknown),
        )
    }
}
pub(super) fn route_fixed(
    method: &str,
    path: &str,
    body: &[u8],
    native: bool,
    permit:&crate::core::build_gate::Permit,
) -> Option<(u16, Value)> {
    if !matches!(
        path,
        "/v1/capture/status" | "/v1/capture/capabilities" | "/v1/capture/request"
    ) {
        return None;
    }
    let Some(gw) = Gateway::fixed() else {
        return Some(unknown("capture_unavailable"));
    };
    gw.route_with_permit(method, path, body, native,Some(permit))
}
fn drain_existing_dev(args:&Value,s:&Value)->bool{
    s["channel"]=="DEV"&&s["engineId"]=="duluka"&&s["runtimeId"].as_str().is_some_and(|v|!v.is_empty())
        &&matches!(s["activeJob"]["source"].as_str(),Some("Desktop"|"Synthetic"))
        &&s["activeJob"]["jobId"].as_str().is_some_and(|id|!id.is_empty()&&args["jobId"].as_str()==Some(id))
}
#[test]fn old_dev_only_exact_active_job_drains(){
    let s=json!({"channel":"DEV","engineId":"duluka","runtimeId":"r","activeJob":{"source":"Desktop","jobId":"j"}});
    assert!(drain_existing_dev(&json!({"jobId":"j"}),&s));
    assert!(!drain_existing_dev(&json!({"jobId":"other"}),&s));
    let mut bad=s.clone();bad["activeJob"]=Value::Null;assert!(!drain_existing_dev(&json!({"jobId":"j"}),&bad));
}
fn product_command(command:&str,args:&Value,s:&Value,allowed:bool)->bool{
    if s["channel"]!="Product" || s["runtimeId"].as_str().is_none_or(|s|s.is_empty()){return false}
    match command {
        "Start"=>allowed && s["productManualVideo"]==true && s["recordingState"]=="Idle" && s["canStart"]==true
            && args["runtimeId"]==s["runtimeId"] && args["expectedRevision"]==s["revision"]
            && args["expectedConfigRevision"]==s["configRevision"] && args["kind"]=="ManualRecording",
        "UpdateConfig"=>allowed && s["recordingState"]=="Idle"&&s["activeJob"].is_null()
            && args["runtimeId"]==s["runtimeId"] && args["expectedConfigRevision"]==s["configRevision"]
            && args["settings"]["source"]=="Desktop" && args["settings"]["systemAudio"]==false
            && args["settings"]["microphone"]==false && args["settings"]["desktopTest"].is_object(),
        // Permit exact already-owned active job to drain on entitlement expiry.
        "Stop"=>s["activeJob"]["jobId"].is_string()&&args["jobId"]==s["activeJob"]["jobId"],
        _=>false
    }
}
#[test]fn product_admission_needs_signed_gate_and_exact_owner(){
    let s=json!({"channel":"Product","runtimeId":"r","revision":3,"configRevision":2,"recordingState":"Idle","productManualVideo":true,"canStart":true});
    let args=json!({"runtimeId":"r","expectedRevision":3,"expectedConfigRevision":2,"kind":"ManualRecording"});
    assert!(!product_command("Start",&args,&s,false));
    assert!(product_command("Start",&args,&s,true));
    let mut dev=s.clone();dev["channel"]="DEV".into();assert!(!product_command("Start",&args,&dev,true));
    let mut wrong=s.clone();wrong["runtimeId"]="other".into();assert!(!product_command("Start",&args,&wrong,true));
    let mut live=s.clone();live["activeJob"]=json!({"jobId":"recording"});assert!(product_command("Stop",&json!({"jobId":"recording"}),&live,false));
    assert!(!product_command("Stop",&json!({"jobId":"unrelated"}),&live,false));
}
// Refresh the authoritative snapshot even when its revision is unchanged.
// Repairs missed events after UI/Backend reattachment without replaying commands.
const SNAPSHOT_HEARTBEAT: Duration = Duration::from_secs(5);
fn heartbeat_due(last_success: Option<Instant>, now: Instant) -> bool {
    last_success.is_none_or(|last| now.saturating_duration_since(last) >= SNAPSHOT_HEARTBEAT)
}

pub(super) struct Watch {
    stop: Arc<AtomicBool>,
    task: Option<thread::JoinHandle<()>>,
}
impl Watch {
    pub fn start(publish: super::EventPublisher,permit:crate::core::build_gate::Permit) -> Option<Self> {
        Self::start_gateway_with_permit(Gateway::fixed()?, publish,Some(permit))
    }

    #[cfg(test)]
    fn start_gateway(gw: Gateway, publish: super::EventPublisher) -> Option<Self> {
        Self::start_gateway_with_permit(gw,publish,None)
    }
    fn start_gateway_with_permit(gw:Gateway,publish:super::EventPublisher,permit:Option<crate::core::build_gate::Permit>)->Option<Self>{
        let stop = Arc::new(AtomicBool::new(false));
        let halt = stop.clone();
        let task=thread::Builder::new().name("capture-snapshot-watch".into()).spawn(move||{
            let mut previous=None;let mut unavailable=false;let mut last_publish=None;
            while !halt.load(Ordering::Acquire){
                let mut busy=false;let refresh=heartbeat_due(last_publish,Instant::now());
                match gw.snapshot(){
                    Ok(mut data)=>{
                        if gw.product {data["commandReady"]=json!(permit.as_ref().is_some_and(|p|!p.dev()&&p.allowed())&&data["productManualVideo"]==true&&data["canStart"]==true);}
                        busy=data["recordingState"]!="Idle";
                        let stamp=(data["runtimeId"].clone(),data["revision"].clone());
                        if refresh||unavailable||previous.as_ref()!=Some(&stamp){
                            let payload=json!({"events":[{"name":"/Duluka/v1/CaptureSnapshot","data":data}]});
                            if publish(payload).is_ok(){previous=Some(stamp);unavailable=false;last_publish=Some(Instant::now());}
                        }
                    }
                    Err(_)=>{
                        if refresh||!unavailable{
                            let payload=json!({"events":[{"name":"/Duluka/v1/CaptureSnapshot","data":{"recordingKnown":false,"recordingState":"Unknown","commandReady":false}}]});
                            if publish(payload).is_ok(){unavailable=true;previous=None;last_publish=Some(Instant::now());}
                        }
                    }
                }
                thread::park_timeout(if busy || gw.mutation_allowed || gw.dev_desktop || gw.dev_runtime.is_some() {Duration::from_millis(250)}else{Duration::from_secs(2)});
            }
        }).ok()?;
        Some(Self {
            stop,
            task: Some(task),
        })
    }
}
impl Drop for Watch {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(t) = self.task.take() {
            t.thread().unpark();
            let _ = t.join();
        }
    }
}
#[cfg(test)]
mod tests {
    #[test]
    fn unchanged_capture_snapshot_is_republished_after_heartbeat() {
        let now = Instant::now();
        assert!(heartbeat_due(None, now));
        assert!(!heartbeat_due(Some(now), now + Duration::from_secs(4)));
        assert!(heartbeat_due(Some(now), now + SNAPSHOT_HEARTBEAT));
        assert!(heartbeat_due(Some(now), now + Duration::from_secs(12)));
    }
    use super::*;
    #[cfg(feature = "dev-synthetic-smoke")]
    #[test]
    fn dev_smoke_only_matches_one_runtime_and_its_current_synthetic_job() {
        let root = std::env::temp_dir().join("Build-DEV");
        let mut gw = Gateway::new(root.join("NEXT Capture/NEXT Capture.exe"), false).unwrap();
        let mut s = json!({"runtimeId":"one","channel":"DEV","engineId":"duluka","encoder":"nvenc",
            "revision":2,"configRevision":1,"recordingState":"Idle","canStart":true});
        let args = json!({"runtimeId":"one","expectedRevision":2,"expectedConfigRevision":1,"kind":"ManualRecording"});
        gw.dev_desktop = false;
        gw.dev_runtime = None;
        assert!(!gw.dev_command("Start",&args,&s));
        gw.dev_runtime = Some("one".into());
        assert!(gw.dev_command("Start",&args,&s));
        for cmd in ["UpdateConfig","GetGalleryReceipt","ListGalleryReceipts","Stop"] {
            assert!(!gw.dev_command(cmd,&args,&s));
        }
        for (k,v) in [("runtimeId",json!("two")),("channel",json!("Product")),("canStart",json!(false)),("revision",json!(3))] {
            let mut changed = s.clone();
            changed[k] = v;
            assert!(!gw.dev_command("Start",&args,&changed));
        }
        s["recordingState"] = json!("Recording");
        s["activeJob"] = json!({"jobId":"J","source":"Synthetic"});
        assert!(gw.dev_command("Stop",&json!({"jobId":"J"}),&s));
        assert!(!gw.dev_command("Stop",&json!({"jobId":"other"}),&s));
        s["activeJob"]["source"] = json!("Desktop");
        assert!(!gw.dev_command("Stop",&json!({"jobId":"J"}),&s));
    }
    #[cfg(feature = "dev-manual")]
    #[test]
    fn dev_desktop_runtime_is_bound_to_revision_source_and_job() {
        let path = std::env::temp_dir().join("Build-DEV/NEXT Capture/NEXT Capture.exe");
        let mut gw = Gateway::new(path,false).unwrap();
        gw.dev_desktop = true;
        gw.dev_runtime = Some("one".into());
        let mut s = json!({"runtimeId":"one","channel":"DEV","engineId":"duluka","encoder":"nvenc",
            "devManualVideo":true,"revision":3,"configRevision":2,"recordingState":"Idle","canStart":true});
        let a = json!({"runtimeId":"one","expectedRevision":3,"expectedConfigRevision":2,"kind":"ManualRecording"});
        assert!(gw.dev_command("Start",&a,&s));
        assert!(!gw.dev_command("UpdateConfig",&a,&s));
        let video_args=json!({"runtimeId":"one","expectedConfigRevision":2,"settings":{"engineId":"duluka","encoder":"nvenc","profile":"h264","source":"Desktop","microphone":false,"outputFolder":"Desktop","desktopTest":{"video":{"revision":2,"fps":75,"bitrateMbps":40,"captureCursor":true,"audio":{"systemVolume":100,"micEnabled":false,"micEndpointId":null,"micVolume":100,"micBoostDb":0,"tracks":"Single"}}}}});
        assert!(gw.dev_command("UpdateConfig",&video_args,&s));
        let mut intel=s.clone();
        intel["encoder"]=json!("qsv");
        assert!(gw.dev_command("Start",&a,&intel));
        assert!(!gw.dev_command("UpdateConfig",&video_args,&intel));
        let mut intel_args=video_args.clone();
        intel_args["settings"]["encoder"]=json!("qsv");
        assert!(gw.dev_command("UpdateConfig",&intel_args,&intel));
        assert!(!gw.dev_command("UpdateConfig",&intel_args,&s));
        intel["encoder"]=json!("software");
        assert!(!gw.dev_command("Start",&a,&intel));
        let mut old=video_args.clone();old["settings"]["desktopTest"]["video"].as_object_mut().unwrap().remove("audio");assert!(!gw.dev_command("UpdateConfig",&old,&s));
        let mut invalid=video_args.clone();invalid["settings"]["desktopTest"]["video"]["audio"]["micBoostDb"]=json!(31);assert!(!gw.dev_command("UpdateConfig",&invalid,&s));
        let mut mic=video_args.clone();mic["settings"]["microphone"]=json!(true);mic["settings"]["desktopTest"]["video"]["audio"]["micEnabled"]=json!(true);assert!(!gw.dev_command("UpdateConfig",&mic,&s));mic["settings"]["desktopTest"]["video"]["audio"]["micEndpointId"]=json!("fixture-device");assert!(gw.dev_command("UpdateConfig",&mic,&s));
        for (key,bad) in [("fps",json!(121)),("bitrateMbps",json!(0)),("revision",json!(1))] {
            let mut invalid=video_args.clone();invalid["settings"]["desktopTest"]["video"][key]=bad;
            assert!(!gw.dev_command("UpdateConfig",&invalid,&s));
        }
        s["activeJob"] = json!({"jobId":"J","source":"Desktop"});
        s["recordingState"] = json!("Recording");
        let stop = json!({"jobId":"J"});
        assert!(!gw.dev_command("UpdateConfig",&video_args,&s));
        assert!(gw.dev_command("Stop",&stop,&s));
        assert!(!gw.dev_command("Stop",&json!({"jobId":"old"}),&s));
        s["activeJob"]["source"] = json!("Synthetic");
        assert!(!gw.dev_command("Stop",&stop,&s));
        s["devManualVideo"] = json!(false);
        assert!(!gw.matches_dev_owner(&s));
    }
    #[test]
    fn absent_gateway_is_unknown_never_idle() {
        let root = std::env::temp_dir().join("NEXT-capture-absent-TEST");
        let gw = Gateway::new(root.join("NEXT Capture/NEXT Capture.exe"), true).unwrap();
        let (status, body) = gw.route("GET", "/v1/capture/status", b"", true).unwrap();
        assert_eq!(status, 503);
        assert_eq!(body["recordingKnown"], false);
    }
    #[test]
    fn rejects_web_and_mutation_outside_test() {
        let root = std::env::temp_dir().join("NEXT-capture-unavailable-DEV");
        let gw = Gateway::new(root.join("NEXT Capture/NEXT Capture.exe"), true).unwrap();
        let body = br#"{"requestId":"x","command":"Start","body":{}}"#;
        assert_eq!(
            gw.route("POST", "/v1/capture/request", body, false)
                .unwrap()
                .0,
            403
        );
        assert_eq!(
            gw.route("POST", "/v1/capture/request", body, true)
                .unwrap()
                .1["error"]["code"],
            "capture_not_enabled"
        );
        assert!(gw
            .route("POST", "/v1/capture/screenshot", b"", true)
            .is_none());
    }
    // Exercise the actual Watch task, not a simulated snapshot reducer. The
    // disposable owner never receives Start, so no source or media is acquired.
    #[test]
    #[ignore = "requires isolated TEST package; no recording"]
    fn gateway_watcher_unknown_retry_and_owner_recovery() {
        use std::{
            fs,
            io::{BufRead, BufReader},
            process::{Command, Stdio},
            sync::mpsc,
        };
        struct Child(std::process::Child);
        impl Drop for Child {
            fn drop(&mut self) {
                let _ = self.0.kill();
                let _ = self.0.wait();
            }
        }
        let root = PathBuf::from(env::var_os("NEXT_P14_PACKAGE").expect("absolute TEST package"));
        assert!(root.is_absolute());
        let exe = root.join("NEXT Capture/NEXT Capture.exe");
        let gw = Gateway::new(exe.clone(), true).unwrap();
        assert!(gw.mutation_allowed);
        // A missing owner must never look Idle, even during initial startup.
        assert!(gw.snapshot().is_err());
        let (tx, rx) = mpsc::channel();
        let attempts = Arc::new(AtomicU64::new(0));
        let counter = attempts.clone();
        let _watch = Watch::start_gateway(
            gw.clone(),
            Arc::new(move |event| {
                if counter.fetch_add(1, Ordering::Relaxed) == 0 {
                    return Err(std::io::Error::other("fixture delivery failed"));
                }
                tx.send(event).map_err(std::io::Error::other)
            }),
        )
        .unwrap();
        let receive = || {
            let event = rx.recv_timeout(Duration::from_secs(8)).unwrap();
            assert_eq!(event["events"][0]["name"], "/Duluka/v1/CaptureSnapshot");
            event["events"][0]["data"].clone()
        };
        let unknown = |value: Value| {
            assert_eq!(value["recordingState"], "Unknown");
            assert_eq!(value["recordingKnown"], false);
            assert_eq!(value["commandReady"], false);
        };
        unknown(receive());
        assert!(attempts.load(Ordering::Relaxed) >= 2);
        assert!(rx.recv_timeout(Duration::from_millis(700)).is_err());
        let spawn_owner = |phase: &str| {
            let data = root.parent().unwrap().join(format!(
                "watch-{}-{}-{}",
                std::process::id(),
                REQUEST.fetch_add(1, Ordering::Relaxed),
                phase
            ));
            fs::create_dir(&data).unwrap();
            let mut owner = Child(
                Command::new(&exe)
                    .arg("--synthetic-engine")
                    .env("SHADOWPLAY_NEXT_DATA", &data)
                    .stdout(Stdio::piped())
                    .spawn()
                    .unwrap(),
            );
            let mut ready = String::new();
            BufReader::new(owner.0.stdout.take().unwrap())
                .read_line(&mut ready)
                .unwrap();
            let state: Value = serde_json::from_str(&ready).unwrap();
            assert_eq!(state["canStart"], true);
            (owner, state["runtimeId"].clone())
        };
        let known_idle = |value: Value, runtime: &Value| {
            assert_eq!(&value["runtimeId"], runtime);
            assert_eq!(value["recordingKnown"], true);
            assert_eq!(value["recordingState"], "Idle");
            assert_eq!(value["commandReady"], true);
            assert!(value["activeJob"].is_null());
        };
        let (mut owner, first) = spawn_owner("one");
        known_idle(receive(), &first);
        assert!(rx.recv_timeout(Duration::from_millis(700)).is_err());
        owner.0.kill().unwrap();
        assert!(owner.0.wait().is_ok());
        unknown(receive());
        assert!(rx.recv_timeout(Duration::from_millis(700)).is_err());
        let (_reopened, second) = spawn_owner("two");
        assert_ne!(first, second);
        known_idle(receive(), &second);
        println!("P14 Watch initial Unknown, retry, Idle, OwnerLost Unknown, new runtime Idle; no Start");
    }

    #[test]
    #[ignore = "requires isolated TEST package and actual NVENC synthetic worker"]
    fn gateway_real_synthetic_process_and_duplicate_receipts() {
        use std::{
            fs,
            io::{BufRead, BufReader},
            process::{Command, Stdio},
            time::Instant,
        };
        struct Child(std::process::Child);
        impl Drop for Child {
            fn drop(&mut self) {
                let _ = self.0.kill();
                let _ = self.0.wait();
            }
        }
        let root = PathBuf::from(env::var_os("NEXT_P14_PACKAGE").expect("absolute TEST package"));
        let exe = root.join("NEXT Capture/NEXT Capture.exe");
        let data = root.parent().unwrap().join(format!(
            "data-{}-{}",
            std::process::id(),
            REQUEST.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&data).unwrap();
        let mut owner = Child(
            Command::new(&exe)
                .arg("--synthetic-engine")
                .env("SHADOWPLAY_NEXT_DATA", &data)
                .stdout(Stdio::piped())
                .spawn()
                .unwrap(),
        );
        let mut ready = String::new();
        BufReader::new(owner.0.stdout.take().unwrap())
            .read_line(&mut ready)
            .unwrap();
        let initial: Value = serde_json::from_str(&ready).unwrap();
        assert_eq!(initial["canStart"], true);
        // Restart only the Container gateway test host. Capture and Worker stay alive.
        let host = root.join("NEXT Container/NEXT Container User.exe");
        fs::copy(env::current_exe().unwrap(), &host).unwrap();
        for phase in ["start", "resume"] {
            let mut child = Child(
                Command::new(&host)
                    .args([
                        "--exact",
                        "core::api::capture_gateway::tests::restart_host",
                        "--ignored",
                        "--nocapture",
                    ])
                    .env("SHADOWPLAY_NEXT_DATA", &data)
                    .env("NEXT_P14_PHASE", phase)
                    .env("NEXT_P14_RUNTIME", initial["runtimeId"].as_str().unwrap())
                    .spawn()
                    .unwrap(),
            );
            let until = Instant::now() + Duration::from_secs(20);
            loop {
                if let Some(status) = child.0.try_wait().unwrap() {
                    assert!(status.success());
                    break;
                }
                assert!(Instant::now() < until, "gateway host timeout");
                thread::sleep(Duration::from_millis(10));
            }
            assert!(data.join(phase).is_file(), "host did not run");
            assert!(owner.0.try_wait().unwrap().is_none());
        }
    }
    // Driven by NEXT Capture/tests/p15/bridge.cjs. The test binary is staged in
    // a disposable -TEST layout. No user-chain startup or installed listeners.
    #[test]
    #[ignore = "P15 synthetic bridge child only"]
    fn p15_gateway_host() {
        use std::io::{self, Write};
        use std::net::{SocketAddr, TcpListener};
        let Ok(port) = env::var("NEXT_P15_BACKEND_PORT") else { return };
        let backend = SocketAddr::from(([127, 0, 0, 1], port.parse::<u16>().unwrap()));
        assert_ne!(backend.port(), 0);
        assert_ne!(backend.port(), 59015);
        let gateway = Gateway::fixed().unwrap();
        assert!(gateway.mutation_allowed);
        let initial = gateway.snapshot().unwrap();
        assert_eq!(initial["runtimeId"], env::var("NEXT_P15_RUNTIME").unwrap());
        let read_only=env::var("NEXT_P17_RECEIPT_ONLY").as_deref()==Ok("1");
        assert_eq!(initial["commandReady"], !read_only);
        if read_only { assert_eq!(initial["recordingState"],"Idle"); assert!(initial["activeJob"].is_null()); }
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let data = PathBuf::from(env::var_os("SHADOWPLAY_NEXT_DATA").unwrap()).join(if read_only {format!("p17-receipt-api-{}",std::process::id())} else {"p15-api".into()});
        std::fs::create_dir(&data).unwrap();
        let _api = super::super::ControlApi::start(
            listener,
            Arc::new(|line| eprintln!("ControlApi: {line}")),
            Arc::new(move |v| super::super::post_overlay_events(backend, v)),
            data.join("obs.json"),
        ).unwrap();
        println!("P15_GATEWAY={port}");
        io::stdout().flush().unwrap();
        io::stdin().read_line(&mut String::new()).unwrap();
    }

    #[test]
    #[ignore = "child of isolated P14 restart test only"]
    fn restart_host() {
        use std::{
            fs,
            io::{Read, Write},
            net::{Shutdown, TcpListener, TcpStream},
            sync::mpsc,
            time::Instant,
        };
        let Ok(phase) = env::var("NEXT_P14_PHASE") else {
            return;
        };
        let data = PathBuf::from(env::var_os("SHADOWPLAY_NEXT_DATA").unwrap());
        let runtime = env::var("NEXT_P14_RUNTIME").unwrap();
        let gw = Gateway::fixed().unwrap();
        assert!(gw.mutation_allowed);

        // Both TCP endpoints are ephemeral. The backend receiver is a fixture,
        // but the Container listener, request parser, router and event sender
        // are the actual production ControlApi/Watch/post_overlay_events.
        let backend = TcpListener::bind("127.0.0.1:0").unwrap();
        let backend_addr = backend.local_addr().unwrap();
        backend.set_nonblocking(true).unwrap();
        let (tx, rx) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let halt = stop.clone();
        struct Receiver {
            stop: Arc<AtomicBool>,
            join: Option<thread::JoinHandle<()>>,
        }
        impl Drop for Receiver {
            fn drop(&mut self) {
                self.stop.store(true, Ordering::Release);
                if let Some(join) = self.join.take() {
                    let _ = join.join();
                }
            }
        }
        let _receiver = Receiver {
            stop,
            join: Some(thread::spawn(move || {
                while !halt.load(Ordering::Acquire) {
                    match backend.accept() {
                        Ok((mut stream, _)) => {
                            stream.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
                            stream.set_write_timeout(Some(Duration::from_secs(3))).unwrap();
                            let request = super::super::read_request(&mut stream).unwrap().unwrap();
                            assert_eq!(request.method, "POST");
                            assert_eq!(request.path, "/Backend/v.1.0/ContainerEvents");
                            assert_eq!(request.header("host"), Some("127.0.0.1:59015"));
                            let value: Value = serde_json::from_slice(&request.body).unwrap();
                            stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").unwrap();
                            if value["events"][0]["name"] == "/Duluka/v1/CaptureSnapshot" {
                                let _ = tx.send(value);
                            }
                        }
                        Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                            thread::sleep(Duration::from_millis(5));
                        }
                        Err(e) => panic!("fixture backend: {e}"),
                    }
                }
            })),
        };
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let api_data = data.join(format!("http-{phase}"));
        fs::create_dir(&api_data).unwrap();
        // Empty, private directory means account/OBS are disabled by default.
        let _api = super::super::ControlApi::start(
            listener,
            Arc::new(|message| eprintln!("fixture ControlApi: {message}")),
            Arc::new(move |v| super::super::post_overlay_events(backend_addr, v)),
            api_data.join("obs.json"),
        ).unwrap();
        let http = |method: &str, path: &str, body: &[u8], extra: &str| {
            let mut stream = TcpStream::connect(address).unwrap();
            stream.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
            stream.set_write_timeout(Some(Duration::from_secs(5))).unwrap();
            write!(stream, "{method} {path} HTTP/1.1\r\nHost: {address}\r\n{extra}Content-Length: {}\r\n\r\n", body.len()).unwrap();
            stream.write_all(body).unwrap();
            stream.shutdown(Shutdown::Write).unwrap();
            let mut result = String::new();
            stream.read_to_string(&mut result).unwrap();
            let (header, body) = result.split_once("\r\n\r\n").unwrap();
            let code = header.split_whitespace().nth(1).unwrap().parse::<u16>().unwrap();
            (code, serde_json::from_str::<Value>(body).unwrap())
        };
        let get = |path| http("GET", path, b"", "");
        let post = |body: &[u8]| http(
            "POST", "/v1/capture/request", body, "Content-Type: application/json\r\n"
        );
        let receive = || {
            let msg = rx.recv_timeout(Duration::from_secs(5)).unwrap();
            assert_eq!(msg["events"][0]["name"], "/Duluka/v1/CaptureSnapshot");
            let snapshot = msg["events"][0]["data"].clone();
            assert_eq!(snapshot["runtimeId"], runtime);
            assert_eq!(snapshot["recordingKnown"], true);
            snapshot
        };
        if phase == "start" {
            assert_eq!(receive()["recordingState"], "Idle");
            let (code, status) = get("/v1/capture/status");
            assert_eq!(code, 200);
            assert_eq!(status["snapshot"]["runtimeId"], runtime);
            assert_eq!(status["snapshot"]["commandReady"], true);
            let (code, capabilities) = get("/v1/capture/capabilities");
            assert_eq!(code, 200);
            assert_eq!(capabilities["status"], "Ok");
            let request = json!({"requestId":"gateway-start-1","command":"Start","body":{"runtimeId":status["snapshot"]["runtimeId"],"expectedRevision":status["snapshot"]["revision"],"expectedConfigRevision":status["snapshot"]["configRevision"],"kind":"ManualRecording"}});
            let bytes = serde_json::to_vec(&request).unwrap();
            let (code, denied) = http("POST", "/v1/capture/request", &bytes,
                "Content-Type: application/json\r\nOrigin: http://localhost\r\nSec-Fetch-Site: same-origin\r\n");
            assert_eq!(code, 403);
            assert_eq!(denied["error"]["code"], "native_client_required");
            assert_eq!(http("POST", "/v1/capture/request", &bytes, "Content-Type: text/plain\r\n").0, 415);
            assert_eq!(http("POST", "/v1/capture/request", &bytes, "Content-Type: application/json\r\nOrigin: https://example.invalid\r\n").0, 403);
            assert_eq!(post(b"{").0, 400);
            let (code, unchanged) = get("/v1/capture/status");
            assert_eq!(code, 200);
            assert_eq!(unchanged["snapshot"]["recordingState"], "Idle");
            assert_eq!(unchanged["snapshot"]["revision"], status["snapshot"]["revision"]);
            let (code, accepted) = post(&bytes);
            assert_eq!(code, 200);
            assert_eq!(accepted["status"], "Accepted", "{accepted}");
            let job = accepted["data"]["jobId"].as_str().unwrap().to_owned();
            let (code, repeat) = post(&bytes);
            assert_eq!(code, 200);
            assert_eq!(repeat["data"]["jobId"], job);
            println!("P14 HTTP: loopback status/capabilities, native Start receipt, browser/type/JSON denial");
            let deadline = Instant::now() + Duration::from_secs(18);
            let sid;
            loop {
                assert!(Instant::now() < deadline, "gateway timeout");
                let state = receive();
                if state["recordingState"] == "Recording" {
                    sid = state["activeJob"]["sessionId"].as_str().unwrap().to_owned();
                    break;
                }
                thread::sleep(Duration::from_millis(60));
            }
            fs::write(
                data.join("start"),
                json!({"job":job,"session":sid,"pid":std::process::id()}).to_string(),
            )
            .unwrap();
            return;
        }
        assert_eq!(phase, "resume");
        let prev: Value = serde_json::from_slice(&fs::read(data.join("start")).unwrap()).unwrap();
        let job = prev["job"].as_str().unwrap();
        let sid = prev["session"].as_str().unwrap();
        let current = receive();
        assert_eq!(current["recordingState"], "Recording", "{current}");
        assert_eq!(current["activeJob"]["jobId"], job);
        assert_eq!(current["activeJob"]["sessionId"], sid);
        assert_eq!(current["commandReady"], false);
        assert_eq!(gw.snapshot().unwrap()["activeJob"]["jobId"], job);
        println!(
            "Gateway restart {} -> {} runtime={runtime}",
            prev["pid"],
            std::process::id()
        );
        let deadline = Instant::now() + Duration::from_secs(18);
        let stop = json!({"requestId":"gateway-stop-1","command":"Stop","body":{"jobId":job}});
        let stop_bytes = serde_json::to_vec(&stop).unwrap();
        let (code, stopped) = post(&stop_bytes);
        assert_eq!(code, 200);
        assert_eq!(stopped["status"], "Accepted");
        let lookup =
            json!({"requestId":"gateway-result-1","command":"GetResult","body":{"jobId":job}});
        let lookup = serde_json::to_vec(&lookup).unwrap();
        loop {
            assert!(Instant::now() < deadline, "result timeout");
            let (code, r) = post(&lookup);
            assert_eq!(code, 200);
            if r["status"] == "Ok" {
                assert_eq!(r["data"]["sessionId"], sid);
                assert_eq!(r["data"]["outcome"], "Saved");
                assert_eq!(r["data"]["verification"]["level"], "FullDecode");
                assert_eq!(r["data"]["verification"]["passed"], true);
                assert!(r["data"]["verification"]["decodedFrames"].as_u64().unwrap() < 60);
                loop {
                    assert!(Instant::now() < deadline);
                    let event = receive();
                    if event["recordingState"] == "Idle" {
                        assert_eq!(event["lastResultJobId"], job);
                        assert!(event["activeJob"].is_null());
                        break;
                    }
                }
                let (code, final_state) = get("/v1/capture/status");
                assert_eq!(code, 200);
                assert_eq!(final_state["snapshot"]["lastResultJobId"], job);
                assert_eq!(final_state["snapshot"]["recordingState"], "Idle");
                let list = serde_json::to_vec(&json!({"requestId":"p16-list","command":"ListGalleryReceipts","body":{}})).unwrap();
                let (code, keys) = post(&list);
                assert_eq!(code, 200);
                assert_eq!(keys["status"], "Ok");
                assert!(keys["data"]["receipts"].as_array().unwrap().iter().any(|k|
                    k["runtimeId"]==runtime && k["jobId"]==job && k["sessionId"]==sid && k.get("path").is_none()));
                let receipt = serde_json::to_vec(&json!({"requestId":"p16-receipt","command":"GetGalleryReceipt","body":{"runtimeId":runtime,"jobId":job,"sessionId":sid}})).unwrap();
                assert_eq!(http("POST", "/v1/capture/request", &receipt, "Content-Type: application/json\r\nOrigin: https://example.invalid\r\n").0,403);
                let (code, got) = post(&receipt);
                assert_eq!(code,200);
                assert_eq!(got["status"], "Ok");
                assert_eq!(got["data"]["result"],r["data"]);
                assert_eq!(got["data"]["jobId"],job);
                assert!(got["data"]["mediaIdentity"]["sizeBytes"].as_u64().unwrap()>0);
                fs::write(data.join("gallery-receipt"), got.to_string()).unwrap();
                fs::write(data.join("resume"), r.to_string()).unwrap();
                println!(
                    "P14 Gateway HTTP + ContainerEvents job={} session={} decoded={}",
                    job, sid, r["data"]["verification"]["decodedFrames"]
                );
                break;
            }
            assert_eq!(r["status"], "Pending");
            thread::sleep(Duration::from_millis(60));
        }
    }
}
