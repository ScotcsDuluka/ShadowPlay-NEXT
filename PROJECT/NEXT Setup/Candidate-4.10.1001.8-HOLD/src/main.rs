#![cfg_attr(not(debug_assertions),windows_subsystem="windows")]
use base64::{Engine,engine::general_purpose::STANDARD};

use serde_json::{Value,json};
use std::{borrow::Cow,io::Write,sync::Arc};
use tao::{dpi::LogicalSize,event::{Event,WindowEvent},event_loop::{ControlFlow,EventLoopBuilder},window::WindowBuilder};
use wry::{WebViewBuilder,WebContext,NewWindowResponse};
mod runtime_prereq;
mod dynamic_handoff;
#[allow(dead_code)] mod package_flow;
#[allow(dead_code)] mod pinned_online;
mod setup_instance;
mod startup_elevation;
mod protected_stage;
mod webview_profile;
mod window_center;
type Session=pinned_online::dynamic::Session;
enum Ev{Prepared(Result<Arc<Session>,String>),Ipc(String),Result(Value),Progress(Value)}
fn wide(s:&str)->Vec<u16>{s.encode_utf16().chain(Some(0)).collect()}
fn resume_confirmation()->bool{
 let title=wide("NEXT Setup - Advanced Mode");
 let text=wide("Resume the stopped NEXT Container service and its verified startup task? No packages or user data will be replaced.");
 unsafe{windows_sys::Win32::UI::WindowsAndMessaging::MessageBoxW(std::ptr::null_mut(),text.as_ptr(),title.as_ptr(),0x124)==6}
}
fn advanced_confirmation()->bool {
 let title=wide("NEXT Setup - Advanced Mode");
 let text=wide("Setup found a verified registration that needs repair.\n\nReview signed Global components and repair only the verified NEXT startup task and service registration?\n\nThe previous installation is retained for rollback until the replacement is verified. Your recordings, settings and account data are preserved. Active recording or unknown ownership stops the repair.\n\nChoose Yes to continue to Setup, or No to keep the existing installation.");
 // Default to No. This is a distinct, explicit confirmation before the
 // already checked replacement path; it grants no new entitlement or scope.
 unsafe{windows_sys::Win32::UI::WindowsAndMessaging::MessageBoxW(std::ptr::null_mut(),text.as_ptr(),title.as_ptr(),0x00000100|0x00000004|0x00000030)==6}
}
fn log(line:&str){if let Ok(p)=std::env::current_dir(){if let Ok(mut f)=std::fs::OpenOptions::new().create(true).append(true).open(p.join("setup-runtime.log")){let _=writeln!(f,"{line}");}}}
fn send(web:&wry::WebView,v:Value){let safe=serde_json::to_string(&v).unwrap_or_else(|_|"null".into());let _=web.evaluate_script(&format!("window.receiveSetup?.({safe})"));}
fn launcher_asset(path:&str)->Option<(&'static str,&'static [u8])>{Some(match path{
 "/studio-logo.png"=>("image/png",include_bytes!("../assets/studio-logo.png")),
 "/launcher/runtime.79df94449326db8a.js"=>("text/javascript; charset=utf-8",include_bytes!("../assets/launcher/runtime.79df94449326db8a.js")),
 "/launcher/polyfills.3471bac094a698ec.js"=>("text/javascript; charset=utf-8",include_bytes!("../assets/launcher/polyfills.3471bac094a698ec.js")),
 "/launcher/setup-controls.js"=>("text/javascript; charset=utf-8",include_bytes!("../assets/launcher/setup-controls.js")),
 "/launcher/styles.53400d8fd87f41bd.css"=>("text/css; charset=utf-8",include_bytes!("../assets/launcher/styles.53400d8fd87f41bd.css")),
 "/launcher/assets/hashed/NVIDIASans_W_Rg.33fb51adcc625f4e.woff2"=>("font/woff2",include_bytes!("../assets/launcher/assets/hashed/NVIDIASans_W_Rg.33fb51adcc625f4e.woff2")),
 "/launcher/assets/hashed/NVIDIASans_W_Md.14ea224b997bf6e0.woff2"=>("font/woff2",include_bytes!("../assets/launcher/assets/hashed/NVIDIASans_W_Md.14ea224b997bf6e0.woff2")),
 "/launcher/assets/hashed/NVIDIASans_W_Bd.5aafff8b08f9a971.woff2"=>("font/woff2",include_bytes!("../assets/launcher/assets/hashed/NVIDIASans_W_Bd.5aafff8b08f9a971.woff2")),
 "/launcher/assets/hashed/MaterialIcons-Regular.7ea2023eeca07427.woff2"=>("font/woff2",include_bytes!("../assets/launcher/assets/hashed/MaterialIcons-Regular.7ea2023eeca07427.woff2")),
 _=>return None})}
fn super_log_package(value:&Value){log(&format!("package probe: {} {} {}",value["state"],value["channel"],value["version"]));}
fn run()->Result<(),Box<dyn std::error::Error>>{
 let ctx=dynamic_handoff::receive()?;
 let Some(_interactive_guard)=setup_instance::Guard::acquire(setup_instance::Role::Interactive)? else {setup_instance::duplicate_notice();return Ok(())};
 use next_rust_setup::identity_transaction::recovery::Outcome;
 let mut bootstrap=Some(ctx);
 let mut prepared:Option<Arc<Session>>=None;
 let mut protected_work=false;
 webview_profile::check_environment()?;
 if !runtime_prereq::ensure()?{return Ok(())}
 let profile=webview_profile::new()?;let mut web_context=WebContext::new(Some(profile.path().to_owned()));
 let events=EventLoopBuilder::<Ev>::with_user_event().build();let proxy=events.create_proxy();let window=WindowBuilder::new().with_window_icon(Some(tao::window::Icon::from_rgba(include_bytes!("../assets/setup-icon.rgba").to_vec(),32,32)?)).with_title("NEXT Setup").with_inner_size(LogicalSize::new(960.0,540.0)).with_decorations(false).with_resizable(false).with_visible(false).build(&events)?; if !window_center::center(&window){log("Window center unavailable; using OS default");}
 let html=include_str!("../assets/setup.html").replace("__BRAND__",&STANDARD.encode(include_bytes!("../assets/brand.jpg")));let html=html.replace("ShadowPlay NEXT Setup","NEXT Setup");
 let page=html.into_bytes();let web=WebViewBuilder::new_with_web_context(&mut web_context).with_custom_protocol("nextsetup".into(),move |_id,req|{if req.method()!=wry::http::Method::GET||req.uri().scheme_str()!=Some("nextsetup")||req.uri().authority().map(|a|a.as_str())!=Some("localhost"){return wry::http::Response::builder().status(403).body(Cow::Borrowed(&[] as &[u8])).unwrap()}if req.uri().path()=="/"{log("embedded HTML served");wry::http::Response::builder().header("content-type","text/html; charset=utf-8").body(Cow::Owned(page.clone())).unwrap()}else if let Some((mime,bytes))=launcher_asset(req.uri().path()){wry::http::Response::builder().header("content-type",mime).body(Cow::Borrowed(bytes)).unwrap()}else{wry::http::Response::builder().status(404).body(Cow::Borrowed(&[] as &[u8])).unwrap()}}).with_url("nextsetup://localhost/").with_navigation_handler(|url| webview_profile::trusted_document(&url)||url=="about:blank").with_new_window_req_handler(|_,_|NewWindowResponse::Deny).with_devtools(false).with_ipc_handler(move |request|{let b=request.body();if webview_profile::trusted_document(&request.uri().to_string())&&b.len()<65536{let _=proxy.send_event(Ev::Ipc(b.clone()));}}).build(&window)?;
 window.set_visible(true); let mut running=false;let mut install_control:Option<Arc<pinned_online::InstallControl>>=None;
 let worker=events.create_proxy();events.run(move |event,_,flow|{ let _profile_lifetime=(&profile,&web_context);
 *flow=ControlFlow::Wait;match event{
 Event::WindowEvent{event:WindowEvent::CloseRequested,..}=>{if protected_work{return}if let Some(c)=&install_control{let accepted=c.request_cancel();send(&web,json!({"kind":"cancel-result","accepted":accepted}));}else{*flow=ControlFlow::Exit}},
 Event::UserEvent(Ev::Ipc(body))=>{let Ok(v)=serde_json::from_str::<Value>(&body)else{return};match v.get("action").and_then(Value::as_str).unwrap_or(""){
 "ui-native-ready"=>log("Launcher native Material controls mounted"),"ready"=>{if let Some(ctx)=bootstrap.take(){
    protected_work=true;
    let proxy=worker.clone();
    std::thread::spawn(move||{
        let result=(||->Result<Arc<Session>,Box<dyn std::error::Error>>{
            let outcome=pinned_online::dynamic::recover_product()?;
            let _=proxy.send_event(Ev::Progress(json!({"kind":"loading","message":match outcome{
                Outcome::Activated=>"Activation verified. Checking installed components…",
                Outcome::RolledBack=>"Rollback verified. Checking installed components…",
                _=>"Checking installation identity and Windows registration…"
            }})));
            Ok(Arc::new(Session::new(ctx,outcome==Outcome::ReplacementRequired)?))
        })().map_err(|e|e.to_string());
        let _=proxy.send_event(Ev::Prepared(result));
    });
 }},
 "uninstall" if !running&&!protected_work&&prepared.is_some()=>{
    let session=prepared.as_ref().unwrap().clone();
    protected_work=true;
    let proxy=worker.clone();
    std::thread::spawn(move||{
        let message=match session.open_uninstall(){Ok(())=>"Maintenance closed. Close Setup to finish.".to_owned(),Err(e)=>e.to_string()};
        let _=proxy.send_event(Ev::Result(json!({"kind":"stop","message":message})));
    });
 },
 "close" if !protected_work&&install_control.is_none()=>*flow=ControlFlow::Exit,"minimize"=>window.set_minimized(true),"drag"=>{let _=window.drag_window();},
 "connect-package" if !running&&!protected_work&&prepared.is_some()=>{let stable=v["stable"]==true;running=true;let proxy=worker.clone();let session=prepared.as_ref().unwrap().clone();std::thread::spawn(move||{let value=session.status(stable).unwrap_or_else(|e|json!({"kind":"package-status","state":"Unavailable","message":e.to_string(),"ready":false}));super_log_package(&value);let _=proxy.send_event(Ev::Result(value));});},
 "cancel-install"=>{let accepted=install_control.as_ref().is_some_and(|c|c.request_cancel());send(&web,json!({"kind":"cancel-result","accepted":accepted}));},
 "install-pinned" if !running&&!protected_work&&prepared.is_some()=>{running=true;let session=prepared.as_ref().unwrap().clone();
 let resume=session.resume_requested();
 if resume&&!resume_confirmation(){
    running=false;
    send(&web,json!({"kind":"install-result","cancelled":true,"message":"Repair cancelled. No service was started."}));
    return
 }
 let control=Arc::new(pinned_online::InstallControl::default());install_control=Some(control.clone());let proxy=worker.clone();std::thread::spawn(move||{let progress=proxy.clone();let phase=proxy.clone();let mut last=0u64;let result=session.install(resume,&control,|n,t|{let percent=n*100/t;if percent>last||n==t{last=percent;let _=progress.send_event(Ev::Progress(json!({"kind":"download-progress","received":n,"total":t})));}},|message|{let _=phase.send_event(Ev::Progress(json!({"kind":"install-phase","canCancel":false,"message":message})));});let value=match result{Ok((false,warning))=>json!({"kind":"install-result","ok":true,"deferred":false,"message":format!("Installation verified. NEXT Container is running.{}",warning.map(|x|format!(" {x}")).unwrap_or_default())}),Ok((true,_))=>json!({"kind":"install-result","ok":false,"deferred":true,"message":"Installation incomplete. Close previous Capture, Overlay and Launcher safely, then retry verified Setup."}),Err(e)=>json!({"kind":"install-result","ok":false,"cancelled":e.downcast_ref::<std::io::Error>().is_some_and(|x|x.kind()==std::io::ErrorKind::Interrupted),"message":e.to_string()})};let _=proxy.send_event(Ev::Result(value));});},
 _=>{}}},
 Event::UserEvent(Ev::Prepared(result))=>{
    protected_work=false;
    match result {
        Err(message)=>send(&web,json!({"kind":"stop","message":message})),
        Ok(session)=>{
            let advanced=session.repair||session.orphan;
            if advanced&&!advanced_confirmation(){
                send(&web,json!({"kind":"stop","message":"Advanced repair cancelled. No replacement started."}));
                return
            }
            let direct=session.standalone();
            send(&web,json!({"kind":"init","direct":direct,"installed":session.installed,"build":session.has_build,
                "maintenance":session.uninstall_mode(),"advanced":advanced}));
            if direct{
                let probe=session.clone();
                let proxy=worker.clone();
                std::thread::spawn(move||{
                    let _=proxy.send_event(Ev::Progress(json!({"kind":"availability","stable":probe.stable_available(),"installed":probe.installed})));
                });
            }
            prepared=Some(session);
        }
    }
 },
 Event::UserEvent(Ev::Progress(progress))=>{send(&web,progress);},
 Event::UserEvent(Ev::Result(result))=>{protected_work=false;running=false;install_control=None;send(&web,result);},
 _=>{}}});
}
fn main(){if let Err(e)=run(){let msg=wide(&format!("NEXT Setup could not start: {e}"));let title=wide("NEXT Setup");unsafe{windows_sys::Win32::UI::WindowsAndMessaging::MessageBoxW(std::ptr::null_mut(),msg.as_ptr(),title.as_ptr(),0x10);}std::process::exit(1)}}

