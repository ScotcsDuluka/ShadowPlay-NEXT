//! Loopback-only, short-lived OAuth relay. State and nonce never enter the public HTTP API.
use super::*;
use std::net::{TcpListener,TcpStream};

use next_account::client::{Provider,ProviderLogin};
const MAX:usize=8192;
pub(super) struct Relay{listener:TcpListener,pub provider:Provider,state:String,nonce:String,csp:String,launch_token:String,started:bool,until:Instant,launch:String}
pub(super) enum Outcome{Code(String,String),Cancelled,Expired}
fn encode(s:&str)->String{let mut out=String::new();for b in s.bytes(){if b.is_ascii_alphanumeric()||b"-_.~".contains(&b){out.push(b as char)}else{out.push_str(&format!("%{b:02X}"))}}out}
impl Relay{
 pub fn start(provider:Provider,login:ProviderLogin)->Result<Self,&'static str>{
  let listener=TcpListener::bind(("127.0.0.1",0)).map_err(|_|"relay_unavailable")?;listener.set_nonblocking(true).map_err(|_|"relay_unavailable")?;
  let port=listener.local_addr().map_err(|_|"relay_unavailable")?.port();
  let random=random_device_secret().map_err(|_|"relay_unavailable")?;
  let raw=base64::Engine::decode(&base64::engine::general_purpose::URL_SAFE_NO_PAD,random).map_err(|_|"relay_unavailable")?;
  if raw.len()!=32||port<1024{return Err("relay_unavailable")}
  let nonce=raw.iter().map(|b|format!("{b:02x}")).collect::<String>();
  let launch=format!("https://duluka-community.pages.dev/auth/desktop/start/#provider={}&port={port}&nonce={nonce}&url={}",provider.key(),encode(&login.authorization_url));
  let launch_token=random_device_secret().map_err(|_|"relay_unavailable")?;let csp=random_device_secret().map_err(|_|"relay_unavailable")?;Ok(Self{listener,provider,state:login.state,nonce,csp,launch_token,started:false,until:Instant::now()+Duration::from_secs(login.expires_in_minutes*60),launch})
 }
 fn address(&self)->String{format!("127.0.0.1:{}",self.listener.local_addr().map(|a|a.port()).unwrap_or(0))}
 pub fn view(&self)->Value{json!({"browserUrl":format!("http://{}/#{}",self.address(),self.launch_token),"provider":self.provider.key(),"expiresInSeconds":self.until.saturating_duration_since(Instant::now()).as_secs()})}
 pub fn poll(&mut self)->Option<Outcome>{
  if Instant::now()>=self.until{return Some(Outcome::Expired)}
  if let Ok((stream,peer))=self.listener.accept(){if peer.ip().is_loopback(){return self.handle(stream)}}None
 }
 fn handle(&mut self,mut stream:TcpStream)->Option<Outcome>{
  stream.set_read_timeout(Some(Duration::from_millis(250))).ok()?;stream.set_write_timeout(Some(Duration::from_millis(250))).ok()?;
  let (line,headers,body)=parse(&mut stream)?;
  if headers.get("host")?!=&self.address(){return None}
  let mut outcome=None;
  let html=if line=="GET / HTTP/1.1"&&body.is_empty(){
   //    // Serve a static page. Only a browser holding the secret fragment from the trusted pipe may obtain the redirect.
   format!(r#"<!doctype html><meta name=referrer content=origin><title>Continue sign-in</title><p>Opening Duluka Account…</p><script nonce="{csp}">const proof=location.hash.slice(1);history.replaceState(null,'','/');fetch('/start',{{method:'POST',headers:{{'Content-Type':'application/json'}},body:JSON.stringify({{proof}})}}).then(async r=>{{if(r.ok)location.replace(await r.text());else document.querySelector('p').textContent='Sign-in expired or was not accepted.'}}).catch(()=>{{document.querySelector('p').textContent='Sign-in unavailable.'}})</script>"#,csp=self.csp)
  }else if line=="POST /start HTTP/1.1"&&headers.get("origin")==Some(&format!("http://{}",self.address()))&&headers.get("content-type").map(String::as_str)==Some("application/json"){
   let v:Value=serde_json::from_slice(&body).ok()?;
   if self.started||v.as_object()?.len()!=1||v["proof"].as_str()!=Some(&self.launch_token){respond(&mut stream,"403 Forbidden","",&self.csp);return None}
   self.started=true;self.launch.clone()}else if line=="GET /return HTTP/1.1"&&body.is_empty(){
   format!(r#"<!doctype html><meta name=referrer content=no-referrer><title>Return to Launcher</title><p id="message">Returning to launcher…</p><script nonce="{nonce}">const p=new URLSearchParams(location.hash.slice(1));history.replaceState(null,'','/return');const o=Object.fromEntries(p);fetch('/complete',{{method:'POST',headers:{{'Content-Type':'application/json'}},body:JSON.stringify(o)}}).then(r=>{{document.getElementById('message').textContent=r.ok?'You may close this tab.':'Sign-in expired or was not accepted.'}}).catch(()=>{{document.getElementById('message').textContent='Sign-in unavailable.'}})</script>"#,nonce=self.csp)
  }else if line=="POST /complete HTTP/1.1"&&headers.get("origin")==Some(&format!("http://{}",self.address()))&&headers.get("content-type").map(String::as_str)==Some("application/json"){
   let v:Value=serde_json::from_slice(&body).ok()?;let o=v.as_object()?;
   if !self.started||o.len()!=3||v["state"].as_str()!=Some(&self.state)||v["nonce"].as_str()!=Some(&self.nonce){respond(&mut stream,"403 Forbidden","",&self.csp);return None}
   if let Some(code)=v["code"].as_str().filter(|s|!s.is_empty()&&s.len()<=4096&&!s.chars().any(char::is_control)) {outcome=Some(Outcome::Code(self.state.clone(),code.to_owned()));}
   else if v["error"]=="access_denied"{outcome=Some(Outcome::Cancelled)}else{respond(&mut stream,"403 Forbidden","",&self.csp);return None}
   "Accepted".to_owned()
  }else{respond(&mut stream,"404 Not Found","",&self.csp);return None};
  respond(&mut stream,"200 OK",&html,&self.csp);outcome
 }
}
fn respond(stream:&mut TcpStream,status:&str,body:&str,nonce:&str){let header=format!("HTTP/1.1 {status}\r\nContent-Length: {}\r\nContent-Type: text/html; charset=utf-8\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nContent-Security-Policy: default-src 'none'; script-src 'nonce-{nonce}'; connect-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'none'\r\nConnection: close\r\n\r\n",body.len());let _=stream.write_all(header.as_bytes());let _=stream.write_all(body.as_bytes());}
fn parse(stream:&mut TcpStream)->Option<(String,std::collections::HashMap<String,String>,Vec<u8>)>{
 let until=Instant::now()+Duration::from_secs(1);let mut data=Vec::new();let mut b=[0u8;1024];let head;
 loop{if Instant::now()>until||data.len()>=MAX{return None}let n=stream.read(&mut b).ok()?;if n==0{return None}data.extend_from_slice(&b[..n]);if let Some(i)=data.windows(4).position(|w|w==b"\r\n\r\n"){head=i+4;break}}
 let text=std::str::from_utf8(&data[..head]).ok()?;let mut lines=text.split("\r\n");let line=lines.next()?.to_owned();let mut headers=std::collections::HashMap::new();
 for l in lines{if l.is_empty(){break}let(k,v)=l.split_once(':')?;let k=k.to_ascii_lowercase();if headers.insert(k,v.trim().to_owned()).is_some(){return None}}
 if headers.contains_key("transfer-encoding"){return None}let len=headers.get("content-length").map(|v|v.parse::<usize>().ok()).unwrap_or(Some(0))?;
 if len>MAX||data.len()-head>len{return None}while data.len()-head<len{if Instant::now()>until{return None}let n=stream.read(&mut b).ok()?;if n==0{return None}data.extend_from_slice(&b[..n]);if data.len()-head>len{return None}}Some((line,headers,data.split_off(head)))
}

#[cfg(test)]mod tests{
 use super::*;
 fn fixture()->Relay{Relay::start(Provider::Github,ProviderLogin{authorization_url:"https://github.com/login/oauth/authorize?fixture=1".into(),state:"fixture_state".into(),expires_in_minutes:1}).unwrap()}
 fn request(relay:&mut Relay,method:&str,path:&str,payload:Option<Value>)->(String,Option<Outcome>){
  let addr=relay.address();let body=payload.map(|p|p.to_string()).unwrap_or_default();let wire=format!("{method} {path} HTTP/1.1\r\nHost: {addr}\r\nOrigin: http://{addr}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",body.len());
  let mut stream=TcpStream::connect(addr).unwrap();stream.set_read_timeout(Some(Duration::from_secs(5))).unwrap();stream.write_all(wire.as_bytes()).unwrap();let got=relay.poll();let mut response=String::new();stream.read_to_string(&mut response).unwrap();(response,got)
 }
 #[test]fn relay_fragment_start_and_callback_correlated(){
  let mut r=fixture();let token=r.launch_token.clone();let nonce=r.nonce.clone();let state=r.state.clone();
  assert!(r.view()["browserUrl"].as_str().unwrap().ends_with(&format!("/#{token}")));
  let (root,_)=request(&mut r,"GET","/",None);assert!(root.starts_with("HTTP/1.1 200"));assert!(!root.contains(&token));assert!(!root.contains(&nonce));assert!(!root.contains("github.com"));
  let (bad,_)=request(&mut r,"POST","/start",Some(json!({"proof":"wrong"})));assert!(bad.starts_with("HTTP/1.1 403"));
  let (start,_)=request(&mut r,"POST","/start",Some(json!({"proof":token})));assert!(start.starts_with("HTTP/1.1 200"));assert!(start.contains("https://duluka-community.pages.dev/auth/desktop/start/"));assert!(start.contains(&nonce));
  let (again,_)=request(&mut r,"POST","/start",Some(json!({"proof":token})));assert!(again.starts_with("HTTP/1.1 403"));
  let (bad,got)=request(&mut r,"POST","/complete",Some(json!({"state":state,"nonce":"wrong","code":"fixture"})));assert!(bad.starts_with("HTTP/1.1 403"));assert!(got.is_none());
  let (ok,got)=request(&mut r,"POST","/complete",Some(json!({"state":state,"nonce":nonce,"code":"fixture"})));assert!(ok.starts_with("HTTP/1.1 200"));assert!(matches!(got,Some(Outcome::Code(_,c)) if c=="fixture"));
 }
}

