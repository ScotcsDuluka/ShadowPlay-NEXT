 //! Service-specific identity preparation; intentionally not called by the
 //! existing 081 production entry. Caller must own protected image transaction,
 //! quiesce exact prior registration, and journal snapshot before applying.
 use std::{ffi::c_void,io,path::Path,ptr};
 use super::{R,fail,windows_preflight as wp};
 const SERVICE:&str="NEXT Container";
 const SID:&str="S-1-5-80-261054792-1455021736-3813899383-2221758279-484994598";
 const SID_INFO:u32=5;
 type H=*mut c_void;
 #[link(name="advapi32")]unsafe extern "system"{
 fn OpenSCManagerW(machine:*const u16,db:*const u16,access:u32)->H;
 fn OpenServiceW(scm:H,name:*const u16,access:u32)->H;
 fn CloseServiceHandle(handle:H)->i32;
 fn QueryServiceConfig2W(service:H,level:u32,buffer:*mut u8,size:u32,needed:*mut u32)->i32;
 fn ChangeServiceConfig2W(service:H,level:u32,info:*mut c_void)->i32;
 fn StartServiceW(service:H,argc:u32,argv:*const *const u16)->i32;
 fn OpenProcessToken(process:H,access:u32,token:*mut H)->i32;
 fn GetTokenInformation(token:H,class:u32,buffer:H,size:u32,needed:*mut u32)->i32;
 fn ConvertStringSidToSidW(text:*const u16,sid:*mut H)->i32;
 fn EqualSid(a:H,b:H)->i32;
 }
 #[link(name="kernel32")]unsafe extern "system"{fn OpenProcess(access:u32,inherit:i32,pid:u32)->H;fn CloseHandle(h:H)->i32;fn LocalFree(h:H)->H;}
 struct Sc(H);impl Drop for Sc{fn drop(&mut self){unsafe{CloseServiceHandle(self.0);}}}
 struct Handle(H);impl Drop for Handle{fn drop(&mut self){unsafe{CloseHandle(self.0);}}}
 struct Local(H);impl Drop for Local{fn drop(&mut self){unsafe{LocalFree(self.0);}}}
 fn wide(s:&str)->Vec<u16>{s.encode_utf16().chain(Some(0)).collect()}
 fn service(change:bool)->R<Sc>{unsafe{
 let scm=OpenSCManagerW(ptr::null(),ptr::null(),1);if scm.is_null(){return Err(io::Error::last_os_error().into())}let scm=Sc(scm);
 let svc=OpenServiceW(scm.0,wide(SERVICE).as_ptr(),if change{3}else{1});if svc.is_null(){return Err(io::Error::last_os_error().into())}Ok(Sc(svc))
 }}
 fn read_type(s:&Sc)->R<u32>{let mut value=0u32;let mut needed=0u32;if unsafe{QueryServiceConfig2W(s.0,SID_INFO,(&mut value as *mut u32).cast(),4,&mut needed)}==0{return Err(io::Error::last_os_error().into())}if !matches!(value,0|1|3){return Err(fail("unexpected service SID type"))}Ok(value)}
 fn set_type(s:&Sc,value:u32)->R<()>{let mut value=value;if unsafe{ChangeServiceConfig2W(s.0,SID_INFO,(&mut value as *mut u32).cast())}==0{return Err(io::Error::last_os_error().into())}if read_type(s)?!=value{return Err(fail("service SID configuration verification failed"))}Ok(())}
 fn exact(root:&Path,stopped:bool)->R<wp::ServiceInfo>{
 super::identity_writer::production_root(root)?;super::identity_writer::protected(root,false)?;let info=wp::query_service()?.ok_or_else(||fail("exact service registration missing"))?;
 let exe=root.join("NEXT Container/NEXT Container.exe");super::no_links(&exe)?;if !exe.is_file(){return Err(fail("exact service binary missing"))} let raw=exe.to_str().ok_or_else(||fail("non-Unicode service path"))?.replace('/',"\\");let plain=raw.strip_prefix(r"\\?\").unwrap_or(&raw);let expected=format!("\"{}\" --service",plain);
 if !info.binary.eq_ignore_ascii_case(&expected)||!info.account.eq_ignore_ascii_case("NT AUTHORITY\\LocalService")||info.kind!=0x10||
 (stopped&&(info.state!=1||info.pid!=0))||(!stopped&&(info.state!=4||info.pid==0)){return Err(fail("service registration/mode is not exact"))}Ok(info)
 }
 #[derive(Clone,Copy,Debug,serde::Serialize)]pub(crate) struct SidSnapshot{pub previous:u32}
 pub(crate) fn snapshot_stopped(root:&Path)->R<SidSnapshot>{if !wp::is_elevated()?{return Err(fail("elevated service setup required"))}exact(root,true)?;Ok(SidSnapshot{previous:read_type(&service(false)?)?})}
 // Caller persists snapshot durably before invocation. No automatic service
 // stop/start, no migration, no fallback ACL, no automatic Drop mutation.
 pub(crate) fn enable_stopped(root:&Path,snapshot:SidSnapshot)->R<()>{
 if !wp::is_elevated()?{return Err(fail("elevated service setup required"))}exact(root,true)?;let svc=service(true)?;
 if read_type(&svc)?!=snapshot.previous{return Err(fail("SID configuration changed since snapshot"))}
 // Preserve already enabled restricted SID type; do not weaken existing restrictions.
 if snapshot.previous==0{set_type(&svc,1)?}Ok(())
 }
 pub(crate) fn rollback_stopped(root:&Path,snapshot:SidSnapshot)->R<()>{
 if !wp::is_elevated()?{return Err(fail("elevated service setup required"))}exact(root,true)?;let svc=service(true)?;
 let expected=if snapshot.previous==0{1}else{snapshot.previous};if read_type(&svc)?!=expected{return Err(fail("unexpected SID config during rollback"))}
 if snapshot.previous!=expected{set_type(&svc,snapshot.previous)?}Ok(())
 }
 #[repr(C)]struct SidAndAttr{sid:H,attributes:u32}
 #[repr(C)]struct Groups{count:u32,first:SidAndAttr}
 pub(crate) fn token_has_service_sid(pid:u32)->R<bool>{unsafe{
 let process=OpenProcess(0x1000,0,pid);if process.is_null(){return Err(io::Error::last_os_error().into())}let process=Handle(process);
 let mut tok=ptr::null_mut();if OpenProcessToken(process.0,8,&mut tok)==0{return Err(io::Error::last_os_error().into())}let tok=Handle(tok);
 let mut size=0u32;GetTokenInformation(tok.0,2,ptr::null_mut(),0,&mut size);
 if size<16||size>1024*1024{return Err(fail("invalid token group size"))}let mut buf=vec![0usize;(size as usize).div_ceil(std::mem::size_of::<usize>())];
 if GetTokenInformation(tok.0,2,buf.as_mut_ptr().cast(),size,&mut size)==0{return Err(io::Error::last_os_error().into())}
 let g=buf.as_ptr().cast::<Groups>();let count=(*g).count as usize;let off=std::mem::offset_of!(Groups,first);
 if off+count*std::mem::size_of::<SidAndAttr>()>size as usize{return Err(fail("invalid token groups"))}
 let mut sid=ptr::null_mut();if ConvertStringSidToSidW(wide(SID).as_ptr(),&mut sid)==0{return Err(io::Error::last_os_error().into())}let _sid=Local(sid);
 let groups=std::slice::from_raw_parts(ptr::addr_of!((*g).first),count);
 Ok(groups.iter().any(|g|!g.sid.is_null()&&g.attributes&4!=0&&g.attributes&0x10==0&&EqualSid(g.sid,sid)!=0))
 }}
 // Call only after explicit controlled restart. Verify both SCM PID and
 // actual process token, not merely that SID config was written.
 pub fn verify_started(root:&Path)->R<()>{
 let info=exact(root,false)?;let mode=read_type(&service(false)?)?;
 if mode==0||!token_has_service_sid(info.pid)?||exact(root,false)?.pid!=info.pid{return Err(fail("service token lacks enabled service-specific SID"))}Ok(())
 }




 // Global-only post-provisioning transition: exact signed base, no running
 // Launcher/Overlay/Capture, and no change to other or DEV service.
 pub fn finish_global_provisioning(root:&Path,transaction:&Path)->R<()>{
  use std::{fs,io::Write};
  let before=exact(root,false)?;let previous=read_type(&service(false)?)?;
  if previous!=0 && token_has_service_sid(before.pid)? {return verify_started(root)}
  if !wp::is_elevated()?||root.join(".next-build-install.json").exists()||!super::legacy_migration::prior_retirement_processes(root)?.is_empty(){
   return Err(fail("Close active Launcher, Overlay or recording safely before enabling the Global service SID"))
  }
  super::no_links(transaction)?;super::identity_writer::protected(transaction,false)?;
  let mut journal=fs::OpenOptions::new().create_new(true).write(true).open(transaction.join("service-sid-recovery.json"))?;
  serde_json::to_writer(&mut journal,&serde_json::json!({"previous":previous,"pid":before.pid,"service":SERVICE,"binary":before.binary}))?;
  journal.flush()?;journal.sync_all()?;
  if !super::legacy_migration::prior_retirement_processes(root)?.is_empty(){return Err(fail("Product activity appeared before service SID transition"))}
  wp::stop_owned_idle_service(root,before.pid)?;
  let snapshot=snapshot_stopped(root)?;
  if snapshot.previous!=previous{return Err(fail("Service SID changed; recovery snapshot retained"))}
  enable_stopped(root,snapshot)?;
  restart_stopped(root,&before)?;
  verify_started(root)
 }
 pub(crate) fn configuration()->R<u32>{read_type(&service(false)?)}
 // Used for activation and restoring the exact stopped service on rollback.
 pub(crate) fn restart_stopped(root:&Path,before:&wp::ServiceInfo)->R<u32>{
  use std::time::{Instant,Duration};
  unsafe{
   let scm=OpenSCManagerW(ptr::null(),ptr::null(),1);if scm.is_null(){return Err(io::Error::last_os_error().into())}let scm=Sc(scm);
   let svc=OpenServiceW(scm.0,wide(SERVICE).as_ptr(),0x15);if svc.is_null(){return Err(io::Error::last_os_error().into())}let svc=Sc(svc);
   let stopped=exact(root,true)?;
   if stopped.binary!=before.binary||stopped.account!=before.account||stopped.kind!=before.kind||stopped.startup!=before.startup{return Err(fail("Service identity changed before activation"))}
   if StartServiceW(svc.0,0,ptr::null())==0{return Err(io::Error::last_os_error().into())}
  }
  let end=Instant::now()+Duration::from_secs(20);
  loop{
   let now=wp::query_service()?.ok_or_else(||fail("Service registration disappeared during activation"))?;
   if now.binary!=before.binary||now.account!=before.account||now.kind!=before.kind||now.startup!=before.startup{return Err(fail("Service identity changed during activation"))}
   if now.state==4&&now.pid!=0&&now.pid!=before.pid{return Ok(now.pid)}
   if Instant::now()>=end||!matches!(now.state,1|2|4){return Err(fail("NEXT Container did not restart; recovery snapshot retained"))}
   std::thread::sleep(Duration::from_millis(150));
  }
 }
