#![cfg_attr(not(debug_assertions),windows_subsystem="windows")]
use base64::{Engine,engine::general_purpose::STANDARD};

use serde_json::{Value,json};
use std::{borrow::Cow,io::Write,sync::Arc};
use tao::{dpi::LogicalSize,event::{Event,WindowEvent},event_loop::{ControlFlow,EventLoopBuilder},window::WindowBuilder};
use wry::WebViewBuilder;
mod runtime_prereq;
mod package_flow;
mod pinned_online;
enum Ev{Ipc(String),Result(Value),Progress(Value)}
fn wide(s:&str)->Vec<u16>{s.encode_utf16().chain(Some(0)).collect()}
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
 if !runtime_prereq::ensure()?{return Ok(())}
 let events=EventLoopBuilder::<Ev>::with_user_event().build();let proxy=events.create_proxy();let window=WindowBuilder::new().with_window_icon(Some(tao::window::Icon::from_rgba(include_bytes!("../assets/setup-icon.rgba").to_vec(),32,32)?)).with_title(match option_env!("NEXT_SETUP_MODE"){Some("launcher")=>"NEXT Launcher Setup",Some("package")=>"NEXT Package Setup",_=>"ShadowPlay NEXT Setup"}).with_inner_size(LogicalSize::new(960.0,540.0)).with_decorations(false).with_resizable(false).build(&events)?;
 let html=include_str!("../assets/setup.html").replace("__BRAND__",&STANDARD.encode(include_bytes!("../assets/brand.jpg")));let html=if option_env!("NEXT_SETUP_MODE")==Some("launcher"){html.replace("ShadowPlay NEXT Setup","NEXT Launcher Setup").replace("Continue to install or update your software.","Continue to install NEXT Launcher with Runtime. Sign in to Launcher to access authorized builds.").replace("Connecting to the release service...","Checking bundled Launcher package...").replace("Downloading package","Preparing Launcher package").replace("Package downloaded. Verifying","Launcher package prepared. Verifying").replace("Cancelling download","Cancelling preparation")}else if option_env!("NEXT_SETUP_MODE")==Some("package"){html.replace("ShadowPlay NEXT Setup","NEXT Package Setup").replace("Continue to install or update your software.","Continue to install Launcher and the selected ShadowPlay NEXT Build. Sign in to an authorized account to unlock features.")}else{html};
 let page=html.into_bytes();let web=WebViewBuilder::new().with_custom_protocol("nextsetup".into(),move |_id,req|{if req.uri().path()=="/"{log("embedded HTML served");wry::http::Response::builder().header("content-type","text/html; charset=utf-8").body(Cow::Owned(page.clone())).unwrap()}else if let Some((mime,bytes))=launcher_asset(req.uri().path()){wry::http::Response::builder().header("content-type",mime).body(Cow::Borrowed(bytes)).unwrap()}else{wry::http::Response::builder().status(404).body(Cow::Borrowed(&[] as &[u8])).unwrap()}}).with_url("nextsetup://localhost/").with_navigation_handler(|url| matches!(url.as_str(),"http://nextsetup.localhost/"|"https://nextsetup.localhost/"|"nextsetup://localhost/"|"about:blank")).with_devtools(false).with_ipc_handler(move |request|{let b=request.body();if b.len()<65536{let _=proxy.send_event(Ev::Ipc(b.clone()));}}).build(&window)?;
 let mut running=false;let mut install_control:Option<Arc<pinned_online::InstallControl>>=None;
 let worker=events.create_proxy();events.run(move |event,_,flow|{
 *flow=ControlFlow::Wait;match event{
 Event::WindowEvent{event:WindowEvent::CloseRequested,..}=>{if let Some(c)=&install_control{let accepted=c.request_cancel();send(&web,json!({"kind":"cancel-result","accepted":accepted}));}else{*flow=ControlFlow::Exit}},
 Event::UserEvent(Ev::Ipc(body))=>{let Ok(v)=serde_json::from_str::<Value>(&body)else{return};match v.get("action").and_then(Value::as_str).unwrap_or(""){
 "ui-native-ready"=>log("Launcher native Material controls mounted"),"ready"=>{log("web UI ready");send(&web,json!({"kind":"init"}));},
 "close" if install_control.is_none()=>*flow=ControlFlow::Exit,"minimize"=>window.set_minimized(true),"drag"=>{let _=window.drag_window();},
 "connect-package" if !running=>{running=true;let proxy=worker.clone();std::thread::spawn(move||{let value=pinned_online::status().unwrap_or_else(||package_flow::probe().unwrap_or_else(|_|json!({"kind":"package-status","state":"Connection failed","message":"Package metadata could not be read. Retry or relaunch from Launcher.","ready":false})));super_log_package(&value);let _=proxy.send_event(Ev::Result(value));});},
 "cancel-install"=>{let accepted=install_control.as_ref().is_some_and(|c|c.request_cancel());send(&web,json!({"kind":"cancel-result","accepted":accepted}));},
 "install-pinned" if !running=>{running=true;let control=Arc::new(pinned_online::InstallControl::default());install_control=Some(control.clone());let proxy=worker.clone();std::thread::spawn(move||{let progress=proxy.clone();let phase=proxy.clone();let mut last=0u64;let result=pinned_online::download_and_install(&control,|n,t|{let percent=n*100/t;if percent>last||n==t{last=percent;let _=progress.send_event(Ev::Progress(json!({"kind":"download-progress","received":n,"total":t})));}},|message|{let _=phase.send_event(Ev::Progress(json!({"kind":"install-phase","canCancel":false,"message":message})));});let value=match result{Ok((deferred,warning))=>json!({"kind":"install-result","ok":true,"deferred":deferred,"message":format!("{}{}",if deferred{"Product installed. Build-DEV remains active; open Product Launcher after closing Dev Launcher."}else{"Installation verified. NEXT Container is running."},warning.map(|x|format!(" {x}")).unwrap_or_default())}),Err(e)=>json!({"kind":"install-result","ok":false,"cancelled":e.downcast_ref::<std::io::Error>().is_some_and(|x|x.kind()==std::io::ErrorKind::Interrupted),"message":e.to_string()})};let _=proxy.send_event(Ev::Result(value));});},
 _=>{}}},
 Event::UserEvent(Ev::Progress(progress))=>{send(&web,progress);},
 Event::UserEvent(Ev::Result(result))=>{running=false;install_control=None;send(&web,result);},
 _=>{}}});
}
fn main(){let args=std::env::args_os().skip(1).collect::<Vec<_>>();if args.len()==1&&args[0]=="--verify-release-profile"{std::process::exit(if pinned_online::verify_release_profile().is_ok(){0}else{1})}if args.first().is_some_and(|a|a=="--verify-full-package")&&(args.len()==1||(args.len()==3&&args[1]=="--offline-full")){std::process::exit(if pinned_online::verify_full_staging().is_ok(){0}else{1})}if args.len()==1&&args[0]=="--verify-launcher-payload"{std::process::exit(if pinned_online::verify_embedded_launcher().is_ok(){0}else{1})}if args.first().is_some_and(|a|a=="--install-pinned-elevated"){let result=pinned_online::elevated_worker(&args);if let Err(ref e)=result{let msg=wide(&e.to_string());let title=wide("ShadowPlay NEXT Setup");unsafe{windows_sys::Win32::UI::WindowsAndMessaging::MessageBoxW(std::ptr::null_mut(),msg.as_ptr(),title.as_ptr(),0x10);}std::process::exit(1)}std::process::exit(if result.unwrap_or(false){10}else{0})}if let Err(e)=run(){let msg=wide(&format!("ShadowPlay NEXT Setup could not start: {e}"));let title=wide("ShadowPlay NEXT Setup");unsafe{windows_sys::Win32::UI::WindowsAndMessaging::MessageBoxW(std::ptr::null_mut(),msg.as_ptr(),title.as_ptr(),0x10);}}}

