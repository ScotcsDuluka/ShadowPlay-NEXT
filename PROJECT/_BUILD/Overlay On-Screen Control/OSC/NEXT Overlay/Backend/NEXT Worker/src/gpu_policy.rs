// Explicit Windows Graphics preference policy for an exact verified desktop profile.
// Backend Worker is per-user; Container remains authoritative for the saved profile.
// No caller-specified registry key, command, device mapping, elevation or shell.
use serde_json::{json,Value};
use std::{ffi::c_void,fs::{self,OpenOptions},io::{self,Write},os::windows::fs::{MetadataExt,OpenOptionsExt},path::{Path,PathBuf},ptr::{null,null_mut},time::{SystemTime,UNIX_EPOCH}};
const GPU_KEY:&str=r"Software\Microsoft\DirectX\UserGpuPreferences";
const MAX_DATA:usize=262144;
const REG_SZ:u32=1;
type Hkey=*mut c_void;
const HKCU:Hkey=0x80000001u32 as i32 as isize as Hkey;
type Reply=(u16,Value);
#[link(name="advapi32")] extern "system" {
    fn RegOpenKeyExW(key:Hkey,sub:*const u16,options:u32,access:u32,result:*mut Hkey)->i32;
    fn RegCreateKeyExW(key:Hkey,sub:*const u16,reserved:u32,class:*mut u16,options:u32,access:u32,security:*const c_void,result:*mut Hkey,disposition:*mut u32)->i32;
    fn RegQueryValueExW(key:Hkey,name:*const u16,reserved:*mut u32,kind:*mut u32,data:*mut u8,size:*mut u32)->i32;
    fn RegSetValueExW(key:Hkey,name:*const u16,reserved:u32,kind:u32,data:*const u8,size:u32)->i32;
    fn RegDeleteValueW(key:Hkey,name:*const u16)->i32;
    fn RegCloseKey(key:Hkey)->i32;
}
#[link(name="shell32")] extern "system" {
    fn SHGetFolderPathW(hwnd:*mut c_void,csidl:i32,token:*mut c_void,flags:u32,path:*mut u16)->i32;
}
struct Key(Hkey);
impl Drop for Key {fn drop(&mut self){unsafe{RegCloseKey(self.0);}}}
#[derive(Debug,Clone,PartialEq,Eq)]
struct Raw {kind:u32,data:Vec<u8>}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
enum Mode{Default,PowerSaving,HighPerformance}
impl Mode {
    fn from(s:&str)->Option<Self>{match s{"default"=>Some(Self::Default),"powerSaving"=>Some(Self::PowerSaving),"highPerformance"=>Some(Self::HighPerformance),_=>None}}
    fn number(self)->u8{match self{Self::Default=>0,Self::PowerSaving=>1,Self::HighPerformance=>2}}
    fn name(self)->&'static str{match self{Self::Default=>"default",Self::PowerSaving=>"powerSaving",Self::HighPerformance=>"highPerformance"}}
    fn message(self)->&'static str{match self{Self::Default=>"Windows Graphics preference set to default and verified.",Self::PowerSaving=>"Windows Graphics preference set to power saving and verified.",Self::HighPerformance=>"Windows Graphics preference set to high performance and verified."}}
}
fn parse(body:&[u8])->Option<(String,Mode)>{
    if body.len()>8192{return None}
    let value:Value=serde_json::from_slice(body).ok()?;let obj=value.as_object()?;
    if obj.len()!=2{return None}
    let path=obj.get("exePath")?.as_str()?;let b=path.as_bytes();
    if b.len()<7||b.len()>512||!b[0].is_ascii_alphabetic()||b[1]!=b':'||!matches!(b[2],b'\\'|b'/')||!path.to_ascii_lowercase().ends_with(".exe")||path.chars().any(char::is_control)||path[2..].contains(':')||path.trim()!=path{return None}
    if Path::new(path).components().any(|c|matches!(c,std::path::Component::ParentDir|std::path::Component::CurDir)){return None}
    Some((path.to_owned(),Mode::from(obj.get("mode")?.as_str()?)?))
}
fn raw_string(s:&str)->Raw {Raw{kind:REG_SZ,data:s.encode_utf16().chain(Some(0)).flat_map(u16::to_le_bytes).collect()}}
fn decode(raw:&Raw)->io::Result<String>{
    if raw.kind!=REG_SZ||raw.data.len()<2||raw.data.len()>MAX_DATA||raw.data.len()%2!=0{return Err(io::ErrorKind::InvalidData.into())}
    let mut unit=raw.data.chunks_exact(2).map(|b|u16::from_le_bytes([b[0],b[1]])).collect::<Vec<_>>();
    // Do not truncate malformed data or overwrite a different value kind.
    if unit.pop()!=Some(0)||unit.contains(&0){return Err(io::ErrorKind::InvalidData.into())}
    String::from_utf16(&unit).map_err(|_|io::ErrorKind::InvalidData.into())
}
fn mode_value(old:Option<&str>,mode:Mode)->String {
    let mut result=format!("GpuPreference={};",mode.number());
    for part in old.unwrap_or_default().split(';') {
        if part.trim().is_empty(){continue}
        if part.split_once('=').is_some_and(|(key,_)|key.trim().eq_ignore_ascii_case("GpuPreference")||key.trim().eq_ignore_ascii_case("SpecificAdapter")){continue}
        // Retain original bytes/whitespace/order of every other token.
        result.push_str(part);result.push(';');
    }
    result
}
fn wide(s:&str)->Vec<u16>{s.encode_utf16().chain(Some(0)).collect()}
fn open_key(write:bool,create:bool)->io::Result<Option<Key>> {
    let sub=wide(GPU_KEY);let mut h=null_mut();let rights=if write{3}else{1};let mut disposition=0;
    let code=unsafe{if create{RegCreateKeyExW(HKCU,sub.as_ptr(),0,null_mut(),0,rights,null(),&mut h,&mut disposition)}else{RegOpenKeyExW(HKCU,sub.as_ptr(),0,rights,&mut h)}};
    match code {0 if !h.is_null()=>Ok(Some(Key(h))),2=>Ok(None),_=>Err(io::Error::from_raw_os_error(code))}
}
trait Registry {fn read(&self,name:&str)->io::Result<Option<Raw>>;fn write(&self,name:&str,value:Option<&Raw>)->io::Result<()>;}
struct NativeRegistry;
impl Registry for NativeRegistry {
    fn read(&self,name:&str)->io::Result<Option<Raw>> {
        let Some(key)=open_key(false,false)? else{return Ok(None)};
        let name=wide(name);let mut kind=0;let mut size=0;
        let status=unsafe{RegQueryValueExW(key.0,name.as_ptr(),null_mut(),&mut kind,null_mut(),&mut size)};
        if status==2{return Ok(None)}if status!=0&&status!=234{return Err(io::Error::from_raw_os_error(status))}
        if size as usize>MAX_DATA{return Err(io::ErrorKind::InvalidData.into())}
        let mut data=vec![0u8;size as usize];let mut actual=size;
        let status=unsafe{RegQueryValueExW(key.0,name.as_ptr(),null_mut(),&mut kind,data.as_mut_ptr(),&mut actual)};
        if status==2{return Ok(None)}if status!=0||actual>size{return Err(io::ErrorKind::InvalidData.into())}
        data.truncate(actual as usize);Ok(Some(Raw{kind,data}))
    }
    fn write(&self,name:&str,value:Option<&Raw>)->io::Result<()> {
        let Some(key)=open_key(true,value.is_some())? else{return if value.is_none(){Ok(())}else{Err(io::ErrorKind::NotFound.into())}};
        let name=wide(name);
        let status=unsafe{if let Some(raw)=value{RegSetValueExW(key.0,name.as_ptr(),0,raw.kind,raw.data.as_ptr(),raw.data.len() as u32)}else{RegDeleteValueW(key.0,name.as_ptr())}};
        if status==0||value.is_none()&&status==2{Ok(())}else{Err(io::Error::from_raw_os_error(status))}
    }
}
#[derive(Debug,PartialEq,Eq)]
enum TxError{Read,InvalidValue,Backup,Concurrent,Write,VerificationRolledBack,RollbackFailed,VerificationUnavailable}
fn transaction(reg:&impl Registry,name:&str,mode:Mode,backup:impl FnOnce(Option<&Raw>,&Raw)->io::Result<()>)->Result<(),TxError>{
    let old=reg.read(name).map_err(|_|TxError::Read)?;
    let old_text=old.as_ref().map(decode).transpose().map_err(|_|TxError::InvalidValue)?;
    let new=raw_string(&mode_value(old_text.as_deref(),mode));
    if new.data.len()>MAX_DATA{return Err(TxError::InvalidValue)}
    if old.as_ref()==Some(&new){return Ok(())}
    backup(old.as_ref(),&new).map_err(|_|TxError::Backup)?;
    // Never overwrite a changed preimage discovered before committing.
    if reg.read(name).map_err(|_|TxError::Read)?!=old{return Err(TxError::Concurrent)}
    let write_result=reg.write(name,Some(&new));
    let verification=reg.read(name);
    if write_result.is_ok() && matches!(&verification,Ok(Some(value)) if value==&new){return Ok(())}
    // Verification failed. Restore only if we can establish the current value
    // is precisely what this transaction wrote. Don't clobber concurrent Windows
    // Settings/Launcher changes, and retain the durable preimage for recovery.
    match reg.read(name) {
        Ok(current) if current==old=>Err(if write_result.is_err(){TxError::Write}else{TxError::VerificationRolledBack}),
        Ok(Some(current)) if current==new=>{
            // Retry an unreadable readback once; a confirmed value suffices.
            // If the write itself reported failure, roll back a partial outcome.
            if write_result.is_ok() && verification.is_err(){return Ok(())}
            if reg.write(name,old.as_ref()).is_err()||reg.read(name).ok()!=Some(old){Err(TxError::RollbackFailed)}else{Err(TxError::VerificationRolledBack)}
        }
        Ok(_)=>Err(TxError::Concurrent),
        Err(_)=>Err(TxError::VerificationUnavailable)
    }
}
fn no_reparse(path:&Path)->io::Result<()>{
    let metadata=fs::symlink_metadata(path)?;
    if metadata.file_attributes()&0x400!=0||!metadata.is_dir(){return Err(io::ErrorKind::PermissionDenied.into())}
    Ok(())
}
fn product(name:&str)->bool{
    name.eq_ignore_ascii_case("ShadowPlay NEXT")||name.split_once(' ').is_some_and(|(v,tag)|v.split('.').count()==4&&v.split('.').all(|x|!x.is_empty()&&x.bytes().all(|b|b.is_ascii_digit()))&&tag.len()>2&&tag.starts_with('[')&&tag.ends_with(']'))
}
fn backup_directory()->io::Result<PathBuf>{
    // Never let a configured test/sandbox path turn a dry-run into live registry work.
    if std::env::var_os("SHADOWPLAY_NEXT_DATA").is_some(){return Err(io::ErrorKind::PermissionDenied.into())}
    let exe=std::env::current_exe()?;
    let root=exe.ancestors().find(|p|p.file_name().and_then(|s|s.to_str())==Some("Overlay On-Screen Control")).and_then(Path::parent).ok_or(io::ErrorKind::InvalidInput)?;
    let name=root.file_name().and_then(|s|s.to_str()).ok_or(io::ErrorKind::InvalidInput)?;
    let lane=if product(name){"ShadowPlay NEXT"}else if name.ends_with("-TEST"){"ShadowPlay NEXT TEST"}else{"ShadowPlay NEXT DEV"};
    let mut buf=[0u16;260];if unsafe{SHGetFolderPathW(null_mut(),0x1c,null_mut(),0,buf.as_mut_ptr())}<0{return Err(io::ErrorKind::NotFound.into())}
    let end=buf.iter().position(|u|*u==0).ok_or(io::ErrorKind::InvalidData)?;
    let local=PathBuf::from(String::from_utf16(&buf[..end]).map_err(|_|io::ErrorKind::InvalidData)?);
    if !local.is_absolute(){return Err(io::ErrorKind::InvalidInput.into())}
    for ancestor in local.ancestors(){no_reparse(ancestor)?}
    let lane=local.join(lane);no_reparse(&lane)?;
    let graphics=lane.join("NEXT Graphics");no_reparse(&graphics)?;
    let directory=graphics.join("registry-backups");
    if !directory.exists(){fs::create_dir(&directory)?}
    no_reparse(&directory)?;
    Ok(directory)
}
fn timestamp_utc(duration:std::time::Duration)->String{
    let days=(duration.as_secs()/86400) as i64;let seconds=duration.as_secs()%86400;
    let z=days+719468;let era=z.div_euclid(146097);let doe=z-era*146097;
    let yoe=(doe-doe/1460+doe/36524-doe/146096)/365;let mut y=yoe+era*400;
    let doy=doe-(365*yoe+yoe/4-yoe/100);let mp=(5*doy+2)/153;
    let d=doy-(153*mp+2)/5+1;let m=mp+if mp<10{3}else{-9};y+=i64::from(m<=2);
    format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}.{:03}Z",seconds/3600,(seconds/60)%60,seconds%60,duration.subsec_millis())
}
fn save_preimage(name:&str,old:Option<&Raw>,new:&Raw)->io::Result<()>{
    let directory=backup_directory()?;
    let now=SystemTime::now().duration_since(UNIX_EPOCH).map_err(|_|io::ErrorKind::InvalidData)?;
    let previous=old.map(decode).transpose()?.unwrap_or_default();
    let record=json!({"TimestampUtc":timestamp_utc(now),"SubKeyPath":GPU_KEY,"ValueName":name,"Kind":REG_SZ,
        "PreviousValue":previous,"ValueExisted":old.is_some(),"Reason":"apply Windows Graphics policy mode",
        "PreviousRawBytes":old.map(|v|v.data.as_slice()),"IntendedValue":decode(new)?});
    let destination=directory.join(format!("backup-{}-{}-{}.json",now.as_millis(),std::process::id(),now.as_nanos()));
    let mut file=OpenOptions::new().write(true).create_new(true).share_mode(0).open(destination)?;
    file.write_all(&serde_json::to_vec_pretty(&record)?)?;file.sync_all()
}
fn failure(status:u16,code:&str,message:&str)->Reply{(status,json!({"applied":false,"error":message,"code":code}))}
pub(super) fn apply(body:&[u8],profile_exists:impl Fn(&str)->Option<bool>)->Reply{
    let Some((path,mode))=parse(body) else{return failure(400,"invalid_gpu_policy","Select a valid Windows GPU policy for a saved executable.")};
    if !super::gpu_restart::ordinary_interactive_user()||std::env::var_os("SHADOWPLAY_NEXT_DATA").is_some(){return failure(403,"interactive_user_required","Windows GPU policy requires the ordinary interactive user.")}
    match profile_exists(&path){
        Some(true)=>{},Some(false)=>return failure(404,"profile_not_found","The exact saved executable profile could not be found."),
        None=>return failure(503,"profile_unavailable","Could not verify a unique saved executable profile.")
    }
    if !Path::new(&path).is_file(){return failure(409,"executable_unavailable","The saved executable is unavailable.")}
    match transaction(&NativeRegistry,&path,mode,|old,new|save_preimage(&path,old,new)){
        Ok(())=>(200,json!({"applied":true,"mode":mode.name(),"message":mode.message(),"preferenceEventPublished":false})),
        Err(TxError::InvalidValue)=>failure(409,"invalid_old_preference","The existing Windows preference is not a valid REG_SZ value. Nothing was changed."),
        Err(TxError::Backup)=>failure(503,"backup_failed","Could not safely back up the previous Windows preference. Nothing was changed."),
        Err(TxError::Read)=>failure(503,"read_failed","Could not read the existing Windows preference."),
        Err(TxError::Concurrent)=>failure(409,"preference_changed","Windows preference changed concurrently. No conflicting value was overwritten during verification/rollback."),
        Err(TxError::Write)=>failure(500,"write_failed","Windows did not accept the preference change."),
        Err(TxError::VerificationRolledBack)=>failure(409,"verification_rolled_back","Windows preference verification failed. The previous value is intact."),
        Err(TxError::RollbackFailed)=>failure(500,"rollback_failed","Windows preference verification and rollback failed. The previous value is saved in the registry backup."),
        Err(TxError::VerificationUnavailable)=>failure(503,"verification_unavailable","Could not verify or safely restore the preference. The previous value is saved in the registry backup.")
    }
}
#[cfg(test)]mod tests{
    use super::*;use std::cell::{Cell,RefCell};
    #[test]fn exact_modes_and_path_only(){
        assert_eq!(parse(br#"{"exePath":"C:/Games/X.exe","mode":"powerSaving"}"#).unwrap().1.number(),1);
        for b in [br#"{"exePath":"C:/Games/X.exe","mode":"other"}"#.as_slice(),br#"{"exePath":"C:/Games/X.exe","mode":"default","key":"x"}"#,br#"{"exePath":"Microsoft.X_123!App","mode":"default"}"#,br#"{"exePath":"C:/Games/../X.exe","mode":"default"}"#]{assert!(parse(b).is_none())}
    }
    #[test]fn preserves_other_tokens_and_replaces_every_gpu_token(){
        let old="AppStatus=0; SpecificAdapter=OLD;GpuPreference=2; Other =keep ;gpupreference=1;SPECIFICADAPTER=X;";
        for mode in [Mode::Default,Mode::PowerSaving,Mode::HighPerformance]{assert_eq!(mode_value(Some(old),mode),format!("GpuPreference={};AppStatus=0; Other =keep ;",mode.number()));}
    }
    struct Mock{value:RefCell<Option<Raw>>,writes:Cell<u32>,reads:Cell<u32>,fail_write_once:Cell<bool>,modify_before_write:Cell<bool>}
    impl Mock{fn new(v:Option<Raw>)->Self{Self{value:RefCell::new(v),writes:Cell::new(0),reads:Cell::new(0),fail_write_once:Cell::new(false),modify_before_write:Cell::new(false)}}}
    impl Registry for Mock{
        fn read(&self,_:&str)->io::Result<Option<Raw>>{let n=self.reads.get()+1;self.reads.set(n);if n==2&&self.modify_before_write.get(){*self.value.borrow_mut()=Some(raw_string("Other=external;"));}Ok(self.value.borrow().clone())}
        fn write(&self,_:&str,v:Option<&Raw>)->io::Result<()>{self.writes.set(self.writes.get()+1);*self.value.borrow_mut()=v.cloned();if self.fail_write_once.replace(false){Err(io::ErrorKind::Other.into())}else{Ok(())}}
    }
    #[test]fn verified_modes_with_preimage_and_noop(){
        let before=raw_string("SpecificAdapter=abc;GpuPreference=2;AppStatus=0;");
        let mock=Mock::new(Some(before.clone()));let backed=Cell::new(false);
        transaction(&mock,"X",Mode::PowerSaving,|old,new|{assert_eq!(old,Some(&before));assert_eq!(decode(new).unwrap(),"GpuPreference=1;AppStatus=0;");backed.set(true);Ok(())}).unwrap();
        assert!(backed.get());assert_eq!(mock.writes.get(),1);
        transaction(&mock,"X",Mode::PowerSaving,|_,_|panic!("noop backup")).unwrap();assert_eq!(mock.writes.get(),1);
    }
    #[test]fn backup_failure_and_bad_kind_never_write(){
        let mock=Mock::new(None);
        assert_eq!(transaction(&mock,"X",Mode::Default,|_,_|Err(io::ErrorKind::PermissionDenied.into())),Err(TxError::Backup));assert_eq!(mock.writes.get(),0);
        let wrong=Mock::new(Some(Raw{kind:3,data:vec![1,2]}));assert_eq!(transaction(&wrong,"X",Mode::Default,|_,_|panic!("invalid preimage")),Err(TxError::InvalidValue));assert_eq!(wrong.writes.get(),0);
    }
    #[test]fn failed_write_rolled_back_to_exact_original_or_absence(){
        for preimage in [None,Some(raw_string("GpuPreference=2;Other=keep;"))] {
            let mock=Mock::new(preimage.clone());mock.fail_write_once.set(true);
            assert_eq!(transaction(&mock,"X",Mode::Default,|old,_|{assert_eq!(old,preimage.as_ref());Ok(())}),Err(TxError::VerificationRolledBack));
            assert_eq!(*mock.value.borrow(),preimage);assert_eq!(mock.writes.get(),2);
        }
    }
    #[test]fn concurrent_preimage_change_is_never_overwritten(){
        let mock=Mock::new(None);mock.modify_before_write.set(true);
        assert_eq!(transaction(&mock,"X",Mode::Default,|_,_|Ok(())),Err(TxError::Concurrent));assert_eq!(mock.writes.get(),0);
    }
}
