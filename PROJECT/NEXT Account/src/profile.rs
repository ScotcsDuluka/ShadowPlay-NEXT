//! Read-only presentation adapter for the real Duluka Account/Community API.
//! Identity and authorization are never derived from profile or cosmetic data.
use serde_json::{json,Value};
use sha2::{Digest,Sha256};
use base64::{engine::general_purpose::STANDARD,Engine};
const IMAGE_LIMIT:u64=2*1024*1024;
const MOTION_LIMIT:u64=12*1024*1024;
pub const ACCOUNT_ROUTE:&str="/v1/account/me?media=1";
#[derive(Debug,PartialEq,Eq)]
pub enum ProfileError{InvalidAccount,InvalidCommunity,SessionRejected}
#[derive(Debug,Clone,PartialEq,Eq)]
pub enum CommunityState{Off,NotMember,Unavailable,Active}
#[derive(Debug,Clone)]
pub struct AccountProfile{pub id:String,pub display_name:String,pub username:Option<String>,pub avatar:Option<Value>,pub created_at:Option<String>}
fn text(v:&Value,k:&str,max:usize)->Option<String>{v.get(k)?.as_str().filter(|s|s.chars().count()<=max&&!s.contains('\0')).map(str::to_owned)}
fn trimmed(v:&Value,k:&str,max:usize)->Option<String>{text(v,k,max).map(|s|s.trim().to_owned()).filter(|s|!s.is_empty())}
fn valid_id(s:&str)->bool{!s.is_empty()&&s.len()<=128&&s.bytes().all(|b|b.is_ascii_alphanumeric()||b==b'_'||b==b'-')}
fn hash_ok(s:&str)->bool{s.len()==64&&s.bytes().all(|b|b.is_ascii_hexdigit()&&!b.is_ascii_uppercase())}
fn envelope(v:&Value)->Option<&Value>{if v.get("ok")?.as_bool()?{v.get("resource").filter(|x|x.is_object())}else{None}}
fn media_ref(v:&Value,expected:&str,motion:bool)->Option<Value>{
    let hash=v.get("hash")?.as_str()?;let mime=v.get("mime")?.as_str()?;let bytes=v.get("bytes")?.as_u64()?;let path=v.get("path")?.as_str()?;
    let valid=match mime{"image/png"|"image/jpeg"|"image/webp"|"image/gif"=>bytes>0&&bytes<=IMAGE_LIMIT,"video/mp4" if motion=>bytes>0&&bytes<=MOTION_LIMIT,_=>false};
    if !valid||!hash_ok(hash)||path!=format!("{expected}?hash={hash}"){return None}
    Some(json!({"hash":hash,"mime":mime,"bytes":bytes,"path":path}))
}
/// The server's media hash is SHA-256 over the canonical data URL, not raw bytes.
/// Verify type/size/hash before giving data to a native UI.
pub fn media_bytes_valid(reference:&Value,mime:&str,bytes:&[u8])->bool{
    if reference.get("mime").and_then(Value::as_str)!=Some(mime)||reference.get("bytes").and_then(Value::as_u64)!=Some(bytes.len() as u64)||bytes.len()>MOTION_LIMIT as usize{return false}
    let mut h=Sha256::new();h.update(format!("data:{mime};base64,"));h.update(STANDARD.encode(bytes));
    format!("{:x}",h.finalize())==reference.get("hash").and_then(Value::as_str).unwrap_or("")
}
pub fn read_account(status:u16,response:&Value)->Result<AccountProfile,ProfileError>{
    if matches!(status,401|403){return Err(ProfileError::SessionRejected)}
    if status!=200{return Err(ProfileError::InvalidAccount)}
    let v=envelope(response).ok_or(ProfileError::InvalidAccount)?;
    let id=text(v,"accountId",128).filter(|x|valid_id(x)).ok_or(ProfileError::InvalidAccount)?;
    let username=trimmed(v,"username",64);
    let display_name=trimmed(v,"displayName",128).or_else(||username.clone()).unwrap_or_else(||"Duluka member".into());
    let avatar=v.get("profileMedia").and_then(|m|media_ref(m,"/v1/community/avatar-media/account",false));
    Ok(AccountProfile{id,display_name,username,avatar,created_at:text(v,"createdAt",64)})
}
#[derive(Debug,Clone)]
pub struct ProfileSnapshot {pub account:AccountProfile,pub community_state:CommunityState,pub presentation:Value}
impl ProfileSnapshot{
 pub fn public_view(&self)->Value{json!({"accountId":self.account.id,"source":match self.community_state{CommunityState::Active=>"community",_=>"duluka"},"community":match self.community_state{CommunityState::Off=>"off",CommunityState::NotMember=>"not_member",CommunityState::Unavailable=>"unavailable",CommunityState::Active=>"active"},"profile":self.presentation})}
}
fn baseline(account:&AccountProfile,community_state:CommunityState)->ProfileSnapshot{
 let presentation=json!({"displayName":account.display_name,"username":account.username,"avatarMedia":account.avatar,"memberSince":account.created_at,"bannerMedia":null,"bannerMotion":null,"bannerMotionMedia":null,"bannerVariantMedia":{},"cosmetics":{"frame":"none","badge":"none","theme":"none"}});
 ProfileSnapshot{account:account.clone(),community_state,presentation}
}
pub fn community_route(id:&str,enabled:bool)->Option<String>{
 #[cfg(feature="community")]{if enabled&&valid_id(id){return Some(format!("/v1/community/profiles/{id}?media=1"))}}
 let _=(id,enabled);None
}
/// A Community profile always returns a default self-row; only published:true proves actual membership.
/// Missing profile, disabled module, or unavailable Community reads never fabricate decorations.
pub fn resolve_profile(account:&AccountProfile,enabled:bool,community:Option<(u16,&Value)>)->Result<ProfileSnapshot,ProfileError>{
 if !enabled||!cfg!(feature="community"){return Ok(baseline(account,CommunityState::Off))}
 #[cfg(feature="community")]{
 let Some((status,response))=community else{return Ok(baseline(account,CommunityState::Unavailable))};
 if matches!(status,401|403){return Err(ProfileError::SessionRejected)}
 if status==404{return Ok(baseline(account,CommunityState::NotMember))}
 if status!=200{return Ok(baseline(account,CommunityState::Unavailable))}
 let p=envelope(response).ok_or(ProfileError::InvalidCommunity)?;
 if p.get("owner").and_then(Value::as_str)!=Some(account.id.as_str()){return Err(ProfileError::InvalidCommunity)}
 match p.get("published").and_then(Value::as_bool){Some(false)=>return Ok(baseline(account,CommunityState::NotMember)),Some(true)=>{},None=>return Err(ProfileError::InvalidCommunity)}
 let mut out=baseline(account,CommunityState::Active);
 let v=out.presentation.as_object_mut().unwrap();
 let n=trimmed(p,"author",128).filter(|s|s!="Duluka member").or_else(||trimmed(p,"username",64)).unwrap_or_else(||account.display_name.clone());
 v.insert("displayName".into(),json!(n));
 if let Some(username)=trimmed(p,"username",64){v.insert("username".into(),json!(username));}
 for (field,max) in [("bio",4096),("pronouns",100),("status",40),("effectiveStatus",40),("statusText",256),("memberSince",64)]{if let Some(s)=text(p,field,max){v.insert(field.into(),json!(s));}}
 if let Some(s)=text(p,"accent",7).filter(|s|s.starts_with('#')&&s.len()==7&&s[1..].bytes().all(|b|b.is_ascii_hexdigit())){v.insert("accent".into(),json!(s));}
 for f in ["followers","following"]{if let Some(n)=p.get(f).and_then(Value::as_u64){v.insert(f.into(),json!(n));}}
 let prefix=format!("/v1/community/profile-media/{}/",account.id);
 if let Some(m)=p.get("avatarMedia").and_then(|m|media_ref(m,&format!("{prefix}avatar"),false)){v.insert("avatarMedia".into(),m);}
 for (field,kind,motion) in [("bannerMedia","banner",false),("bannerMotionMedia","motion",true)]{
  if let Some(m)=p.get(field).and_then(|m|media_ref(m,&format!("{prefix}{kind}"),motion)){v.insert(field.into(),m);}
 }
 if v.get("bannerMotionMedia").is_some_and(|m|!m.is_null()){
   if let Some(motion)=p.get("bannerMotion").and_then(validate_motion){v.insert("bannerMotion".into(),motion);}
 }
 let mut variants=serde_json::Map::new();
 if let Some(m)=p.get("bannerVariantMedia").and_then(Value::as_object){for surface in ["topbar","post","messenger","friends","profile"]{if let Some(refv)=m.get(surface).and_then(|r|media_ref(r,&format!("{prefix}banner-{surface}"),false)){variants.insert(surface.into(),refv);}}}
 v.insert("bannerVariantMedia".into(),Value::Object(variants));
 if let Some(c)=p.get("cosmetics"){
  let cosmetic=|f:&str|trimmed(c,f,256).filter(|s|s.bytes().all(|b|b.is_ascii_alphanumeric()||b==b'-'||b==b'_')).unwrap_or_else(||"none".into());
  v.insert("cosmetics".into(),json!({"frame":cosmetic("frame"),"badge":cosmetic("badge"),"theme":cosmetic("theme")}));
 }
 return Ok(out)
 }
 #[cfg(not(feature="community"))]{let _=community;Ok(baseline(account,CommunityState::Off))}
}
#[cfg(feature="community")]
fn validate_motion(v:&Value)->Option<Value>{
 // Copy only bounded numeric/boolean presentation options, not src, CSS, or code.
 let n=|k:&str,min:f64,max:f64|v.get(k).and_then(Value::as_f64).filter(|x|x.is_finite()&&*x>=min&&*x<=max);
 let start=n("start",0.,120.)?;let end=n("end",0.,120.)?;if end<start||end-start>30.001{return None}
 let zoom=n("zoom",1.,3.)?;let x=n("x",-1.,1.)?;let y=n("y",-1.,1.)?;let speed=n("speed",0.5,2.)?;
 let mut out=json!({"start":start,"end":end,"zoom":zoom,"x":x,"y":y,"speed":speed,"enabled":v.get("enabled")?.as_bool()?,"autoplay":v.get("autoplay")?.as_bool()?,"loop":v.get("loop")?.as_bool()?});
 if let Some(chapters)=v.get("chapters").and_then(Value::as_array){let list:Vec<_>=chapters.iter().take(32).filter_map(|c|{let a=c.get("start")?.as_f64()?;let b=c.get("end")?.as_f64()?;let t=text(c,"title",100)?;if a<0.||b<a||b>120.{return None}Some(json!({"start":a,"end":b,"title":t}))}).collect();out["chapters"]=json!(list);}
 if let Some(frames)=v.get("frames").and_then(Value::as_object){let mut safe=serde_json::Map::new();for surface in ["topbar","post","messenger","friends","profile"]{if let Some(f)=frames.get(surface){let num=|k:&str,min:f64,max:f64|f.get(k).and_then(Value::as_f64).filter(|x|x.is_finite()&&*x>=min&&*x<=max);
   if let (Some(r),Some(x),Some(y),Some(z))=(text(f,"ratio",16).filter(|s|s.bytes().all(|b|b.is_ascii_digit()||b==b':'||b==b'/')),num("x",-1.,1.),num("y",-1.,1.),num("zoom",1.,3.)){safe.insert(surface.into(),json!({"ratio":r,"x":x,"y":y,"zoom":z}));}}} out["frames"]=Value::Object(safe);}
 Some(out)
}
#[cfg(test)]mod tests{
 use super::*;
 fn account()->AccountProfile{read_account(200,&json!({"ok":true,"resource":{"accountId":"duluka_acc_test","displayName":"Duluka Basic","username":"basic","createdAt":"2026-01-01","profileMedia":null}})).unwrap()}
 #[test]fn fallback_when_off(){let p=resolve_profile(&account(),false,None).unwrap();assert_eq!(p.community_state,CommunityState::Off);assert_eq!(p.presentation["displayName"],"Duluka Basic");assert!(community_route("duluka_acc_test",false).is_none())}
 #[cfg(feature="community")]#[test]fn unpublished_own_profile_falls_back(){let v=json!({"ok":true,"resource":{"owner":"duluka_acc_test","published":false,"author":"Community","cosmetics":{"frame":"spark"}}});let p=resolve_profile(&account(),true,Some((200,&v))).unwrap();assert_eq!(p.community_state,CommunityState::NotMember);assert_eq!(p.presentation["cosmetics"]["frame"],"none")}
 #[cfg(feature="community")]#[test]fn community_uses_actual_profile_and_safe_media(){let id="duluka_acc_test";let hash="a".repeat(64);let v=json!({"ok":true,"resource":{"owner":id,"published":true,"author":"Creator","username":"creator","bannerMedia":{"hash":hash,"bytes":100,"mime":"image/webp","path":format!("/v1/community/profile-media/{id}/banner?hash={hash}")},"avatarMedia":{"hash":hash,"bytes":100,"mime":"image/webp","path":"https://evil.invalid/avatar"},"cosmetics":{"frame":"cf2-abc","badge":"maker","theme":"neon"},"status":"online","bio":"Test"}});let p=resolve_profile(&account(),true,Some((200,&v))).unwrap();assert_eq!(p.presentation["displayName"],"Creator");assert_eq!(p.presentation["cosmetics"]["badge"],"maker");assert!(p.presentation["avatarMedia"].is_null());assert_eq!(p.presentation["bannerMedia"]["bytes"],100);assert_eq!(community_route(id,true).unwrap(),"/v1/community/profiles/duluka_acc_test?media=1")}
 #[cfg(feature="community")]#[test]fn rejects_other_identity_and_auth_errors(){let v=json!({"ok":true,"resource":{"owner":"someone_else","published":true}});assert_eq!(resolve_profile(&account(),true,Some((200,&v))).unwrap_err(),ProfileError::InvalidCommunity);assert_eq!(resolve_profile(&account(),true,Some((401,&Value::Null))).unwrap_err(),ProfileError::SessionRejected)}
 #[test]fn bytes_hash_is_canonical_data_url(){let b=b"sample";let mime="image/png";let hash=format!("{:x}",Sha256::digest(format!("data:{mime};base64,{}",STANDARD.encode(b))));let r=json!({"hash":hash,"bytes":b.len(),"mime":mime});assert!(media_bytes_valid(&r,mime,b));assert!(!media_bytes_valid(&r,mime,b"tamper"))}
}
