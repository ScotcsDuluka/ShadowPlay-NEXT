//! Original OSC Record controls -> authenticated Backend -> per-user Container
//! Gateway. No simulated recording state, no retry after unknown completion.
use super::{control_token_matches, send_json, Request, SharedState};
use serde_json::{json, Value};
use std::{
    io::{self, Read, Write},
    net::{SocketAddr, TcpStream},
    sync::atomic::{AtomicU64, Ordering},
    time::Duration,
};
#[cfg(test)]
pub(super) static TEST_GATEWAY: std::sync::OnceLock<SocketAddr> = std::sync::OnceLock::new();

static IDS: AtomicU64 = AtomicU64::new(0);
fn request_id() -> String {
    format!(
        "osc-{}-{}",
        std::process::id(),
        IDS.fetch_add(1, Ordering::Relaxed)
    )
}
pub(crate) fn http(method: &str, path: &str, body: Value) -> Result<Value, &'static str> {
    let addr: SocketAddr = "127.0.0.1:59012"
        .parse()
        .map_err(|_| "gateway_unavailable")?;
    #[cfg(test)]
    let addr = TEST_GATEWAY.get().copied().unwrap_or(addr);
    let timeout = Duration::from_millis(2500);
    let mut stream =
        TcpStream::connect_timeout(&addr, timeout).map_err(|_| "gateway_unavailable")?;
    stream
        .set_read_timeout(Some(timeout))
        .map_err(|_| "gateway_unavailable")?;
    stream
        .set_write_timeout(Some(timeout))
        .map_err(|_| "gateway_unavailable")?;
    stream.set_nodelay(true).map_err(|_|"gateway_unavailable")?;
    let bytes = if method == "GET" {
        vec![]
    } else {
        serde_json::to_vec(&body).map_err(|_| "invalid_request")?
    };
    write!(stream,"{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:59012\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",bytes.len()).map_err(|_|"gateway_unavailable")?;
    stream
        .write_all(&bytes)
        .map_err(|_| "gateway_unavailable")?;
    let mut response = vec![];
    stream
        .take(if path=="/v1/gpu/profiles" {8*1024*1024} else {70 * 1024})
        .read_to_end(&mut response)
        .map_err(|_| "gateway_timeout")?;
    let split = response
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .ok_or("invalid_response")?;
    let header = std::str::from_utf8(&response[..split]).map_err(|_| "invalid_response")?;
    let code = header
        .lines()
        .next()
        .and_then(|l| l.split_whitespace().nth(1))
        .ok_or("invalid_response")?;
    if code != "200" {
        return Err("gateway_unavailable");
    }
    serde_json::from_slice(&response[split + 4..]).map_err(|_| "invalid_response")
}
type Transport = fn(&str, &str, Value) -> Result<Value, &'static str>;
fn snapshot(t: Transport) -> Result<Value, &'static str> {
    let r = t("GET", "/v1/capture/status", Value::Null)?;
    let s = r["snapshot"].clone();
    if r["ok"] != true || !s.is_object() {
        return Err("capture_unknown");
    }
    Ok(s)
}
fn known(s: &Value) -> bool {
    s["recordingKnown"] == true && s["recordingState"] != "Unknown"
}
fn active(s: &Value) -> bool {
    known(s) && s["activeJob"].is_object()
}
fn fail(code: &str) -> (u16, Value) {
    (503, json!({"error":code,"recordingKnown":false}))
}
fn mutation(t: Transport, s: Value, desired: Option<bool>) -> (u16, Value) {
    if !known(&s) {
        return fail("capture_unknown");
    }
    let state = s["recordingState"].as_str().unwrap_or("Unknown");
    let enable = desired.unwrap_or(!active(&s));
    let command;
    let body;
    if enable {
        if state == "Recording" || state == "Preparing" || state == "Starting" {
            return (200, json!(true));
        }
        if state != "Idle" || s["commandReady"] != true || s["canStart"] != true {
            return (
                409,
                json!({"error":"capture_not_ready","recordingKnown":true}),
            );
        }
        command = "Start";
        body = json!({"runtimeId":s["runtimeId"],"expectedRevision":s["revision"],"expectedConfigRevision":s["configRevision"],"kind":"ManualRecording"});
    } else {
        if state == "Idle" {
            return (200, json!(true));
        }
        if matches!(state, "Stopping" | "Draining" | "Finalizing" | "Verifying")
            || s["activeJob"]["stopRequested"] == true
        {
            return (200, json!(true));
        }
        let Some(job) = s["activeJob"]["jobId"].as_str() else {
            return fail("capture_unknown");
        };
        command = "Stop";
        body = json!({"jobId":job});
    }
    let publish = if command=="Stop" && s["channel"]=="DEV" && s["devManualVideo"]==true {
        crate::gallery_storage::prepare_stop(&s)
    } else {None};
    let req = json!({"requestId":request_id(),"command":command,"body":body});
    match t("POST", "/v1/capture/request", req) {
        Ok(r) if matches!(r["status"].as_str(), Some("Accepted" | "Ok")) => {
            if s["devManualVideo"]==true && s["channel"]=="DEV" {
                if let Some(state)=crate::gallery_storage::DEV_STATE.get().and_then(|w|w.upgrade()) {
                    let send=move |value:Value| {
                        if let Ok(mut rt)=state.runtime.lock(){
                            let _=crate::push_event(&mut rt,"Duluka","CaptureSnapshot",value.to_string());
                            state.changed.notify_all();
                        }
                    };
                    if command=="Stop" {
                        send(json!({"stopAccepted":true,"runtimeId":s["runtimeId"],"jobId":s["activeJob"]["jobId"],"sessionId":s["activeJob"]["sessionId"]}));
                    } else {
                        // Short burst until the owner reports actual frames. The normal watch remains authoritative.
                        std::thread::spawn(move||{
                            for _ in 0..40 {
                                std::thread::sleep(Duration::from_millis(8));
                                let Ok(current)=snapshot(http) else {break};
                                if current["runtimeId"]!=s["runtimeId"] {break}
                                if current["recordingState"]=="Recording" {send(ui_snapshot(&current));break}
                                if !matches!(current["recordingState"].as_str(),Some("Preparing"|"Starting")) {break}
                            }
                        });
                    }
                }
            }
            if let Some(ticket)=publish {crate::gallery_storage::after_stop(ticket);}
            (200,json!(true))
        },
        Ok(r) => (
            409,
            json!({"error":"capture_rejected","detail":r["error"],"recordingKnown":true}),
        ),
        Err(_) => fail("capture_command_unknown"),
    }
}
// Return only the state fields required to rehydrate a recreated OSC renderer.
fn ui_snapshot(s: &Value) -> Value {
    let a = &s["activeJob"];
    let job = if known(s) && a.is_object() {
        json!({
            "jobId": a["jobId"], "sessionId": a["sessionId"], "source": a["source"],
            "startedAt": a["startedAt"], "elapsedMs": a["elapsedMs"].as_u64(),
            "stopRequested": a["stopRequested"] == true
        })
    } else {
        Value::Null
    };
    json!({
        "runtimeId": s["runtimeId"], "revision": s["revision"], "recordingKnown": known(s),
        "recordingState": s["recordingState"], "activeJob": job,
        "commandReady": known(s) && s["commandReady"] == true,
        "lastResultJobId": s["lastResultJobId"]
    })
}
fn identity(v: &Value) -> Option<&str> {
    v.as_str().filter(|s| {
        (1..=64).contains(&s.len())
            && s.bytes().all(|c| c.is_ascii_alphanumeric() || matches!(c,b'-'|b'_'))
    })
}
// Never derive a save notification from Idle alone. Fetch the actual terminal
// result of the observed job, verify all three identities and full decode.
fn result(t: Transport, s: &Value, p: &Value) -> (u16, Value) {
    let (Some(runtime),Some(job),Some(session)) = (identity(&p["runtimeId"]),identity(&p["jobId"]),identity(&p["sessionId"])) else {
        return (400,json!({"error":"capture_result_identity_required"}));
    };
    if !known(s) { return fail("capture_unknown"); }
    if s["runtimeId"] != runtime || s["lastResultJobId"] != job {
        return (409,json!({"error":"capture_result_stale"}));
    }
    let r = match t("POST","/v1/capture/request",json!({"requestId":request_id(),"command":"GetResult","body":{"jobId":job}})) {
        Ok(value)=>value,
        Err(_)=>return fail("capture_result_unavailable"),
    };
    if r["status"] != "Ok" || r["runtimeId"] != runtime || r["data"]["jobId"] != job || r["data"]["sessionId"] != session {
        return (409,json!({"error":"capture_result_unverified"}));
    }
    let d=&r["data"];
    let outcome=d["outcome"].as_str().unwrap_or("");
    if !matches!(outcome,"Saved"|"Partial"|"Failed"|"Cancelled"|"Unverified") {
        return (409,json!({"error":"capture_result_unverified"}));
    }
    let proof=&d["verification"];
    let frames=proof["decodedFrames"].as_u64().unwrap_or(0);
    let expected_path=format!("{job}/recording.mp4");
    let file=d["outputs"].as_array().filter(|a|a.len()==1).and_then(|a|a.first());
    let verified=outcome=="Saved" && proof["level"]=="FullDecode" && proof["passed"]==true
        && frames>0 && proof["expectedFrames"].as_u64()==Some(frames)
        && file.is_some_and(|f|f["fileId"]==job && f["relativePath"]==expected_path && f["durationMs"].as_u64().is_some_and(|n|n>0));
    if outcome=="Saved" && !verified {
        return (409,json!({"error":"capture_result_unverified"}));
    }
    (200,json!({"runtimeId":runtime,"jobId":job,"sessionId":session,"outcome":outcome,"verifiedSaved":verified,"source":d["source"],
        "fileId":if verified{json!(job)}else{Value::Null},"relativePath":if verified{json!(expected_path)}else{Value::Null},"decodedFrames":if verified{json!(frames)}else{Value::Null},
        "durationMs":if verified{d["outputs"][0]["durationMs"].clone()}else{Value::Null}}))
}
// Read only the versioned Capture owner's actual config and capabilities.
// Reject a raced runtime/config revision instead of displaying old or mock values.
fn valid_audio(a:&Value)->bool{
    a.as_object().is_some_and(|v|v.len()==6)
        &&a["micEnabled"].is_boolean()&&a["systemVolume"].as_u64().is_some_and(|v|v<=100)
        &&a["micVolume"].as_u64().is_some_and(|v|v<=100)&&a["micBoostDb"].as_u64().is_some_and(|v|v<=30)
        &&matches!(a["tracks"].as_str(),Some("Single"|"Separate"))
        &&(a["micEndpointId"].is_null()&&a["micEnabled"]==false||a["micEndpointId"].as_str().is_some_and(|id|!id.is_empty()&&id.len()<=512&&!id.chars().any(char::is_control)))
}
fn settings(t: Transport, s: &Value, p: &Value) -> (u16, Value) {
    if !p.is_null() && !p.as_object().is_some_and(|object| object.is_empty()) {
        return (400, json!({"error":"invalid_request","configKnown":false}));
    }
    let Some(runtime) = identity(&s["runtimeId"]) else { return fail("capture_unknown") };
    let Some(revision) = s["configRevision"].as_u64().filter(|n| *n>0) else { return fail("capture_unknown") };
    if !known(s) { return fail("capture_unknown") }
    let read = |command| t("POST", "/v1/capture/request", json!({"requestId":request_id(),"command":command,"body":{}}));
    let Ok(config) = read("GetConfig") else { return fail("capture_config_unavailable") };
    let Ok(capabilities) = read("GetCapabilities") else { return fail("capture_capabilities_unavailable") };
    let d=&config["data"];
    let c=&capabilities["data"];
    let stale= config["status"]!="Ok" || capabilities["status"]!="Ok" || config["runtimeId"]!=runtime || capabilities["runtimeId"]!=runtime
        || d["configRevision"].as_u64()!=Some(revision) || c["selectedEngineId"]!=d["engineId"] || c["selectedEncoder"]!=d["encoder"];
    if stale { return (409,json!({"error":"capture_config_stale","configKnown":false})); }
    let (Some(engine),Some(source),Some(profile),Some(system_audio),Some(microphone))=(identity(&d["engineId"]),identity(&d["source"]),identity(&d["profile"]),d["systemAudio"].as_bool(),d["microphone"].as_bool()) else {
        return (409,json!({"error":"capture_config_invalid","configKnown":false}));
    };
    if !(d["encoder"].is_null() || identity(&d["encoder"]).is_some()) { return (409,json!({"error":"capture_config_invalid","configKnown":false})); }
    let Some(provider)=c["engines"].as_array().and_then(|list|list.iter().find(|v|v["engineId"]==engine)) else {
        return (409,json!({"error":"capture_capabilities_invalid","configKnown":false}));
    };
    let safe_list=|value:&Value| value.as_array().map(|list|list.iter().filter_map(identity).take(32).map(str::to_owned).collect::<Vec<_>>()).unwrap_or_default();
    let test_folder = s["channel"] == "TEST" && engine == "duluka" && source == "Synthetic"
        && d["encoder"] == "nvenc" && profile == "h264" && !system_audio && !microphone
        && d["schemaVersion"] == 1 && d["productionOutput"].is_null() && d["desktopTest"].is_null()
        && d["outputFolder"].as_str().is_some_and(folder_name);
    let editable = test_folder && revision < (1u64 << 53) - 1 && s["recordingState"] == "Idle"
        && s["activeJob"].is_null() && s["commandReady"] == true && s["canStart"] == true
        && provider["features"].as_array().is_some_and(|features| features.iter().any(|f| f == "ManualRecording"));
    let video=&d["desktopTest"]["video"];
    let video_known=s["channel"]=="DEV" && s["devManualVideo"]==true && engine=="duluka" && source=="Desktop"
        && video["revision"].as_u64().is_some_and(|n|n>0&&n<(1u64<<53)-1)
        && video["fps"].as_u64().is_some_and(|n|(30..=120).contains(&n))
        && video["bitrateMbps"].as_u64().is_some_and(|n|(1..=120).contains(&n));
    let preferences_known=video_known&&video["captureCursor"].is_boolean()&&valid_audio(&video["audio"])&&video["audio"]["micEnabled"]==microphone;
    let endpoints:Vec<Value>=if preferences_known {c["micEndpoints"].as_array().map(|a|a.iter().filter(|e|e["id"].as_str().is_some_and(|id|!id.is_empty()&&id.len()<=512&&!id.chars().any(char::is_control))&&e["name"].as_str().is_some_and(|n|!n.is_empty()&&n.len()<=512&&!n.chars().any(char::is_control))&&e["isDefault"].is_boolean()).take(64).map(|e|json!({"id":e["id"],"name":e["name"],"isDefault":e["isDefault"]})).collect()).unwrap_or_default()}else{vec![]};
    let video_editable=video_known && s["recordingState"]=="Idle" && s["activeJob"].is_null()
        && s["commandReady"]==true && s["canStart"]==true;
    (200,json!({"configKnown":true,"runtimeId":runtime,"configRevision":revision,"engineId":engine,"encoder":d["encoder"],"source":source,"profile":profile,
        "systemAudio":system_audio,"microphone":microphone,"engineState":provider["engineState"],"available":s["commandReady"]==true,"editable":editable,
        "videoKnown":video_known,"videoEditable":video_editable,"videoRevision":if video_known {video["revision"].clone()}else{Value::Null},
        "fps":if video_known{video["fps"].clone()}else{Value::Null},"bitrateMbps":if video_known{video["bitrateMbps"].clone()}else{Value::Null},
        "captureCursor":if preferences_known{video["captureCursor"].clone()}else{Value::Null},
        "audio":if preferences_known{video["audio"].clone()}else{Value::Null},"micEndpoints":endpoints,
        "outputScale":if source=="Desktop" {"Native"}else{"Not available"},
        "outputFolder":if test_folder { d["outputFolder"].clone() } else { Value::Null },
        "supportedEncoders":safe_list(&provider["encoders"]),"supportedProfiles":safe_list(&provider["profiles"]),"features":safe_list(&provider["features"])}))
}
// Only offer a single TEST subfolder. Product destinations belong to Gallery.
// The owner enforces Windows device names, directory pinning and the revision CAS.
fn folder_name(name: &str) -> bool {
    !name.is_empty() && name.encode_utf16().count() <= 255 && name.trim() == name
        && !name.ends_with('.') && !name.chars().any(|c| c.is_control() || r#"\/:*?"<>|"#.contains(c))
}

// Only the DEV owner may change the two explicitly supported numeric fields.
// Preserve the authenticated target, audio plan, gallery and configRevision.
fn set_video_settings(t:Transport,s:&Value,p:&Value)->(u16,Value){
    let (Some(fps),Some(bitrate),Some(revision))=(p["fps"].as_u64().filter(|v|(30..=120).contains(v)),p["bitrateMbps"].as_u64().filter(|v|(1..=120).contains(v)),p["expectedVideoRevision"].as_u64())else{
        return (400,json!({"error":"invalid_video_settings"}))
    };
    if !p.as_object().is_some_and(|v|v.len()==4)||identity(&p["runtimeId"]).is_none(){return (400,json!({"error":"invalid_request"}))}
    let (code,current)=settings(t,s,&Value::Null);
    if code!=200{return (code,current)}
    if current["videoEditable"]!=true || current["runtimeId"]!=p["runtimeId"] || current["videoRevision"].as_u64()!=Some(revision){
        return (409,json!({"error":"capture_video_locked_or_stale"}))
    }
    if current["fps"]==fps && current["bitrateMbps"]==bitrate{return (200,current)}
    let Ok(cfg)=t("POST","/v1/capture/request",json!({"requestId":request_id(),"command":"GetConfig","body":{}}))else{return fail("capture_config_unavailable")};
    let mut next=cfg["data"].clone();
    if cfg["status"]!="Ok" || cfg["runtimeId"]!=current["runtimeId"] || next["configRevision"]!=current["configRevision"]
        || next["desktopTest"]["video"]["revision"].as_u64()!=Some(revision) || next["desktopTest"]["video"]["fps"]!=current["fps"]
        || next["desktopTest"]["video"]["bitrateMbps"]!=current["bitrateMbps"] {return (409,json!({"error":"capture_config_stale"}))}
    let Some(fields)=next.as_object_mut()else{return fail("capture_config_invalid")};
    fields.remove("schemaVersion");fields.remove("configRevision");fields.remove("productionOutput");
    let Some(plan)=next["desktopTest"].as_object_mut()else{return fail("capture_config_invalid")};
    let Some(new_revision)=revision.checked_add(1)else{return fail("capture_config_invalid")};
    let Some(video)=plan.get_mut("video").and_then(Value::as_object_mut)else{return fail("capture_config_invalid")};
    video.insert("revision".into(),json!(new_revision));video.insert("fps".into(),json!(fps));video.insert("bitrateMbps".into(),json!(bitrate));
    let Ok(reply)=t("POST","/v1/capture/request",json!({"requestId":request_id(),"command":"UpdateConfig","body":{
        "runtimeId":current["runtimeId"],"expectedConfigRevision":current["configRevision"],"settings":next
    }}))else{return fail("capture_video_unconfirmed")};
    if reply["status"]!="Ok"{return (409,json!({"error":"capture_video_rejected"}))}
    let Ok(fresh)=snapshot(t)else{return fail("capture_video_unconfirmed")};
    let (code,saved)=settings(t,&fresh,&Value::Null);
    if code!=200 || saved["runtimeId"]!=current["runtimeId"] || saved["configRevision"]!=current["configRevision"]
       || saved["videoRevision"]!=new_revision || saved["fps"]!=fps || saved["bitrateMbps"]!=bitrate
       || reply["runtimeId"]!=current["runtimeId"] || reply["data"]["desktopTest"]["video"]!=next["desktopTest"]["video"]{
        return fail("capture_video_unconfirmed")
    }
    (200,saved)
}
fn set_capture_preferences(t:Transport,s:&Value,p:&Value)->(u16,Value){
    let audio=&p["audio"];let cursor=&p["captureCursor"];
    let Some(revision)=p["expectedVideoRevision"].as_u64()else{return (400,json!({"error":"invalid_request"}))};
    if !p.as_object().is_some_and(|v|v.len()==4)||identity(&p["runtimeId"]).is_none()||!cursor.is_boolean()||!valid_audio(audio){return (400,json!({"error":"invalid_capture_preferences"}))}
    let (code,current)=settings(t,s,&Value::Null);
    if code!=200{return (code,current)}
    if current["videoEditable"]!=true||current["runtimeId"]!=p["runtimeId"]||current["videoRevision"].as_u64()!=Some(revision)||!valid_audio(&current["audio"])||!current["captureCursor"].is_boolean(){
        return (409,json!({"error":"capture_preferences_locked_or_stale"}))
    }
    if current["audio"]==*audio&&current["captureCursor"]==*cursor{return(200,current)}
    if audio["micEnabled"]==true && (current["audio"]["micEnabled"]!=true||audio["micEndpointId"]!=current["audio"]["micEndpointId"])
        && !current["micEndpoints"].as_array().is_some_and(|list|list.iter().any(|d|d["id"]==audio["micEndpointId"])){
        return(409,json!({"error":"mic_endpoint_unavailable"}))
    }
    let Ok(cfg)=t("POST","/v1/capture/request",json!({"requestId":request_id(),"command":"GetConfig","body":{}}))else{return fail("capture_config_unavailable")};
    let mut next=cfg["data"].clone();let video=&next["desktopTest"]["video"];
    if cfg["status"]!="Ok"||cfg["runtimeId"]!=current["runtimeId"]||next["configRevision"]!=current["configRevision"]
        ||video["revision"].as_u64()!=Some(revision)||video["fps"]!=current["fps"]||video["bitrateMbps"]!=current["bitrateMbps"]
        ||video["captureCursor"]!=current["captureCursor"]||video["audio"]!=current["audio"]{return(409,json!({"error":"capture_config_stale"}))}
    let Some(fields)=next.as_object_mut()else{return fail("capture_config_invalid")};
    fields.remove("schemaVersion");fields.remove("configRevision");fields.remove("productionOutput");
    let Some(new_revision)=revision.checked_add(1)else{return fail("capture_config_invalid")};
    next["desktopTest"]["video"]["revision"]=json!(new_revision);
    next["desktopTest"]["video"]["captureCursor"]=cursor.clone();
    next["desktopTest"]["video"]["audio"]=audio.clone();
    next["microphone"]=audio["micEnabled"].clone();
    let Ok(reply)=t("POST","/v1/capture/request",json!({"requestId":request_id(),"command":"UpdateConfig","body":{"runtimeId":current["runtimeId"],"expectedConfigRevision":current["configRevision"],"settings":next}}))else{return fail("capture_preferences_unconfirmed")};
    if reply["status"]!="Ok"{return(409,json!({"error":"capture_preferences_rejected"}))}
    let Ok(fresh)=snapshot(t)else{return fail("capture_preferences_unconfirmed")};
    let (code,saved)=settings(t,&fresh,&Value::Null);
    if code!=200||saved["runtimeId"]!=current["runtimeId"]||saved["configRevision"]!=current["configRevision"]||saved["videoRevision"]!=new_revision
        ||saved["fps"]!=current["fps"]||saved["bitrateMbps"]!=current["bitrateMbps"]||saved["captureCursor"]!=*cursor||saved["audio"]!=*audio
        ||reply["runtimeId"]!=current["runtimeId"]||reply["data"]["desktopTest"]["video"]!=next["desktopTest"]["video"]{return fail("capture_preferences_unconfirmed")}
    (200,saved)
}
fn set_output_folder(t: Transport, s: &Value, p: &Value) -> (u16, Value) {
    let Some(folder) = p["outputFolder"].as_str().filter(|name| folder_name(name)) else {
        return (400, json!({"error":"invalid_output_folder"}));
    };
    if !p.as_object().is_some_and(|fields| fields.len() == 3)
        || identity(&p["runtimeId"]).is_none() || p["expectedConfigRevision"].as_u64().is_none() {
        return (400, json!({"error":"invalid_request"}));
    }
    let (status, current) = settings(t, s, &Value::Null);
    if status != 200 { return (status, current); }
    if current["editable"] != true || p["runtimeId"] != current["runtimeId"]
        || p["expectedConfigRevision"] != current["configRevision"] {
        return (409, json!({"error":"capture_config_locked_or_stale"}));
    }
    if current["outputFolder"] == folder { return (200, current); }
    let mut next = json!({"outputFolder":folder});
    for key in ["engineId","encoder","profile","source","systemAudio","microphone"] {
        next[key] = current[key].clone();
    }
    let body = json!({"runtimeId":current["runtimeId"],"expectedConfigRevision":current["configRevision"],"settings":next});
    let Ok(reply) = t("POST", "/v1/capture/request",
        json!({"requestId":request_id(),"command":"UpdateConfig","body":body})) else {
        return fail("capture_config_unconfirmed");
    };
    if reply["status"] != "Ok" { return (409, json!({"error":"capture_config_rejected"})); }
    // A lost acknowledgement must never trigger a retry or a successful UI state.
    let Ok(fresh) = snapshot(t) else { return fail("capture_config_unconfirmed"); };
    let (status, saved) = settings(t, &fresh, &Value::Null);
    if status != 200 || saved["runtimeId"] != current["runtimeId"] || reply["runtimeId"] != current["runtimeId"]
        || saved["configRevision"].as_u64() != current["configRevision"].as_u64().and_then(|n| n.checked_add(1))
        || reply["data"]["configRevision"] != saved["configRevision"]
        || !next.as_object().unwrap().iter().all(|(key, value)| &saved[key] == value && &reply["data"][key] == value) {
        return fail("capture_config_unconfirmed");
    }
    (200, saved)
}

// Native backend-to-owner requests; not routed from the renderer.
pub(super) fn gallery_keys() -> Result<Vec<Value>, &'static str> {
    let reply=http("POST","/v1/capture/request",json!({"requestId":request_id(),"command":"ListGalleryReceipts","body":{}}))?;
    if reply["status"]!="Ok" {return Err("gallery_receipts_unavailable")}
    reply["data"]["receipts"].as_array().filter(|a|a.len()<=100).cloned().ok_or("invalid_receipts")
}
pub(super) fn gallery_receipt(key:&Value) -> Result<Value, &'static str> {
    let (Some(runtime),Some(job),Some(session))=(identity(&key["runtimeId"]),identity(&key["jobId"]),identity(&key["sessionId"])) else {return Err("invalid_receipt_identity")};
    let reply=http("POST","/v1/capture/request",json!({"requestId":request_id(),"command":"GetGalleryReceipt","body":{"runtimeId":runtime,"jobId":job,"sessionId":session}}))?;
    let data=&reply["data"];
    if reply["status"]!="Ok" || data["runtimeId"]!=runtime || data["jobId"]!=job || data["sessionId"]!=session {
        return Err("gallery_receipt_unavailable");
    }
    Ok(data.clone())
}
fn route(t: Transport, method: &str, p: Value) -> (u16, Value) {
    let s =
        snapshot(t).unwrap_or_else(|_| json!({"recordingState":"Unknown","recordingKnown":false}));
    let k = known(&s);
    let a = active(&s);
    let running = k && s["recordingState"] == "Recording";
    match method {
        "GetCaptureSnapshot" => (200, ui_snapshot(&s)),
        "GetCaptureSettings" => settings(t, &s, &p),
        "SetCaptureOutputFolder" => set_output_folder(t, &s, &p),
        "SetCaptureVideoSettings" => set_video_settings(t,&s,&p),
        "SetCapturePreferences" => set_capture_preferences(t,&s,&p),
        "GetCaptureResult" => result(t, &s, &p),
        "GetCaptureState" => (
            200,
            json!({"state":if !k{"Unknown"}else if running{"Recording"}else{"Ready"},"nativeState":s["recordingState"],"recordingKnown":k,"available":s["commandReady"]==true}),
        ),
        "GetRecordEnableStatus" => (
            200,
            json!({"status":a,"recordingKnown":k,"available":s["commandReady"]==true,"nativeState":s["recordingState"]}),
        ),
        "GetRecordRunningStatus" => (
            200,
            json!({"status":running,"running":running,"recordingKnown":k,"nativeState":s["recordingState"]}),
        ),
        "EnableRecord" => match p.get("enable").and_then(Value::as_bool) {
            Some(v) => mutation(t, s, Some(v)),
            None => (400, json!({"error":"enable_required"})),
        },
        _ => (404, json!({"error":"not_found"})),
    }
}
pub(super) fn handle(
    stream: &mut TcpStream,
    request: &Request,
    state: &SharedState,
    method: &str,
) -> io::Result<()> {
    {
        let rt = state
            .runtime
            .lock()
            .map_err(|_| io::Error::other("Overlay state lock"))?;
        if !control_token_matches(&rt, request) {
            return send_json(stream, 403, json!({"error":"control_denied"}));
        }
    }
    let p = if request.body.is_empty() {
        Value::Null
    } else {
        match serde_json::from_slice(&request.body) {
            Ok(v) => v,
            Err(_) => return send_json(stream, 400, json!({"error":"invalid_json"})),
        }
    };
    let (status, body) = route(http, method, p);
    send_json(stream, status, body)
}
pub(super) fn toggle(stream: &mut TcpStream) -> io::Result<()> {
    let (status, body) = match snapshot(http) {
        Ok(s) => mutation(http, s, None),
        Err(_) => fail("capture_unknown"),
    };
    send_json(stream, status, body)
}
#[cfg(test)]
mod tests {
    use super::*;
    fn unavailable(_: &str, _: &str, _: Value) -> Result<Value, &'static str> {
        Err("offline")
    }
    fn idle(_: &str, _: &str, _: Value) -> Result<Value, &'static str> {
        Ok(
            json!({"ok":true,"snapshot":{"recordingKnown":true,"recordingState":"Idle","canStart":false,"commandReady":false}}),
        )
    }
    fn settings_transport(method:&str,path:&str,req:Value)->Result<Value,&'static str>{
        match (method,path,req["command"].as_str()) {
            ("GET","/v1/capture/status",None)=>Ok(json!({"ok":true,"snapshot":{"runtimeId":"R","configRevision":2,"recordingKnown":true,"recordingState":"Idle","commandReady":true}})),
            ("POST","/v1/capture/request",Some("GetConfig"))=>Ok(json!({"status":"Ok","runtimeId":"R","data":{"configRevision":2,"engineId":"duluka","encoder":"nvenc","source":"Synthetic","profile":"h264","systemAudio":false,"microphone":false}})),
            ("POST","/v1/capture/request",Some("GetCapabilities"))=>Ok(json!({"status":"Ok","runtimeId":"R","data":{"selectedEngineId":"duluka","selectedEncoder":"nvenc","engines":[{"engineId":"duluka","engineState":"Ready","encoders":["nvenc"],"profiles":["h264"],"features":["ManualRecording"]}]}})),
            _=>panic!("Unexpected capture settings command")
        }
    }
    fn folder_transport(method: &str, path: &str, req: Value) -> Result<Value, &'static str> {
        if req["command"] == "UpdateConfig" {
            assert_eq!(req["body"],json!({"runtimeId":"R","expectedConfigRevision":2,"settings":{
                "engineId":"duluka","source":"Synthetic","encoder":"nvenc","profile":"h264",
                "outputFolder":"New","microphone":false,"systemAudio":false}}));
            let mut data = req["body"]["settings"].clone();
            data["configRevision"] = json!(3);
            return Ok(json!({"runtimeId":"R","status":"Ok","data":data}));
        }
        let mut v = settings_transport(method,path,req.clone())?;
        if method == "GET" {
            v["snapshot"]["channel"]=json!("TEST");
            v["snapshot"]["canStart"]=json!(true);
        } else if req["command"] == "GetConfig" {
            v["data"]["schemaVersion"]=json!(1);
            v["data"]["outputFolder"]=json!("Clips");
        }
        Ok(v)
    }
    thread_local! { static VIDEO_STATE: std::cell::RefCell<Value> = std::cell::RefCell::new(json!({"revision":1,"fps":30,"bitrateMbps":20})); }
    fn video_transport(method:&str,path:&str,req:Value)->Result<Value,&'static str>{
        if req["command"]=="UpdateConfig" {
            assert_eq!(req["body"]["expectedConfigRevision"],2);
            assert_eq!(req["body"]["settings"]["engineId"],"duluka");
            assert_eq!(req["body"]["settings"]["systemAudio"],true);
            assert_eq!(req["body"]["settings"]["microphone"],false);
            assert_eq!(req["body"]["settings"]["desktopTest"]["monitorId"],"fixture");
            VIDEO_STATE.with(|v|*v.borrow_mut()=req["body"]["settings"]["desktopTest"]["video"].clone());
            let mut data=req["body"]["settings"].clone();data["configRevision"]=json!(2);
            return Ok(json!({"status":"Ok","runtimeId":"R","data":data}))
        }
        let mut v=settings_transport(method,path,req.clone())?;
        if method=="GET" {
            v["snapshot"]["channel"]=json!("DEV");v["snapshot"]["devManualVideo"]=json!(true);v["snapshot"]["canStart"]=json!(true);
        }else if req["command"]=="GetConfig"{
            v["data"]["source"]=json!("Desktop");v["data"]["systemAudio"]=json!(true);v["data"]["outputFolder"]=json!("Desktop");
            v["data"]["desktopTest"]=json!({"monitorId":"fixture","video":VIDEO_STATE.with(|x|x.borrow().clone())});
        }
        Ok(v)
    }
    #[test]
    fn video_only_idle_dev_owner_readback_and_stale_rejection(){
        VIDEO_STATE.with(|v|*v.borrow_mut()=json!({"revision":1,"fps":30,"bitrateMbps":20}));
        let (code,initial)=route(video_transport,"GetCaptureSettings",Value::Null);
        assert_eq!(code,200);assert_eq!(initial["videoEditable"],true);
        assert_eq!(initial["fps"],30);
        let p=json!({"runtimeId":"R","expectedVideoRevision":1,"fps":75,"bitrateMbps":40});
        let (code,saved)=route(video_transport,"SetCaptureVideoSettings",p.clone());
        assert_eq!(code,200);assert_eq!(saved["fps"],75);assert_eq!(saved["bitrateMbps"],40);assert_eq!(saved["videoRevision"],2);assert_eq!(saved["configRevision"],2);
        assert_eq!(route(video_transport,"SetCaptureVideoSettings",p.clone()).0,409);
        let mut invalid=p.clone();invalid["fps"]=json!(121);assert_eq!(route(video_transport,"SetCaptureVideoSettings",invalid).0,400);
        let mut busy=snapshot(video_transport).unwrap();busy["recordingState"]=json!("Recording");
        assert_eq!(set_video_settings(video_transport,&busy,&json!({"runtimeId":"R","expectedVideoRevision":2,"fps":60,"bitrateMbps":20})).0,409);
    }
    #[test]
    fn preference_updates_preserve_video_and_fail_closed() {
        let a=json!({"systemVolume":100,"micEnabled":false,"micEndpointId":null,"micVolume":100,"micBoostDb":0,"tracks":"Single"});
        VIDEO_STATE.with(|v|*v.borrow_mut()=json!({"revision":1,"fps":30,"bitrateMbps":20,"captureCursor":false,"audio":a}));
        let (code,d)=route(video_transport,"GetCaptureSettings",Value::Null);assert_eq!(code,200);assert_eq!(d["captureCursor"],false);
        let mut audio=d["audio"].clone();audio["systemVolume"]=json!(55);audio["micBoostDb"]=json!(15);audio["tracks"]=json!("Separate");
        let p=json!({"runtimeId":"R","expectedVideoRevision":1,"captureCursor":true,"audio":audio});
        let (code,d)=route(video_transport,"SetCapturePreferences",p.clone());assert_eq!(code,200);assert_eq!(d["captureCursor"],true);assert_eq!(d["audio"],audio);
        assert_eq!(d["fps"],30);assert_eq!(d["videoRevision"],2);
        assert_eq!(route(video_transport,"SetCapturePreferences",p.clone()).0,409);
        let (_,d)=route(video_transport,"SetCaptureVideoSettings",json!({"runtimeId":"R","expectedVideoRevision":2,"fps":75,"bitrateMbps":55}));assert_eq!(d["audio"],audio);assert_eq!(d["captureCursor"],true);assert_eq!(d["videoRevision"],3);
        let mut bad=p;bad["expectedVideoRevision"]=json!(3);bad["audio"]["micEnabled"]=json!(true);bad["audio"]["micEndpointId"]=json!("unlisted");assert_eq!(route(video_transport,"SetCapturePreferences",bad).0,409);
    }
    #[test]
    fn folder_only_idle_test_current_owner_and_confirmed_readback() {
        let p = json!({"runtimeId":"R","expectedConfigRevision":2,"outputFolder":"New"});
        let mut s = snapshot(folder_transport).unwrap();
        let apply = |s:&Value,p:&Value| set_output_folder(folder_transport,s,p).0;
        for bad in ["", ".", "..", "C:drive", "../escape", "tail.", "a/b", "a\\b"] {
            let mut invalid = p.clone();
            invalid["outputFolder"]=json!(bad);
            assert_eq!(apply(&s,&invalid),400);
        }
        for (key,value,code) in [("runtimeId",json!("other"),409),("expectedConfigRevision",json!(1),409),
            ("systemAudio",json!(true),400),("source",json!("Desktop"),400),("encoder",json!("x"),400)] {
            let mut invalid = p.clone();
            invalid[key] = value;
            assert_eq!(apply(&s,&invalid),code);
        }
        assert_eq!(apply(&s,&p),503); // successful ack, old owner readback
        let mut noop = p.clone();
        noop["outputFolder"]=json!("Clips");
        assert_eq!(apply(&s,&noop),200);
        for channel in ["Product","DEV"] {
            s["channel"] = json!(channel);
            assert_eq!(apply(&s,&p),409);
        }
        s["channel"]=json!("TEST");
        s["recordingState"]=json!("Recording");
        assert_eq!(apply(&s,&p),409);
    }
    #[test]
    fn settings_reads_owner_config_and_capabilities_without_legacy_defaults(){
        let (code,v)=route(settings_transport,"GetCaptureSettings",Value::Null);
        assert_eq!(code,200); assert_eq!(v["configKnown"],true);assert_eq!(v["configRevision"],2);
        assert_eq!(v["engineId"],"duluka");assert_eq!(v["encoder"],"nvenc");assert_eq!(v["source"],"Synthetic");
        assert_eq!(v["profile"],"h264");assert_eq!(v["systemAudio"],false);assert_eq!(v["microphone"],false);
        assert_eq!(v["editable"],false);assert!(v.get("resolution").is_none());assert!(v.get("framerate").is_none());
        assert_eq!(route(settings_transport,"GetCaptureSettings",json!({"encoder":"fake"})).0,400);
        assert_eq!(route(unavailable,"GetCaptureSettings",Value::Null).0,503);
    }
    #[test]
    fn settings_rejects_raced_runtime_revision_and_capability_mismatch(){
        fn stale(method:&str,path:&str,request:Value)->Result<Value,&'static str>{let mut v=settings_transport(method,path,request.clone())?;if request["command"]=="GetConfig"{v["data"]["configRevision"]=json!(3)}Ok(v)}
        fn restarted(method:&str,path:&str,request:Value)->Result<Value,&'static str>{let mut v=settings_transport(method,path,request.clone())?;if request["command"]=="GetCapabilities"{v["runtimeId"]=json!("New")}Ok(v)}
        fn wrong(method:&str,path:&str,request:Value)->Result<Value,&'static str>{let mut v=settings_transport(method,path,request.clone())?;if request["command"]=="GetCapabilities"{v["data"]["selectedEncoder"]=json!("qsv")}Ok(v)}
        for t in [stale as Transport,restarted,wrong]{let (code,v)=route(t,"GetCaptureSettings",Value::Null);assert_eq!(code,409);assert_eq!(v["configKnown"],false)}
    }
    #[test]
    fn disconnected_is_unknown_and_no_fake_start() {
        assert_eq!(
            route(unavailable, "GetCaptureState", Value::Null).1["state"],
            "Unknown"
        );
        assert_eq!(
            route(unavailable, "GetRecordRunningStatus", Value::Null).1["recordingKnown"],
            false
        );
        assert_eq!(
            route(unavailable, "EnableRecord", json!({"enable":true})).0,
            503
        );
        assert_eq!(route(idle, "EnableRecord", json!({"enable":true})).0, 409);
    }
    thread_local! {
        static RESULT_PROOF: std::cell::RefCell<Value> = const { std::cell::RefCell::new(Value::Null) };
    }
    fn proof_transport(method: &str, path: &str, request: Value) -> Result<Value, &'static str> {
        RESULT_PROOF.with(|cell| {
            let r=cell.borrow();
            match (method,path) {
                ("GET","/v1/capture/status")=>Ok(json!({"ok":true,"snapshot":{"recordingKnown":true,
                    "recordingState":"Idle","runtimeId":r["runtimeId"],"revision":r["revision"],
                    "lastResultJobId":r["data"]["jobId"],"activeJob":null}})),
                ("POST","/v1/capture/request")=>{
                    assert_eq!(request["command"],"GetResult");
                    assert_eq!(request["body"]["jobId"],r["data"]["jobId"]);
                    Ok(r.clone())
                }
                _=>panic!("unexpected transport request")
            }
        })
    }
    fn proof_case(r: Value, p: Value) -> (u16,Value) {
        RESULT_PROOF.with(|cell| *cell.borrow_mut()=r);
        route(proof_transport,"GetCaptureResult",p)
    }
    #[test]
    fn saved_requires_runtime_job_session_and_positive_full_decode_file() {
        let proof=json!({"runtimeId":"R","revision":9,"status":"Ok","data":{"jobId":"J","sessionId":"S","source":"Synthetic","outcome":"Saved","verification":{"level":"FullDecode","passed":true,"expectedFrames":27,"decodedFrames":27},
            "outputs":[{"fileId":"J","relativePath":"J/recording.mp4","durationMs":900}]}});
        let p=json!({"runtimeId":"R","jobId":"J","sessionId":"S"});
        let (status,result)=proof_case(proof.clone(),p.clone());
        assert_eq!(status,200);
        assert_eq!(result["verifiedSaved"],true);
        assert_eq!(result["relativePath"],"J/recording.mp4");
        assert_eq!(result["decodedFrames"],27);
        assert_eq!(result["durationMs"],900);
        assert_eq!(proof_case(proof.clone(),json!({"runtimeId":"other","jobId":"J","sessionId":"S"})).0,409);
        assert_eq!(proof_case(proof.clone(),json!({"runtimeId":"R","jobId":"other","sessionId":"S"})).0,409);
        assert_eq!(proof_case(proof.clone(),json!({"runtimeId":"R","jobId":"J","sessionId":"other"})).0,409);
        for (field,value) in [("passed",json!(false)),("expectedFrames",json!(28)),("decodedFrames",json!(0)),("level",json!("Structural"))] {
            let mut invalid=proof.clone(); invalid["data"]["verification"][field]=value;
            assert_eq!(proof_case(invalid,p.clone()).0,409);
        }
        let mut invalid=proof.clone();invalid["data"]["outputs"][0]["relativePath"]=json!("other/recording.mp4");
        assert_eq!(proof_case(invalid,p.clone()).0,409);
        for outcome in ["Failed","Partial","Cancelled","Unverified"] {
            let mut terminal=proof.clone();terminal["data"]["outcome"]=json!(outcome);
            let (code,r)=proof_case(terminal,p.clone());
            assert_eq!(code,200);assert_eq!(r["outcome"],outcome);assert_eq!(r["verifiedSaved"],false);assert!(r["fileId"].is_null());
        }
        assert_eq!(route(unavailable,"GetCaptureResult",p).0,503);
        assert_eq!(route(unavailable,"GetCaptureSnapshot",Value::Null).1["recordingKnown"],false);
    }
    #[test]
    #[ignore = "read-only exact P14 owned synthetic result proof file"]
    fn actual_p14_result_to_osc_contract() {
        let path=std::env::var_os("NEXT_P15_RESULT_PROOF").expect("absolute synthetic P14 result proof");
        let r:Value=serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
        assert_eq!(r["data"]["source"],"Synthetic");
        assert_eq!(r["data"]["verification"]["audioTracks"],0);
        let params=json!({"runtimeId":r["runtimeId"],"jobId":r["data"]["jobId"],"sessionId":r["data"]["sessionId"]});
        let (code,ui)=proof_case(r,params);
        assert_eq!(code,200);assert_eq!(ui["verifiedSaved"],true);
        println!("P15 verified actual P14 synthetic proof: {ui}");
    }
    #[test]
    fn snapshot_preserves_owner_time_without_reviving_unknown_jobs() {
        let mut status = json!({
            "runtimeId":"R", "revision":7, "recordingKnown":true, "recordingState":"Recording",
            "activeJob":{"jobId":"J", "sessionId":"S", "source":"Synthetic",
                "startedAt":"2026-12-28T17:30:00Z", "elapsedMs":421, "stopRequested":false,
                "plan":{"actual":{}}}
        });
        let ui = ui_snapshot(&status);
        assert_eq!(ui["activeJob"]["elapsedMs"], 421);
        assert_eq!(ui["activeJob"]["startedAt"], status["activeJob"]["startedAt"]);
        assert!(ui["activeJob"].get("plan").is_none());
        status["activeJob"]["elapsedMs"] = json!(0);
        assert_eq!(ui_snapshot(&status)["activeJob"]["elapsedMs"], 0);
        status["activeJob"]["elapsedMs"] = json!(-1);
        assert!(ui_snapshot(&status)["activeJob"]["elapsedMs"].is_null());
        status["recordingState"] = json!("Unknown");
        assert!(ui_snapshot(&status)["activeJob"].is_null());
        assert_eq!(ui_snapshot(&status)["commandReady"], false);
    }

    #[test]
    fn no_repeat_on_queued_stop_or_start() {
        fn panic_transport(_: &str, _: &str, _: Value) -> Result<Value, &'static str> {
            panic!("duplicate command")
        }
        assert_eq!(mutation(panic_transport,json!({"recordingKnown":true,"recordingState":"Starting","activeJob":{"jobId":"J"}}),Some(true)).0,200);
        assert_eq!(mutation(panic_transport,json!({"recordingKnown":true,"recordingState":"Stopping","activeJob":{"jobId":"J","stopRequested":true}}),None).0,200);
    }
}
