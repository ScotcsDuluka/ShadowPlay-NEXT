use super::*;

#[derive(Clone,Copy,PartialEq,Eq,Debug)]
pub enum Provider { Github, Google, Discord }
impl Provider {
    pub fn key(self)-> &'static str { match self { Self::Github=>"github",Self::Google=>"google",Self::Discord=>"discord" } }
    fn authorize(self)-> &'static str { match self { Self::Github=>"https://github.com/login/oauth/authorize",Self::Google=>"https://accounts.google.com/o/oauth2/v2/auth",Self::Discord=>"https://discord.com/oauth2/authorize" } }
}
pub(super) struct ProviderPending {
    provider: Provider, state: String, device_key: String, until: std::time::Instant,
}
pub struct ProviderLogin { pub authorization_url:String, pub state:String, pub expires_in_minutes:u64 }
pub enum ProviderCompletion { SignedIn, SetupRequired }
pub struct NativeRegistration<'a> {
    pub username: &'a str, pub password: &'a str, pub device_name: &'a str, pub device_key: &'a str,
    pub email: Option<&'a str>, pub email_proof: Option<&'a str>, pub birth_date: &'a str,
    pub legal_version: &'a str, pub turnstile_token: &'a str,
}
fn bounded(s:&str,min:usize,max:usize)->bool { (min..=max).contains(&s.len())&&!s.chars().any(char::is_control) }
fn device(name:&str,key:&str)->bool {bounded(name,1,64)&&key.len()==43&&safe_id(key)}
fn decode_query(s:&str)->Option<String>{
    let b=s.as_bytes(); let mut out=Vec::new(); let mut i=0;
    while i<b.len(){ if b[i]==b'%' { if i+2>=b.len(){return None} let h=|c:u8| (c as char).to_digit(16).map(|v|v as u8); out.push(h(b[i+1])?*16+h(b[i+2])?); i+=3; } else { out.push(if b[i]==b'+'{b' '}else{b[i]}); i+=1; } }
    let text=String::from_utf8(out).ok()?; if text.chars().any(char::is_control){None}else{Some(text)}
}
fn validate_authorization(provider:Provider,url:&str,state:&str)->bool{
    if url.len()>4096||url.contains(['#','\\'])||url.chars().any(|c|c.is_whitespace()||c.is_control()){return false}
    let Some((base,query))=url.split_once('?') else{return false};if base!=provider.authorize(){return false}
    if state.len()!=("duluka_state_community_".len()+43)||!state.starts_with("duluka_state_community_")||!safe_id(state){return false}
    let mut params=std::collections::HashMap::new();
    for part in query.split('&'){let Some((k,v))=part.split_once('=')else{return false};let (Some(k),Some(v))=(decode_query(k),decode_query(v))else{return false};if params.insert(k,v).is_some(){return false}}
    let callback=format!("https://duluka-community.pages.dev/auth/{}/callback",provider.key());
    let studio="https://duluka-studios.pages.dev/auth/github/callback";
    params.get("state").map(String::as_str)==Some(state)&&params.get("redirect_uri").is_some_and(|v|v.trim_end_matches('/')==callback||(provider==Provider::Github&&v.trim_end_matches('/')==studio))
}
impl<T:AccountTransport> Client<T>{
    pub(super) fn establish_native_session(&mut self,value:&Value)->Result<(),ClientError>{
        let token=field(value,"sessionToken",1024)?;let account=field(value,"accountId",128)?;let device=field(value,"deviceId",128)?;
        if token.len()<=10||!token.starts_with("duluka_st_")||!safe_id(&token)||!account.starts_with("duluka_acc_")||!safe_id(&account)||!device.starts_with("duluka_dev_")||!safe_id(&device){return Err(ClientError::Invalid)}
        self.media_cache.clear();self.session=Some(Session{token,account,device});self.profile=None;self.cancel();
        if let Err(e)=self.refresh(){self.session=None;self.profile=None;return Err(e)} Ok(())
    }
    pub fn login_native(&mut self,username:&str,password:&str,device_name:&str,device_key:&str)->Result<(),ClientError>{
        if self.session.is_some()||!bounded(username,1,254)||!bounded(password,8,512)||!device(device_name,device_key){return Err(ClientError::Invalid)}
        self.cancel();
        let value=response(self.transport.request("POST","/v1/auth/login",Some(&json!({"username":username.trim(),"password":password,"deviceName":device_name,"deviceKey":device_key})),None)?)?;
        self.establish_native_session(&value)
    }
    pub fn request_password_reset(&self,username_or_email:&str,language:&str)->Result<(),ClientError>{
        if !bounded(username_or_email,1,254)||!bounded(language,1,32){return Err(ClientError::Invalid)}
        let val=response(self.transport.request("POST","/v1/auth/password/reset-request",Some(&json!({"usernameOrEmail":username_or_email.trim(),"language":language})),None)?)?;
        if val.get("sent").and_then(Value::as_bool)!=Some(true){return Err(ClientError::Invalid)} Ok(())
    }
    pub fn send_registration_email(&self,email:&str,language:&str)->Result<Value,ClientError>{
        if !bounded(email,3,254)||!email.contains('@')||!bounded(language,1,32){return Err(ClientError::Invalid)}
        let v=response(self.transport.request("POST","/v1/auth/registration-email/send",Some(&json!({"email":email.trim(),"language":language})),None)?)?;
        let challenge=field(&v,"challengeId",83)?;let expires=v.get("expiresInSeconds").and_then(Value::as_u64).filter(|n|*n<=600&&*n>0).ok_or(ClientError::Invalid)?;
        let resend=v.get("resendInSeconds").and_then(Value::as_u64).filter(|n|*n<=600).ok_or(ClientError::Invalid)?;
        Ok(json!({"challengeId":challenge,"expiresInSeconds":expires,"resendInSeconds":resend}))
    }
    pub fn verify_registration_email(&self,email:&str,challenge_id:&str,code:&str)->Result<Value,ClientError>{
        if !bounded(email,3,254)||!email.contains('@')||!bounded(challenge_id,1,83)||code.len()!=6||!code.bytes().all(|b|b.is_ascii_digit()){return Err(ClientError::Invalid)}
        let v=response(self.transport.request("POST","/v1/auth/registration-email/verify",Some(&json!({"email":email.trim(),"challengeId":challenge_id,"code":code})),None)?)?;
        let proof=field(&v,"proof",96)?;let expires=v.get("expiresInSeconds").and_then(Value::as_u64).filter(|n|*n<=1200&&*n>0).ok_or(ClientError::Invalid)?;
        Ok(json!({"proof":proof,"expiresInSeconds":expires}))
    }
    pub fn register_native(&mut self,r:&NativeRegistration<'_>)->Result<(),ClientError>{
        if self.session.is_some()||!bounded(r.username,3,32)||!bounded(r.password,8,512)||!device(r.device_name,r.device_key)||!bounded(r.birth_date,10,10)||!bounded(r.legal_version,1,128)||!bounded(r.turnstile_token,1,4096)||r.email.is_some()!=r.email_proof.is_some()||r.email.is_some_and(|s|!bounded(s,3,254)||!s.contains('@'))||r.email_proof.is_some_and(|s|!bounded(s,1,96)){return Err(ClientError::Invalid)}
        self.cancel();
        let v=response(self.transport.request("POST","/v1/auth/register",Some(&json!({"username":r.username,"password":r.password,"deviceName":r.device_name,"deviceKey":r.device_key,"email":r.email,"emailProof":r.email_proof,"birthDate":r.birth_date,"legalVersion":r.legal_version,"turnstileToken":r.turnstile_token})),None)?)?;
        self.establish_native_session(&v)
    }
    pub fn begin_provider_login(&mut self,provider:Provider,device_name:&str,device_key:&str)->Result<ProviderLogin,ClientError>{
        if self.session.is_some()||!device(device_name,device_key){return Err(ClientError::Invalid)}
        self.cancel();
        let path=format!("/v1/auth/{}/start",provider.key());
        let v=response(self.transport.request("POST",&path,Some(&json!({"mode":"web","deviceName":device_name,"deviceKey":device_key})),None)?)?;
        let authorization_url=field(&v,"authorizationUrl",4096)?;let state=field(&v,"state",128)?;
        let expires_in_minutes=v.get("expiresInMinutes").and_then(Value::as_u64).filter(|n|*n<=10&&*n>0).ok_or(ClientError::Invalid)?;
        if !validate_authorization(provider,&authorization_url,&state){return Err(ClientError::Invalid)}
        self.provider_pending=Some(ProviderPending{provider,state:state.clone(),device_key:device_key.to_owned(),until:std::time::Instant::now()+std::time::Duration::from_secs(expires_in_minutes*60)});
        Ok(ProviderLogin{authorization_url,state,expires_in_minutes})
    }
    pub fn complete_provider_login(&mut self,provider:Provider,state:&str,code:&str)->Result<ProviderCompletion,ClientError>{
        let p=self.provider_pending.as_ref().ok_or(ClientError::Invalid)?;
        if self.session.is_some()||p.provider!=provider||p.state!=state||std::time::Instant::now()>p.until||!bounded(code,1,4096){return Err(ClientError::Invalid)}
        let p=self.provider_pending.take().ok_or(ClientError::Invalid)?;
        let path=format!("/v1/auth/{}/callback",provider.key());
        let v=response(self.transport.request("POST",&path,Some(&json!({"state":state,"code":code,"deviceKey":p.device_key})),None)?)?;
        if v.get("setupRequired").and_then(Value::as_bool)==Some(true){
            // A setup token is not a session, and must never be returned in a public snapshot.
            // Native caller should link out to hosted first-time setup.
            return Ok(ProviderCompletion::SetupRequired)
        }
        self.establish_native_session(&v)?;Ok(ProviderCompletion::SignedIn)
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    use crate::transport::{Reply,NetworkError};
    use std::sync::Mutex;
    struct Mock(Mutex<Vec<(&'static str,Value)>>);
    impl AccountTransport for Mock{
        fn request(&self,_:&str,path:&str,body:Option<&Value>,bearer:Option<&str>)->Result<Reply,NetworkError>{
            let (wanted,resource)=self.0.lock().unwrap().remove(0);assert_eq!(wanted,path);
            if path=="/v1/auth/login"{assert_eq!(body.unwrap()["username"],"user@example.com");assert_eq!(body.unwrap()["password"],"TestPassword");assert!(bearer.is_none());}
            if path==profile::ACCOUNT_ROUTE{assert_eq!(bearer,Some("duluka_st_testsecret"));}
            if path.ends_with("/callback"){assert_eq!(body.unwrap()["code"],"oauth_test_code");assert_eq!(body.unwrap()["deviceKey"],"A".repeat(43));}
            Ok(Reply{status:200,json:json!({"ok":true,"resource":resource})})
        }
    }
    fn session()->Value{json!({"sessionToken":"duluka_st_testsecret","accountId":"duluka_acc_test","deviceId":"duluka_dev_test"})}
    fn me(device:&str)->Value{json!({"accountId":"duluka_acc_test","displayName":"Test","currentDevice":{"deviceId":device}})}
    fn state()->String{format!("duluka_state_community_{}","B".repeat(43))}
    fn start(provider:Provider)->Value{
        json!({"authorizationUrl":format!("{}?state={}&redirect_uri=https%3A%2F%2Fduluka-community.pages.dev%2Fauth%2F{}%2Fcallback",provider.authorize(),state(),provider.key()),"state":state(),"expiresInMinutes":10})
    }
    #[test] fn native_login_verified_before_snapshot(){
        let mut c=Client::new(Mock(Mutex::new(vec![("/v1/auth/login",session()),(profile::ACCOUNT_ROUTE,me("duluka_dev_test"))])),false);
        c.login_native("user@example.com","TestPassword","NEXT",&"A".repeat(43)).unwrap();
        assert_eq!(c.snapshot()["state"],"signed_in");let public=c.snapshot().to_string();assert!(!public.contains("testsecret"));assert!(!public.contains("TestPassword"));
    }
    #[test] fn mismatched_identity_clears_session(){
        let mut c=Client::new(Mock(Mutex::new(vec![("/v1/auth/login",session()),(profile::ACCOUNT_ROUTE,me("duluka_dev_other"))])),false);
        assert_eq!(c.login_native("user@example.com","TestPassword","NEXT",&"A".repeat(43)),Err(ClientError::Invalid));assert_eq!(c.snapshot()["state"],"signed_out");
    }
    #[test] fn oauth_success_nonce_state_validation_and_cancel(){
        let mut c=Client::new(Mock(Mutex::new(vec![("/v1/auth/google/start",start(Provider::Google)),("/v1/auth/google/callback",session()),(profile::ACCOUNT_ROUTE,me("duluka_dev_test"))])),false);
        let login=c.begin_provider_login(Provider::Google,"NEXT",&"A".repeat(43)).unwrap();
        assert_eq!(c.snapshot()["state"],"waiting");assert!(!c.snapshot().to_string().contains(&login.state));
        assert!(c.complete_provider_login(Provider::Discord,&login.state,"oauth_test_code").is_err());
        assert!(c.complete_provider_login(Provider::Google,"wrong","oauth_test_code").is_err());
        assert!(matches!(c.complete_provider_login(Provider::Google,&login.state,"oauth_test_code"),Ok(ProviderCompletion::SignedIn)));
        assert!(c.complete_provider_login(Provider::Google,&login.state,"oauth_test_code").is_err());
        let mut cancel=Client::new(Mock(Mutex::new(vec![("/v1/auth/github/start",start(Provider::Github))])),false);
        let login=cancel.begin_provider_login(Provider::Github,"NEXT",&"A".repeat(43)).unwrap();cancel.cancel();
        assert!(cancel.complete_provider_login(Provider::Github,&login.state,"oauth_test_code").is_err());
    }
    #[test] fn provider_setup_is_not_signed_in(){
        let mut c=Client::new(Mock(Mutex::new(vec![("/v1/auth/discord/start",start(Provider::Discord)),("/v1/auth/discord/callback",json!({"setupRequired":true,"setupToken":"private_setup"}))])),false);
        let login=c.begin_provider_login(Provider::Discord,"NEXT",&"A".repeat(43)).unwrap();
        assert!(matches!(c.complete_provider_login(Provider::Discord,&login.state,"oauth_test_code"),Ok(ProviderCompletion::SetupRequired)));
        assert_eq!(c.snapshot()["state"],"signed_out");assert!(!c.snapshot().to_string().contains("private_setup"));
    }
    #[test] fn provider_url_rejects_wrong_origin_fragment_and_repeated_state(){
        let st=state();let v=start(Provider::Github);let good=v["authorizationUrl"].as_str().unwrap();
        assert!(validate_authorization(Provider::Github,good,&st));
        for bad in [good.replace("github.com","github.com.evil.example"),format!("{good}&state={st}"),format!("{good}#fragment"),good.replace("duluka-community.pages.dev","evil.example"),good.replace("github.com","evil@example.com")] {assert!(!validate_authorization(Provider::Github,&bad,&st));}
    }
    #[test] fn registration_never_sends_without_challenge_or_email_proof(){
        let mut c=Client::new(Mock(Mutex::new(vec![])),false);
        let key="A".repeat(43);let mut r=NativeRegistration{username:"tester",password:"TestPassword",device_name:"NEXT",device_key:&key,email:Some("user@example.com"),email_proof:None,birth_date:"2000-01-01",legal_version:"v1",turnstile_token:""};
        assert_eq!(c.register_native(&r),Err(ClientError::Invalid));r.turnstile_token="example";assert_eq!(c.register_native(&r),Err(ClientError::Invalid));
    }
    #[test] fn reset_and_email_otp_contracts(){
        let c=Client::new(Mock(Mutex::new(vec![("/v1/auth/password/reset-request",json!({"sent":true})),("/v1/auth/registration-email/send",json!({"challengeId":"fixture","expiresInSeconds":600,"resendInSeconds":60})),("/v1/auth/registration-email/verify",json!({"proof":"fixture_proof","expiresInSeconds":1200}))])),false);
        c.request_password_reset("user@example.com","th").unwrap();assert_eq!(c.send_registration_email("user@example.com","th").unwrap()["challengeId"],"fixture");
        assert_eq!(c.verify_registration_email("user@example.com","fixture","123456").unwrap()["proof"],"fixture_proof");
    }
}

