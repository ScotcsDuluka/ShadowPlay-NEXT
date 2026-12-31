use super::*;

fn valid_id(s:&str)->bool{s.len()==32&&s.bytes().all(|b|b.is_ascii_digit()||(b'a'..=b'f').contains(&b))}
fn valid_message(s:&str)->bool{
 let text=s.trim();let chars=text.chars().count();(3..=2000).contains(&chars)&&text.len()<=8000&&!text.chars().any(|c|c.is_control()&&!matches!(c,'\t'|'\r'|'\n'))
}
impl<T:AccountTransport> Client<T>{
 /// This API only uses an already-verified in-memory session; never restores or
 /// forwards tokens through the renderer. Return only the allowlisted receipt.
 fn feedback_request(&mut self, method:&str,route:&str,body:Option<&Value>)->Result<Value,ClientError>{
   let session=self.session.as_ref().ok_or(ClientError::Invalid)?;
   if self.profile.as_ref().is_none_or(|p|p.account.id!=session.account){return Err(ClientError::Invalid)}
   let r=self.transport.request(method,route,body,Some(&session.token))?;
   if matches!(r.status,401|403){self.session=None;self.profile=None;self.media_cache.clear();}
   response(r)
 }
 pub fn feedback_status(&mut self)->Result<Value,ClientError>{
   let v=self.feedback_request("GET","/v1/account/feedback/status",None)?;
   let configured=v.get("configured").and_then(Value::as_bool).ok_or(ClientError::Invalid)?;
   if configured&&v.get("delivery").and_then(Value::as_str)!=Some("online"){return Err(ClientError::Invalid)}
   Ok(json!({"configured":configured,"delivery":if configured{Some("online")}else{None}}))
 }
 pub fn submit_feedback(&mut self,submission_id:&str,category:&str,message:&str,consent:bool)->Result<Value,ClientError>{
   if !consent||!valid_id(submission_id)||!matches!(category,"general"|"bug"|"feature")||!valid_message(message){return Err(ClientError::Invalid)}
   let v=self.feedback_request("POST","/v1/account/feedback",Some(&json!({"submissionId":submission_id,"category":category,"message":message.trim(),"consent":true})))?;
   if v.get("accepted").and_then(Value::as_bool)!=Some(true)||v.get("submissionId").and_then(Value::as_str)!=Some(submission_id)||v.get("delivery").and_then(Value::as_str)!=Some("online"){return Err(ClientError::Invalid)}
   let created=v.get("createdAt").and_then(Value::as_i64).filter(|x|*x>0).ok_or(ClientError::Invalid)?;
   let duplicate=v.get("duplicate").and_then(Value::as_bool).ok_or(ClientError::Invalid)?;
   Ok(json!({"accepted":true,"delivery":"online","submissionId":submission_id,"createdAt":created,"duplicate":duplicate}))
 }
}
#[cfg(test)]mod tests{
 use super::*;use crate::transport::Reply;use std::sync::Mutex;
 const ID:&str="0123456789abcdef0123456789abcdef";
 struct Mock(Mutex<Vec<(String,u16,Value)>>);
 impl AccountTransport for Mock{fn request(&self,method:&str,path:&str,body:Option<&Value>,bearer:Option<&str>)->Result<Reply,NetworkError>{
  let (p,status,resource)=self.0.lock().unwrap().remove(0);assert_eq!(p,path);assert_eq!(bearer,Some("duluka_st_fixture"));
  if path.ends_with("/status"){assert_eq!(method,"GET");assert!(body.is_none())}else{assert_eq!(method,"POST");assert_eq!(body.unwrap(),&json!({"submissionId":ID,"category":"bug","message":"fixture text","consent":true}))}
  Ok(Reply{status,json:json!({"ok":true,"resource":resource})})
 }}
 fn client(q:Vec<(String,u16,Value)>,verified:bool)->Client<Mock>{
  let mut c=Client::new(Mock(Mutex::new(q)),false);
  c.session=Some(Session{token:"duluka_st_fixture".into(),account:"duluka_acc_fixture".into(),device:"duluka_dev_fixture".into()});
  if verified{let a=profile::read_account(200,&json!({"ok":true,"resource":{"accountId":"duluka_acc_fixture","displayName":"Fixture"}})).unwrap();c.profile=Some(profile::resolve_profile(&a,false,None).unwrap());}
  c
 }
 #[test]fn feedback_verified_only_and_allowlisted_receipt(){
  let mut c=client(vec![("/v1/account/feedback/status".into(),200,json!({"configured":true,"delivery":"online","secret":"bad"})),("/v1/account/feedback".into(),200,json!({"accepted":true,"delivery":"online","submissionId":ID,"createdAt":123,"duplicate":false,"token":"bad"}))],true);
  let status=c.feedback_status().unwrap();assert_eq!(status,json!({"configured":true,"delivery":"online"}));
  let result=c.submit_feedback(ID,"bug"," fixture text ",true).unwrap();assert_eq!(result,json!({"accepted":true,"delivery":"online","submissionId":ID,"createdAt":123,"duplicate":false}));assert!(!c.snapshot().to_string().contains("fixture text"));
 }
 #[test]fn feedback_no_session_or_invalid_payload_no_transport(){
  let mut c=client(vec![],false);assert!(c.feedback_status().is_err());assert!(c.submit_feedback(ID,"bug","fixture text",true).is_err());
  let mut c=client(vec![],true);assert!(c.submit_feedback(ID,"bug","fixture text",false).is_err());assert!(c.submit_feedback("../bad","bug","fixture text",true).is_err());assert!(c.submit_feedback(ID,"other","fixture text",true).is_err());assert!(c.submit_feedback(ID,"bug","\0 fixture",true).is_err());
 }
 #[test]fn feedback_wrong_receipt_and_revoked_session(){
  let mut c=client(vec![("/v1/account/feedback".into(),200,json!({"accepted":true,"delivery":"online","submissionId":"wrong","createdAt":123,"duplicate":false})),("/v1/account/feedback/status".into(),401,json!({}))],true);
  assert!(c.submit_feedback(ID,"bug","fixture text",true).is_err());assert!(c.feedback_status().is_err());assert_eq!(c.snapshot()["state"],"signed_out");assert!(c.feedback_status().is_err());
 }
}
