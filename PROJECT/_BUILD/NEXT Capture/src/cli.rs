use next_capture::{ipc, Result};
use serde_json::{json, Value};
use std::{
    env,
    io::{self, Write},
    process::ExitCode,
};

fn status() -> Result<Value> {
    let (_, response) = ipc::call("Status", json!({}))?;
    if response["status"] != "Ok" {
        return Err("status_unavailable");
    }
    Ok(response["data"].clone())
}
fn run() -> Result<ExitCode> {
    let args: Vec<_> = env::args().skip(1).collect();
    let args: Vec<_> = args.iter().map(String::as_str).collect();
    // Shipped Product CLI is diagnostics only, even if copied to another root.
    // All acquisition/settings mutation must pass the entitled native Container.
    #[cfg(feature="product-manual")]
    if args.first().is_some_and(|a|matches!(*a,"start"|"stop"|"set-output"|"select")){
        return Err("product_cli_read_only")
    }
    let (name,body)=match args.as_slice(){
        ["check-display"]=>{
            let target=serde_json::from_reader(std::io::Read::take(io::stdin().lock(),16384)).map_err(|_|"invalid_display")?;
            next_capture::hardware::revalidate(&target)?;
            println!("{}",json!({"matched":true}));return Ok(ExitCode::SUCCESS);
        }
        ["hardware"]=>{println!("{}",next_capture::hardware::discover());return Ok(ExitCode::SUCCESS);}
        ["plan"]=>{
            let (_,c)=ipc::call("GetConfig",json!({}))?;
            if c["status"]!="Ok"{return Err("config_invalid");}
            let encoder=c["data"]["encoder"].as_str().unwrap_or("libx264");
            ("PreviewPlan",json!({"mode":"Auto","encoders":[encoder]}))
        }
        ["plan",mode,encoders @ ..]=>("PreviewPlan",json!({"mode":mode,"encoders":encoders})),
        ["health"]=>("Health",json!({})),
        ["status"]=>("Status",json!({})),
        ["capabilities"]=>("GetCapabilities",json!({})),
        ["config"]=>("GetConfig",json!({})),
        ["events"]=>("Subscribe",json!({})),
        ["start"]=>{
            let s=status()?;
            ("Start",json!({"runtimeId":s["runtimeId"],"expectedRevision":s["revision"],"expectedConfigRevision":s["configRevision"],"kind":"ManualRecording"}))
        }
        ["stop",id]=>("Stop",json!({"jobId":id})),
        ["result",id]=>("GetResult",json!({"jobId":id})),
        ["gallery-receipt",runtime,job,session]=>("GetGalleryReceipt",json!({"runtimeId":runtime,"jobId":job,"sessionId":session})),
        ["set-output",_] | ["select","duluka","nvenc"]=>{
            let (_,c)=ipc::call("GetConfig",json!({}))?;
            if c["status"]!="Ok"{return Err("config_invalid");}
            let mut settings=c["data"].clone();
            let map=settings.as_object_mut().ok_or("invalid_response")?;
            let revision=map.remove("configRevision").ok_or("invalid_response")?;
            map.remove("schemaVersion");
            // Owner-derived read-only binding; never echo it through UpdateConfig.
            map.remove("productionOutput");
            if args[0]=="set-output" { settings["outputFolder"]=json!(args[1]); }
            else {
                settings["engineId"]=json!("duluka");
                settings["encoder"]=json!("nvenc");
                settings["profile"]=json!("h264");
            }
            ("UpdateConfig",json!({"runtimeId":c["runtimeId"],"expectedConfigRevision":revision,"settings":settings}))
        }
        _=>return Err("usage: hardware | check-display | plan [Manual NAME | Auto NAME ...] | health | status | capabilities | config | select duluka nvenc | set-output NAME | start | stop JOB | result JOB | events"),
    };
    let (mut file, response) = ipc::call(name, body)?;
    let mut out = io::stdout().lock();
    writeln!(out, "{response}").map_err(|_| "stdout_closed")?;
    if response["status"] == "Rejected"
        || (name == "PreviewPlan" && !response["data"]["reason"].is_null())
    {
        return Ok(ExitCode::from(2));
    }
    if name == "Subscribe" {
        let mut revision = response["revision"].as_u64().ok_or("invalid_response")?;
        loop {
            let event = ipc::read_event(&mut file)?;
            if event["runtimeId"] != response["runtimeId"]
                || event["revision"].as_u64() != revision.checked_add(1)
            {
                return Err("resubscribe_required");
            }
            revision += 1;
            writeln!(out, "{event}").map_err(|_| "stdout_closed")?;
        }
    }
    Ok(ExitCode::SUCCESS)
}
fn main() -> ExitCode {
    run().unwrap_or_else(|code| {
        eprintln!("next_capture_cli: {code}");
        ExitCode::FAILURE
    })
}
