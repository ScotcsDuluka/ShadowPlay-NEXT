use super::*;
const CBT_PATH:&str="/v1/cbt1/me";
fn parse_cbt(status:u16,v:&Value)->Result<Value,ClientError>{
 if status!=200{return Err(ClientError::Rejected(status))}
 if v.get("ok").and_then(Value::as_bool)!=Some(true){return Err(ClientError::Invalid)}
 let application=v.get("application").ok_or(ClientError::Invalid)?;
 if application.is_null(){return Ok(json!({"status":"not_applied"}))}
 if !application.is_object(){return Err(ClientError::Invalid)}
 let state=match application.get("status").and_then(Value::as_str){
  Some("submitted")=>"pending",Some("approved")=>"approved",Some("waitlisted")=>"waitlist",Some("rejected")=>"rejected",_=>return Err(ClientError::Invalid)};
 let mut result=json!({"status":state});
 // Tester access is distinct from application result and not necessarily an invitation.
 if let Some(granted)=application.pointer("/access/granted").and_then(Value::as_bool){result["accessGranted"]=json!(granted)}
 if let Some(invited)=v.get("invited").and_then(Value::as_bool){result["invited"]=json!(invited)}
 Ok(result)
}
impl<T:AccountTransport> Client<T>{
 /// The authoritative CBT v2 website's allowlisted read-only route. The
 /// caller supplies the fixed CBT transport; the browser/renderer never sees the token.
 pub fn cbt_status<U:AccountTransport>(&self,transport:&U)->Result<Value,ClientError>{
  let session=self.session.as_ref().ok_or(ClientError::Invalid)?;
  if self.profile.as_ref().is_none_or(|p|p.account.id!=session.account){return Err(ClientError::Invalid)}
  let r=transport.request("GET",CBT_PATH,None,Some(&session.token))?;
  // CBT backend availability/auth rejection is NOT proof the main Account session
  // was revoked; never clear or overwrite the primary session based on this lane.
  parse_cbt(r.status,&r.json)
 }
}
const CBTTEST_PATH:&str="/v1/cbttest/me";
const CBTTEST_ACK:&str="/v1/cbttest/notification-shown";
fn grant_id(id:&str)->bool{!id.is_empty()&&id.len()<=128&&safe_id(id)}
fn parse_cbttest(status:u16,v:&Value)->Result<Value,ClientError>{
 if status!=200{return Err(ClientError::Rejected(status))}
 let resource=response(crate::transport::Reply{status,json:v.clone()})?;
 if resource["channel"].as_str()!=Some("CBTTEST"){return Err(ClientError::Invalid)}
 let granted=resource["accessGranted"].as_bool().ok_or(ClientError::Invalid)?;
 let mut result=json!({"channel":"CBTTEST","accessGranted":granted});
 if granted {
  if let Some(id)=resource.get("grantId"){let id=id.as_str().filter(|id|grant_id(id)).ok_or(ClientError::Invalid)?;result["grantId"]=json!(id);}
  if let Some(shown)=resource.get("notificationShown"){result["notificationShown"]=json!(shown.as_bool().ok_or(ClientError::Invalid)?);}
 }
 Ok(result)
}
impl<T:AccountTransport> Client<T>{
 fn cbttest_request<U:AccountTransport>(&self,transport:&U,method:&str,path:&str,body:Option<&Value>)->Result<Value,ClientError>{
  let session=self.session.as_ref().ok_or(ClientError::Invalid)?;
  if self.profile.as_ref().is_none_or(|p|p.account.id!=session.account){return Err(ClientError::Invalid)}
  let r=transport.request(method,path,body,Some(&session.token))?;
  parse_cbttest(r.status,&r.json)
 }
 /// Internal account-owner fetch only. The bearer never leaves this HTTPS transport.
 pub fn cbttest_build_lease<U:AccountTransport>(&self,transport:&U,challenge:&Value)->Result<Value,ClientError>{
  if !crate::transport::DulukaHttps::build_challenge(challenge){return Err(ClientError::Invalid)}
  let session=self.session.as_ref().ok_or(ClientError::Invalid)?;
  if self.profile.as_ref().is_none_or(|p|p.account.id!=session.account){return Err(ClientError::Invalid)}
  let path=match challenge["channel"].as_str(){Some("CBTTEST")=>"/v1/cbttest/build-lease",Some("CBT1")=>"/v1/cbt1/build-lease",_=>return Err(ClientError::Invalid)};
  let r=transport.request("POST",path,Some(challenge),Some(&session.token))?;
  let result=response(r)?;
  if result.as_object().is_none_or(|o|o.len()!=2&&!(o.len()==4&&challenge["installId"].is_string())){return Err(ClientError::Invalid)}
  let p=result["payload"].as_str().filter(|v|v.len()<=2048).ok_or(ClientError::Invalid)?;
  let s=result["signature"].as_str().filter(|v|v.len()==86).ok_or(ClientError::Invalid)?;
  let raw=URL_SAFE_NO_PAD.decode(p).map_err(|_|ClientError::Invalid)?;
  if URL_SAFE_NO_PAD.encode(&raw)!=p||URL_SAFE_NO_PAD.decode(s).map_err(|_|ClientError::Invalid)?.len()!=64{return Err(ClientError::Invalid)}
  let signed:Value=serde_json::from_slice(&raw).map_err(|_|ClientError::Invalid)?;
  if signed.as_object().is_none_or(|o|o.len()!=10)||signed["version"]!=2||signed["overlayEnabled"]!=true||signed["accountId"]!=session.account||["nonce","channel","release","packageSha256"].iter().any(|k|signed[*k]!=challenge[*k]){return Err(ClientError::Invalid)}
  // Signature is verified independently by the SCM service, not trusted here.
  if challenge["installId"].is_string(){
   let op=result["offlinePayload"].as_str().filter(|v|v.len()<=4096).ok_or(ClientError::Invalid)?;
   let os=result["offlineSignature"].as_str().filter(|v|v.len()==86).ok_or(ClientError::Invalid)?;
   Ok(json!({"payload":p,"signature":s,"offlinePayload":op,"offlineSignature":os}))
  }else{Ok(json!({"payload":p,"signature":s}))}
 }
 pub fn cbttest_status<U:AccountTransport>(&self,transport:&U)->Result<Value,ClientError>{self.cbttest_request(transport,"GET",CBTTEST_PATH,None)}
 pub fn cbttest_notification_shown<U:AccountTransport>(&self,transport:&U,id:&str)->Result<Value,ClientError>{
  if !grant_id(id){return Err(ClientError::Invalid)}
  let result=self.cbttest_request(transport,"POST",CBTTEST_ACK,Some(&json!({"grantId":id})))?;
  if result["accessGranted"]!=true||result["grantId"].as_str()!=Some(id)||result["notificationShown"]!=true{return Err(ClientError::Invalid)}
  Ok(result)
 }
}
#[cfg(test)]mod tests{
 use super::*;use crate::transport::Reply;
 struct Mock(u16,Value);
 impl AccountTransport for Mock{fn request(&self,method:&str,path:&str,body:Option<&Value>,bearer:Option<&str>)->Result<Reply,NetworkError>{assert_eq!(method,"GET");assert_eq!(path,CBT_PATH);assert!(body.is_none());assert_eq!(bearer,Some("duluka_st_fixture"));Ok(Reply{status:self.0,json:self.1.clone()})}}
 fn client(verified:bool)->Client<Mock>{let mut c=Client::new(Mock(500,json!({})),false);c.session=Some(Session{token:"duluka_st_fixture".into(),account:"duluka_acc_fixture".into(),device:"duluka_dev_fixture".into()});if verified{let a=profile::read_account(200,&json!({"ok":true,"resource":{"accountId":"duluka_acc_fixture","displayName":"Fixture"}})).unwrap();c.profile=Some(profile::resolve_profile(&a,false,None).unwrap())}c}
 #[test]fn actual_v2_status_allowlist_and_no_private_fields(){
  let c=client(true);
  for (src,want) in [("submitted","pending"),("approved","approved"),("waitlisted","waitlist"),("rejected","rejected")]{let r=c.cbt_status(&Mock(200,json!({"ok":true,"application":{"status":src,"access":{"granted":true},"email":"private","notes":"private"}}))).unwrap();assert_eq!(r,json!({"status":want,"accessGranted":true}));}
  assert_eq!(c.cbt_status(&Mock(200,json!({"ok":true,"application":null}))).unwrap(),json!({"status":"not_applied"}));
  assert!(c.cbt_status(&Mock(200,json!({"ok":true,"application":{"decision":"pending"}}))).is_err()); // legacy schema never accepted
  assert!(c.cbt_status(&Mock(200,json!({"ok":true}))).is_err());
 }
 #[test]fn cbt_unavailable_never_changes_main_session(){let c=client(true);assert!(c.cbt_status(&Mock(500,json!({}))).is_err());assert!(c.cbt_status(&Mock(401,json!({}))).is_err());assert_eq!(c.snapshot()["state"],"signed_in");assert!(client(false).cbt_status(&Mock(200,json!({"ok":true,"application":null}))).is_err());}
}

#[cfg(test)]#[test]fn cbttest_status_parser_fails_closed(){
 for v in [json!({"ok":true,"resource":{"channel":"CBT1","accessGranted":true}}),json!({"ok":true,"resource":{"channel":"CBTTEST","accessGranted":"true"}}),json!({"ok":true,"resource":{"channel":"CBTTEST","accessGranted":true,"grantId":"../bad"}}),json!({"ok":true,"resource":{"channel":"CBTTEST","accessGranted":true,"notificationShown":"true"}}),json!({"ok":false,"resource":{"channel":"CBTTEST","accessGranted":true}})]{assert!(parse_cbttest(200,&v).is_err())}
 let granted=json!({"ok":true,"resource":{"channel":"CBTTEST","accessGranted":true,"grantId":"grant_01","notificationShown":false,"token":"hidden"}});
 assert_eq!(parse_cbttest(200,&granted).unwrap(),json!({"channel":"CBTTEST","accessGranted":true,"grantId":"grant_01","notificationShown":false}));assert!(parse_cbttest(403,&granted).is_err());
 assert_eq!(parse_cbttest(200,&json!({"ok":true,"resource":{"channel":"CBTTEST","accessGranted":false,"grantId":"stale"}})).unwrap(),json!({"channel":"CBTTEST","accessGranted":false}));
}
#[cfg(test)]#[test]fn cbttest_mock_server_status_and_ack_never_mutates_session(){
 use crate::transport::Reply;
 struct Mock{status:u16,method:&'static str,path:&'static str,body:Option<Value>,reply:Value}
 impl AccountTransport for Mock{fn request(&self,m:&str,p:&str,b:Option<&Value>,bearer:Option<&str>)->Result<Reply,NetworkError>{assert_eq!(m,self.method);assert_eq!(p,self.path);assert_eq!(b,self.body.as_ref());assert_eq!(bearer,Some("duluka_st_fixture"));Ok(Reply{status:self.status,json:self.reply.clone()})}}
 let grant="grant_fixture";
 let response=|shown|json!({"ok":true,"resource":{"channel":"CBTTEST","accessGranted":true,"grantId":grant,"notificationShown":shown}});
 let mut c=Client::new(Mock{status:500,method:"GET",path:"unused",body:None,reply:json!({})},false);
 let get=Mock{status:200,method:"GET",path:CBTTEST_PATH,body:None,reply:response(false)};
 assert!(c.cbttest_status(&get).is_err());
 c.session=Some(Session{token:"duluka_st_fixture".into(),account:"duluka_acc_fixture".into(),device:"duluka_dev_fixture".into()});
 assert!(c.cbttest_status(&get).is_err());
 let a=profile::read_account(200,&json!({"ok":true,"resource":{"accountId":"duluka_acc_fixture","displayName":"Fixture"}})).unwrap();c.profile=Some(profile::resolve_profile(&a,false,None).unwrap());
 assert_eq!(c.cbttest_status(&get).unwrap()["notificationShown"],false);
 let ack=Mock{status:200,method:"POST",path:CBTTEST_ACK,body:Some(json!({"grantId":grant})),reply:response(true)};
 assert!(c.cbttest_notification_shown(&ack,"../bad").is_err());assert_eq!(c.cbttest_notification_shown(&ack,grant).unwrap()["notificationShown"],true);
 let denied=Mock{status:403,method:"GET",path:CBTTEST_PATH,body:None,reply:json!({})};assert!(c.cbttest_status(&denied).is_err());assert_eq!(c.snapshot()["state"],"signed_in");
}

#[cfg(test)]#[test]fn build_lease_exact_transport_account_binding(){
 use crate::transport::Reply;
 struct Mock{path:&'static str,challenge:Value,result:Value}
 impl AccountTransport for Mock{fn request(&self,m:&str,p:&str,b:Option<&Value>,bearer:Option<&str>)->Result<Reply,NetworkError>{assert_eq!(m,"POST");assert_eq!(p,self.path);assert_eq!(b,Some(&self.challenge));assert_eq!(bearer,Some("duluka_st_fixture"));Ok(Reply{status:200,json:self.result.clone()})}}
 let challenge=|channel|json!({"nonce":"a".repeat(64),"packageSha256":"b".repeat(64),"channel":channel,"release":"4.10.1001.1","leaseVersion":2});
 let get=|channel,path,account|{
   let q=challenge(channel);let mut payload=q.clone();payload.as_object_mut().unwrap().remove("leaseVersion");payload["version"]=json!(2);payload["overlayEnabled"]=json!(true);payload["accountId"]=json!(account);payload["grantId"]=json!("grant");payload["issuedAt"]=json!(100);payload["expiresAt"]=json!(145);
   Mock{path,challenge:q,result:json!({"ok":true,"resource":{"payload":URL_SAFE_NO_PAD.encode(serde_json::to_vec(&payload).unwrap()),"signature":URL_SAFE_NO_PAD.encode([0u8;64])}})}
 };
 let mut c=Client::new(get("CBTTEST","/v1/cbttest/build-lease","duluka_acc_fixture"),false);
 let mock=get("CBTTEST","/v1/cbttest/build-lease","duluka_acc_fixture");
 assert!(c.cbttest_build_lease(&mock,&mock.challenge).is_err());
 c.session=Some(Session{token:"duluka_st_fixture".into(),account:"duluka_acc_fixture".into(),device:"duluka_dev_fixture".into()});
 let a=profile::read_account(200,&json!({"ok":true,"resource":{"accountId":"duluka_acc_fixture","displayName":"Fixture"}})).unwrap();
 c.profile=Some(profile::resolve_profile(&a,false,None).unwrap());
 assert!(c.cbttest_build_lease(&mock,&mock.challenge).is_ok()); // service independently verifies signature
 let other=get("CBTTEST","/v1/cbttest/build-lease","different_account");assert!(c.cbttest_build_lease(&other,&other.challenge).is_err());
 let cbt1=get("CBT1","/v1/cbt1/build-lease","duluka_acc_fixture");assert!(c.cbttest_build_lease(&cbt1,&cbt1.challenge).is_ok());
 let wrong=challenge("STABLE");assert!(c.cbttest_build_lease(&mock,&wrong).is_err());
}
