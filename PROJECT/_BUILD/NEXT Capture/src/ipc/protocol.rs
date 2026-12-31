use crate::{
    session::{Command, Reply, Request, Start},
    Config, Result, Runtime,
};
use serde::{de::DeserializeOwned, Deserialize};
use serde_json::{json, value::RawValue, Value};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Envelope {
    version: u64,
    request_id: String,
    command: String,
    body: Box<RawValue>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Empty {}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Job {
    job_id: String,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct IdleShutdown {
    runtime_id:String,
    expected_revision:u64,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct GalleryJob {
    runtime_id: String,
    job_id: String,
    session_id: String,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Update {
    runtime_id: String,
    expected_config_revision: u64,
    settings: Settings,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Settings {
    engine_id: String,
    encoder: Option<String>,
    source: String,
    profile: String,
    system_audio: bool,
    microphone: bool,
    output_folder: String,
    #[serde(default)]
    desktop_test: Option<duluka_control::DesktopTestPlan>,
}
fn body<T: DeserializeOwned>(req: &Envelope) -> Result<T> {
    serde_json::from_str(req.body.get()).map_err(|_| "invalid_request")
}
fn valid(id: &str) -> bool {
    (1..=64).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
}

fn dispatch(rt: &mut Runtime, r: &Envelope) -> Result<(&'static str, Value)> {
    let s = rt.status();
    match r.command.as_str() {
        "Health" | "Status" | "GetConfig" | "GetCapabilities" | "Subscribe" => {
            body::<Empty>(r)?;
            Ok((
                "Ok",
                match r.command.as_str() {
                    "Health" => {
                        json!({"runtimeId":s.runtime_id,"runtimeState":s.runtime_state,"canStart":s.can_start,"reason":s.reason})
                    }
                    "GetConfig" => json!(rt.config().ok_or("config_invalid")?),
                    "GetCapabilities" => {
                        let encoder = s.encoder.as_deref().filter(|e|matches!(*e,"nvenc"|"qsv")).unwrap_or("nvenc");
                        let state = rt.sessions().adapter_state("duluka", Some(encoder));
                        let ready = state == crate::session::EngineState::Ready;
                        let source=rt.config().map(|c|c.source.clone()).unwrap_or_default();
                        #[cfg(feature="dev-manual")]
                        let microphones=if rt.sessions().manual_video(){duluka_control::capture_endpoints_json()}else{Value::Null};
                        #[cfg(not(feature="dev-manual"))]
                        let microphones=Value::Null;
                        let mut cap=json!({"selectedEngineId":s.engine_id,"selectedEncoder":s.encoder,"productionOutput":rt.production_output_status(),"micEndpoints":microphones,
                        "engines":[{"engineId":"duluka","encoders":[encoder],"profiles":["h264"],"engineState":state,"features":if ready {vec!["ManualRecording"]}else{vec![]},"source":source,"reason":(!ready).then_some("engine_unavailable")},
                        {"engineId":"ffmpeg","legacy":true,"engineState":"Unavailable","features":[],"reason":"engine_unavailable"}]});
                        if s.channel=="Product" {
                            cap["productCapture"]=json!({"featureEnabled":cfg!(feature="product-manual"),"videoOnly":true,
                                "systemAudioSupported":false,"microphoneSupported":false,"displaySelectionRequired":!rt.config().is_some_and(crate::product_lane::configured),
                                "displays":if cfg!(feature="product-manual"){crate::hardware::product_display_catalog()}else{Value::Null}});
                        }
                        cap
                    }
                    _ if rt.sessions().manual_video() => {
                        let mut value = json!(s);
                        if s.channel=="Product" {value["productManualVideo"]=json!(true);}else{value["devManualVideo"] = json!(true);}
                        value
                    }
                    _ => json!(s),
                },
            ))
        }
        "ShutdownIdle" => {let a=body::<IdleShutdown>(r)?;rt.request_idle_shutdown(&a.runtime_id,a.expected_revision)?;Ok(("Ok",json!(rt.status())))},
        "PreviewPlan" => Ok(("Ok", rt.preview(body(r)?)?)),
        "UpdateConfig" => {
            let u = body::<Update>(r)?;
            if u.runtime_id != s.runtime_id {
                return Err("stale_runtime");
            }
            let a = u.settings;
            rt.update_config(Config {
                schema_version: 1,
                config_revision: u.expected_config_revision,
                engine_id: a.engine_id,
                encoder: a.encoder,
                source: a.source,
                profile: a.profile,
                system_audio: a.system_audio,
                microphone: a.microphone,
                output_folder: a.output_folder,
                production_output: None,
                desktop_test: a.desktop_test,
            })?;
            Ok(("Ok", json!(rt.config())))
        }
        "ListGalleryReceipts" => {
            body::<Empty>(r)?;
            Ok(("Ok", json!({"receipts":rt.sessions().gallery_receipt_keys()})))
        }
        "GetGalleryReceipt" => {
            let g = body::<GalleryJob>(r)?;
            if !valid(&g.runtime_id) || !valid(&g.job_id) || !valid(&g.session_id) {
                return Err("invalid_request");
            }
            Ok(("Ok", rt.gallery_receipt(&g.runtime_id, &g.job_id, &g.session_id)?))
        }
        "GetResult" => {
            let id = body::<Job>(r)?.job_id;
            if !valid(&id) {
                return Err("invalid_request");
            }
            match rt.sessions().get_result(&id)? {
                Some(result) => Ok(("Ok", json!(result))),
                None => Ok(("Pending", json!(s))),
            }
        }
        "Start" | "Stop" => {
            if r.command=="Start" && s.channel=="Product" {
                let config=rt.config().ok_or("config_invalid")?;
                if !crate::product_lane::configured(config){return Err("product_configuration_unverified")}
                // Metadata-only revalidation before admitting a job.
                crate::product_lane::validate_display(config)?;
                let selected=crate::product_output::resolve()?;
                if !config.production_output.as_ref().is_some_and(|b|b.same_root(&selected.binding)){
                    return Err("gallery_selection_changed")
                }
            }
            let command = if r.command == "Start" {
                Command::Start(body::<Start>(r)?)
            } else {
                Command::Stop {
                    job_id: body::<Job>(r)?.job_id,
                }
            };
            match rt.sessions().dispatch(Request {
                request_id: r.request_id.clone(),
                command,
            })? {
                Reply::Accepted { job_id } => Ok(("Accepted", json!({"jobId":job_id}))),
                Reply::Completed(result) => Ok(("Ok", json!(result))),
            }
        }
        _ => Err("invalid_request"),
    }
}

pub fn handle(rt: &mut Runtime, bytes: &[u8]) -> (Value, bool) {
    if bytes.len() > super::MAX {
        let s = rt.status();
        return (
            json!({"version":1,"requestId":"","runtimeId":s.runtime_id,"revision":s.revision,"status":"Rejected","data":null,"error":{"code":"message_too_large","retryable":false,"jobId":null}}),
            false,
        );
    }
    let parsed = serde_json::from_slice::<Envelope>(bytes);
    let mut id = "";
    let mut subscribe = false;
    let outcome = match &parsed {
        Ok(r) if valid(&r.request_id) => {
            id = &r.request_id;
            if r.version != 1 {
                Err("unsupported_version")
            } else {
                subscribe = r.command == "Subscribe";
                dispatch(rt, r)
            }
        }
        _ => Err("invalid_request"),
    };
    let s = rt.status();
    let (status, data, error) = match outcome {
        Ok((status, data)) => (status, data, Value::Null),
        Err(code) => {
            subscribe = false;
            (
                "Rejected",
                Value::Null,
                json!({"code":code,"retryable":false,"jobId":s.active_job.map(|j|j.job_id)}),
            )
        }
    };
    (
        json!({"version":1,"requestId":id,"runtimeId":s.runtime_id,"revision":s.revision,"status":status,"data":data,"error":error}),
        subscribe,
    )
}
