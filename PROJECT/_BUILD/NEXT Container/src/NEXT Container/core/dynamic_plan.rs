use std::collections::BTreeMap;
pub const TICKET_TTL: u64 = 120;
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version(pub [u32;4]);
impl Version {
 pub fn parse(s:&str)->Result<Self,&'static str>{
  let p:Vec<_>=s.split('.').collect();
  if p.len()!=4 || p.iter().any(|v|v.is_empty()||v.len()>10||!v.bytes().all(|b|b.is_ascii_digit())||(v.len()>1&&v.starts_with('0'))){return Err("invalid version")}
  let mut a=[0;4];for (i,v) in p.iter().enumerate(){a[i]=v.parse().map_err(|_|"invalid version")?;}Ok(Self(a))
 }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Channel { CbtTest, Cbt1, Stable, Beta, Obt, Global }
impl Channel {
 pub fn parse(s:&str)->Result<Self,&'static str>{match s{"GLOBAL"=>Ok(Self::Global),"CBTTEST"=>Ok(Self::CbtTest),"CBT1"=>Ok(Self::Cbt1),"STABLE"=>Ok(Self::Stable),"BETA"=>Ok(Self::Beta),"OBT"=>Ok(Self::Obt),_=>Err("unknown channel")}}
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Role { Launcher, Runtime, Build }
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Artifact { pub version:Version,pub sha256:String,pub size:u64 }
impl Artifact {
 pub fn valid(&self)->bool{self.sha256.len()==64&&self.sha256.bytes().all(|b|b.is_ascii_digit()||matches!(b,b'a'..=b'f'))&&self.size>0&&self.size<=2*1024*1024*1024}
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BuildArtifact {pub channel:Channel,pub artifact:Artifact,pub required_launcher:Version,pub runtime_sha256:String}
#[derive(Clone, Debug)]
pub struct Catalog {pub setup:Artifact,pub launcher:Artifact,pub runtime:Artifact,pub builds:BTreeMap<Channel,BuildArtifact>}
#[derive(Clone, Debug, Default)]
pub struct Installed {pub launcher:Option<Artifact>,pub runtime:Option<Artifact>,pub build:Option<BuildArtifact>}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Intent {pub channel:Channel,pub version:Version,pub catalog_sha256:String}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Binding {pub account:String,pub session:u32}
#[derive(Clone, Debug)]
pub struct Grant {pub intent:Intent,pub binding:Binding,pub setup_sha256:String,pub expires:u64,pub operation:Option<SetupOperation>}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum SetupOperation { Install,Update,Uninstall }
impl SetupOperation {
 pub fn parse(s:&str)->Option<Self>{match s{"Install"=>Some(Self::Install),"Update"=>Some(Self::Update),"Uninstall"=>Some(Self::Uninstall),_=>None}}
 pub fn name(self)->&'static str{match self{Self::Install=>"Install",Self::Update=>"Update",Self::Uninstall=>"Uninstall"}}
 pub fn marker(self,channel:Channel,version:Version)->Option<serde_json::Value>{
  let name=match channel{Channel::CbtTest=>"CBTTEST",Channel::Cbt1=>"CBT1",Channel::Stable=>"STABLE",Channel::Beta=>"BETA",Channel::Obt=>"OBT",Channel::Global=>"GLOBAL"};
  if channel==Channel::Global && self!=Self::Update{return None}
  let [a,b,c,d]=version.0;
  let tag=if channel==Channel::Global{None}else{Some(format!("{name}_{a}.{b}.{c}.{d}_{name}"))};
  Some(serde_json::json!({"source":"Launcher","action":self.name(),"target":if channel==Channel::Global{"Global"}else{"Build"},"tag":tag}))
 }
}
#[derive(Default)]pub struct Tickets {outstanding:BTreeMap<String,Grant>}
fn digest(s:&str)->bool{s.len()==64&&s.bytes().all(|b|b.is_ascii_digit()||matches!(b,b'a'..=b'f'))}
fn nonce(s:&str)->bool{s.len()==43&&s.bytes().all(|b|b.is_ascii_alphanumeric()||matches!(b,b'-'|b'_'))}
impl Tickets {
 // Call only from verified Launcher peer after live account/channel entitlement.
 pub fn issue(&mut self,id:String,intent:Intent,binding:Binding,setup_sha256:String,now:u64,entitled:bool)->Result<(),&'static str>{
  self.issue_operation(id,intent,binding,setup_sha256,now,entitled,None)
 }
 pub fn issue_operation(&mut self,id:String,intent:Intent,binding:Binding,setup_sha256:String,now:u64,entitled:bool,operation:Option<SetupOperation>)->Result<(),&'static str>{
  if operation.is_some_and(|op|op.marker(intent.channel,intent.version).is_none()){return Err("invalid setup operation")}
  if !entitled||binding.account.is_empty()||binding.account.len()>128||binding.session==0||!nonce(&id)||!digest(&intent.catalog_sha256)||!digest(&setup_sha256){return Err("authorization rejected")}
  self.outstanding.retain(|_,g|g.expires>now);
  if self.outstanding.contains_key(&id)||self.outstanding.len()>=4{return Err("ticket unavailable")}
  self.outstanding.insert(id,Grant{intent,binding,setup_sha256,expires:now.checked_add(TICKET_TTL).ok_or("clock overflow")?,operation});Ok(())
 }
 // Caller supplies OS-verified peer image digest and desktop binding, not JSON assertions.
 pub fn consume(&mut self,id:&str,binding:&Binding,verified_peer_sha:&str,now:u64,entitled:bool)->Result<Grant,&'static str>{
  let g=self.outstanding.get(id).ok_or("ticket missing or replayed")?;
  if now>=g.expires||!entitled||g.binding!=*binding||g.setup_sha256!=verified_peer_sha{return Err("ticket expired or unauthorized")}
  Ok(self.outstanding.remove(id).unwrap())
 }
 pub fn inspect(&self,id:&str)->Option<Grant>{self.outstanding.get(id).cloned()} pub fn revoke(&mut self,id:&str){self.outstanding.remove(id);} pub fn revoke_all(&mut self){self.outstanding.clear();}
}
#[derive(Clone,Debug,PartialEq,Eq)]pub enum Action{InstallGlobal(Vec<Role>),ReturnToLauncher,Update(Vec<Role>),Current}
fn update_role(local:Option<&Artifact>,remote:&Artifact)->Result<bool,&'static str>{
 if !remote.valid(){return Err("invalid artifact")}
 if let Some(x)=local{if !x.valid(){return Err("unverified local role")}if x.version>remote.version{return Err("downgrade refused")}Ok(x.version<remote.version||x.sha256!=remote.sha256||x.size!=remote.size)}else{Ok(true)}
}
pub fn plan(installed:&Installed,catalog:&Catalog,grant:Option<&Grant>,catalog_digest:&str,now:u64)->Result<Action,&'static str>{
 if !digest(catalog_digest)||!catalog.setup.valid()||!catalog.launcher.valid()||!catalog.runtime.valid(){return Err("catalog not verified")}
 if installed.launcher.is_none(){
  if grant.is_some()||installed.build.is_some(){return Err("inconsistent installation")}
  return Ok(Action::InstallGlobal(vec![Role::Launcher,Role::Runtime]))
 }
 let Some(g)=grant else{return Ok(Action::ReturnToLauncher)};
 if g.expires<=now||g.intent.catalog_sha256!=catalog_digest||g.setup_sha256!=catalog.setup.sha256{return Err("stale handoff")}
 if g.intent.channel==Channel::Global{
  if g.intent.version!=catalog.launcher.version{return Err("Global version mismatch")}
  // Public-role updates never install or substitute private Build content.
  if let Some(old)=&installed.build{
   let b=catalog.builds.get(&old.channel).ok_or("Existing Build needs compatible signed release; use Build update")?;
   if b.channel!=old.channel||!b.artifact.valid()||b.artifact.version!=old.artifact.version||b.artifact.sha256!=old.artifact.sha256||b.required_launcher>catalog.launcher.version||b.runtime_sha256!=catalog.runtime.sha256{return Err("Preserve existing Build; use authorized Build update")}
  }
  let mut roles=Vec::new();
  if update_role(installed.launcher.as_ref(),&catalog.launcher)?{roles.push(Role::Launcher);}
  if update_role(installed.runtime.as_ref(),&catalog.runtime)?{roles.push(Role::Runtime);}
  return Ok(if roles.is_empty(){Action::Current}else{Action::Update(roles)})
 }
 let b=catalog.builds.get(&g.intent.channel).ok_or("build unavailable")?;
 if b.channel!=g.intent.channel||b.artifact.version!=g.intent.version||!b.artifact.valid()||b.required_launcher>catalog.launcher.version||b.runtime_sha256!=catalog.runtime.sha256{return Err("build compatibility or identity mismatch")}
 let mut roles=Vec::new();
 if update_role(installed.launcher.as_ref(),&catalog.launcher)?{roles.push(Role::Launcher);}
 if update_role(installed.runtime.as_ref(),&catalog.runtime)?{roles.push(Role::Runtime);}
 match &installed.build{
 None=>roles.push(Role::Build),
 Some(old) if old.channel!=b.channel=>roles.push(Role::Build),
 Some(old)=>{if old.artifact.version>b.artifact.version{return Err("build downgrade refused")}
  if old.artifact.version<b.artifact.version{roles.push(Role::Build)}else if old.artifact.sha256!=b.artifact.sha256{ return Err("same Build version has different signed identity; publish a new version") }
 }
 }
 if roles.is_empty(){Ok(Action::Current)}else{Ok(Action::Update(roles))}
}
#[cfg(test)]mod tests{
 use super::*;
 fn v(s:&str)->Version{Version::parse(s).unwrap()}
 fn a(s:&str,c:char)->Artifact{Artifact{version:v(s),sha256:c.to_string().repeat(64),size:42}}
 fn c()->Catalog{let rt=a("1.0.0.1",'b');Catalog{setup:a("1.0.0.2",'c'),launcher:a("1.0.0.2",'a'),runtime:rt.clone(),builds:BTreeMap::from([(Channel::CbtTest,BuildArtifact{channel:Channel::CbtTest,artifact:a("4.10.1001.2",'d'),required_launcher:v("1.0.0.2"),runtime_sha256:rt.sha256})])}}
 fn binding()->Binding{Binding{account:"test-account".into(),session:1}}
 fn intent()->Intent{Intent{channel:Channel::CbtTest,version:v("4.10.1001.2"),catalog_sha256:"e".repeat(64)}}
 fn grant()->Grant{Grant{intent:intent(),binding:binding(),setup_sha256:"c".repeat(64),expires:120,operation:None}}
 fn installed(c:&Catalog)->Installed{Installed{launcher:Some(c.launcher.clone()),runtime:Some(c.runtime.clone()),build:None}}
 #[test]fn fresh_only_global(){assert_eq!(plan(&Installed::default(),&c(),None,&"e".repeat(64),1),Ok(Action::InstallGlobal(vec![Role::Launcher,Role::Runtime])))}
 #[test]fn existing_standalone_redirect(){let c=c();assert_eq!(plan(&installed(&c),&c,None,&"e".repeat(64),1),Ok(Action::ReturnToLauncher))}
 #[test]fn build_only_reuses_base(){let c=c();assert_eq!(plan(&installed(&c),&c,Some(&grant()),&"e".repeat(64),1),Ok(Action::Update(vec![Role::Build])))}
 #[test]fn three_independent_roles(){let c=c();let i=Installed{launcher:Some(a("1.0.0.1",'a')),runtime:Some(a("1.0.0.0",'b')),build:None};assert_eq!(plan(&i,&c,Some(&grant()),&"e".repeat(64),1),Ok(Action::Update(vec![Role::Launcher,Role::Runtime,Role::Build])))}
 #[test]fn global_only_independent_roles_and_preservation(){
  let mut c=c();let mut g=grant();g.intent.channel=Channel::Global;g.intent.version=c.launcher.version;
  let mut i=installed(&c);assert_eq!(plan(&i,&c,Some(&g),&"e".repeat(64),1),Ok(Action::Current));
  i.launcher.as_mut().unwrap().sha256="f".repeat(64);assert_eq!(plan(&i,&c,Some(&g),&"e".repeat(64),1),Ok(Action::Update(vec![Role::Launcher])));
  i=installed(&c);i.runtime.as_mut().unwrap().sha256="f".repeat(64);assert_eq!(plan(&i,&c,Some(&g),&"e".repeat(64),1),Ok(Action::Update(vec![Role::Runtime])));
  i.build=c.builds.get(&Channel::CbtTest).cloned();assert_eq!(plan(&i,&c,Some(&g),&"e".repeat(64),1),Ok(Action::Update(vec![Role::Runtime])));
  c.builds.get_mut(&Channel::CbtTest).unwrap().artifact.sha256="f".repeat(64);assert!(plan(&i,&c,Some(&g),&"e".repeat(64),1).is_err());
  assert!(plan(&Installed::default(),&c,Some(&g),&"e".repeat(64),1).is_err());assert!(plan(&i,&c,Some(&g),&"a".repeat(64),1).is_err());
 }
 #[test]fn equal_build_version_can_update_independent_roles(){
  let c=c();let mut i=installed(&c);i.build=c.builds.get(&Channel::CbtTest).cloned();i.runtime.as_mut().unwrap().sha256="f".repeat(64);assert_eq!(plan(&i,&c,Some(&grant()),&"e".repeat(64),1),Ok(Action::Update(vec![Role::Runtime])));
  i=installed(&c);i.build=c.builds.get(&Channel::CbtTest).cloned();i.launcher.as_mut().unwrap().sha256="f".repeat(64);assert_eq!(plan(&i,&c,Some(&grant()),&"e".repeat(64),1),Ok(Action::Update(vec![Role::Launcher])));
 }
 #[test]fn already_current(){let c=c();let mut i=installed(&c);i.build=c.builds.get(&Channel::CbtTest).cloned();assert_eq!(plan(&i,&c,Some(&grant()),&"e".repeat(64),1),Ok(Action::Current))}
 #[test]fn wrong_channel_or_stale_catalog(){let c=c();let mut g=grant();g.intent.channel=Channel::Cbt1;assert!(plan(&installed(&c),&c,Some(&g),&"e".repeat(64),1).is_err());assert!(plan(&installed(&c),&c,Some(&grant()),&"f".repeat(64),1).is_err());}
 #[test]fn reject_runtime_mismatch_and_downgrade(){let mut c=c();c.builds.get_mut(&Channel::CbtTest).unwrap().runtime_sha256="f".repeat(64);assert!(plan(&installed(&c),&c,Some(&grant()),&"e".repeat(64),1).is_err());let c=super::tests::c();let mut i=installed(&c);i.launcher=Some(a("1.0.0.3",'a'));assert!(plan(&i,&c,Some(&grant()),&"e".repeat(64),1).is_err());}
 #[test]fn same_build_version_changed_hash_is_not_update(){let c=c();let mut i=installed(&c);let mut b=c.builds[&Channel::CbtTest].clone();b.artifact.sha256="f".repeat(64);i.build=Some(b);assert!(plan(&i,&c,Some(&grant()),&"e".repeat(64),1).is_err());}
 #[test]fn ticket_rejects_replay_and_wrong_peer_account(){let mut t=Tickets::default();let id="a".repeat(43);assert!(t.issue(id.clone(),intent(),binding(),"c".repeat(64),10,true).is_ok());let mut wrong=binding();wrong.account="other".into();assert!(t.consume(&id,&wrong,&"c".repeat(64),11,true).is_err());assert!(t.consume(&id,&binding(),&"d".repeat(64),11,true).is_err());assert!(t.consume(&id,&binding(),&"c".repeat(64),11,true).is_ok());assert!(t.consume(&id,&binding(),&"c".repeat(64),11,true).is_err())}
 #[test]fn ticket_expiry_and_revocation(){let mut t=Tickets::default();let id="a".repeat(43);assert!(t.issue(id.clone(),intent(),binding(),"c".repeat(64),10,false).is_err());t.issue(id.clone(),intent(),binding(),"c".repeat(64),10,true).unwrap();assert!(t.consume(&id,&binding(),&"c".repeat(64),130,true).is_err());t.revoke_all();assert!(t.consume(&id,&binding(),&"c".repeat(64),11,true).is_err());}
 #[test]fn operation_marker_roundtrip(){
  let mut t=Tickets::default();let id="z".repeat(43);
  for op in [SetupOperation::Install,SetupOperation::Update,SetupOperation::Uninstall]{
   assert!(t.issue_operation(id.clone(),intent(),binding(),"c".repeat(64),1,true,Some(op)).is_ok());
   let g=t.consume(&id,&binding(),&"c".repeat(64),2,true).unwrap();assert_eq!(g.operation,Some(op));
   let marker=op.marker(g.intent.channel,g.intent.version).unwrap();assert_eq!(marker["action"],op.name());assert_eq!(marker["target"],"Build");
  }
  assert!(SetupOperation::Uninstall.marker(Channel::Global,v("4.10.1001.1")).is_none());
  assert!(SetupOperation::Update.marker(Channel::Global,v("4.10.1001.1")).unwrap()["tag"].is_null());
  assert!(SetupOperation::parse("invalid").is_none());
 }

}
