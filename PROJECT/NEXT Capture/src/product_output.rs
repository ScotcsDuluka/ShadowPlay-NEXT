//! Production storage mapping, from explicitly saved OSC Gallery settings only.
 //! Never enumerate media, create a recording, or infer a destination.
use crate::{paths, Result};
use serde::{Deserialize, Serialize};
use std::{fs::{File, OpenOptions}, io::Read, os::windows::{ffi::OsStrExt,fs::OpenOptionsExt,io::AsRawHandle},path::{Path,PathBuf}};
use windows_sys::Win32::Storage::FileSystem::{GetDriveTypeW,GetFileInformationByHandle,BY_HANDLE_FILE_INFORMATION,FILE_FLAG_BACKUP_SEMANTICS,FILE_FLAG_OPEN_REPARSE_POINT,FILE_SHARE_READ,FILE_SHARE_WRITE};

pub const OWNED_DIR: &str = "ShadowPlay NEXT Capture Outputs";
const MAX_STORE: u64 = 4 * 1024 * 1024;

#[derive(Clone,Debug,Eq,PartialEq,Serialize,Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct OutputBinding {
    pub gallery_root: PathBuf,
    pub volume_serial: u32,
    pub file_index: String,
    pub storage_revision: u64,
}

pub(crate) struct PinnedRoot { pub binding:OutputBinding, pub handles:Vec<File> }

#[derive(Deserialize)]
struct Stored { revision:u64, values:Values }
#[derive(Deserialize)]
struct Values { #[serde(rename="galleryStorage")] gallery:Option<Gallery> }
#[derive(Deserialize)]
struct Gallery { path:String }

fn pin_chain(path:&Path)->Result<Vec<File>> {
    paths::validate_absolute(path)?;
    path.ancestors().collect::<Vec<_>>().into_iter().rev().map(paths::pin_dir).collect()
}

fn directory_identity(file:&File)->Result<(u32,String)>{
    let mut info=BY_HANDLE_FILE_INFORMATION::default();
    if unsafe{GetFileInformationByHandle(file.as_raw_handle(),&mut info)}==0
       || info.dwFileAttributes&0x10==0 || info.dwFileAttributes&0x400!=0 {return Err("unsafe_gallery_root")}
    let index=((info.nFileIndexHigh as u64)<<32)|info.nFileIndexLow as u64;
    if index==0{return Err("gallery_identity_unavailable")}
    Ok((info.dwVolumeSerialNumber,format!("{index:016x}")))
}

fn writable(path:&Path)->bool {
    OpenOptions::new().access_mode(0x2|0x4).share_mode(FILE_SHARE_READ|FILE_SHARE_WRITE)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS|FILE_FLAG_OPEN_REPARSE_POINT).open(path).is_ok()
}

fn pin_selected(path:&Path,revision:u64,require_write:bool)->Result<PinnedRoot>{
    paths::validate_absolute(path)?;
    if path.parent().is_none() || path.parent()==Some(path) {return Err("gallery_root_required")}
    let drive=path.ancestors().last().ok_or("invalid_data_root")?;
    if path==drive {return Err("gallery_root_required")}
    let wide:Vec<u16>=drive.as_os_str().encode_wide().chain(Some(0)).collect();
    if unsafe {GetDriveTypeW(wide.as_ptr())} != 3 {return Err("gallery_fixed_drive_required")}
    let handles=pin_chain(path)?;
    let (volume_serial,file_index)=directory_identity(handles.last().ok_or("gallery_identity_unavailable")?)?;
    if require_write&&!writable(path){return Err("gallery_not_writable")}
    Ok(PinnedRoot{binding:OutputBinding{gallery_root:path.to_owned(),volume_serial,file_index,storage_revision:revision},handles})
}

impl OutputBinding {
    pub(crate) fn same_root(&self,other:&Self)->bool {
        self.gallery_root==other.gallery_root && self.volume_serial==other.volume_serial && self.file_index==other.file_index
    }
    pub(crate) fn validate(&self)->bool {
        paths::validate_absolute(&self.gallery_root).is_ok() && self.gallery_root.parent().is_some()
            && self.file_index.len()==16 && self.file_index.bytes().all(|b|b.is_ascii_hexdigit())
            && self.file_index!="0000000000000000"
    }
    pub(crate) fn repin(&self)->Result<PinnedRoot>{
        if !self.validate(){return Err("invalid_gallery_binding")}
        let pinned=pin_selected(&self.gallery_root,self.storage_revision,false)?;
        if &pinned.binding!=self {return Err("gallery_root_changed")}
        Ok(pinned)
    }
    pub(crate) fn job_parent(&self,create:bool)->Result<(PathBuf,Vec<File>)>{
        let mut p=self.repin()?;
        if create&&!writable(&self.gallery_root){return Err("gallery_not_writable")}
        let parent=self.gallery_root.join(OWNED_DIR);
        // Never create an arbitrary path from IPC; this subdirectory belongs to Capture.
        p.handles.push(if create {paths::ensure_dir(&parent)?} else {paths::pin_dir(&parent)?});
        Ok((parent,p.handles))
    }
}

fn read_selection(path:&Path)->Result<PinnedRoot>{
    let _settings_guard=pin_chain(path.parent().ok_or("gallery_settings_unavailable")?)?;
    let file=OpenOptions::new().read(true).share_mode(FILE_SHARE_READ)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT).open(path).map_err(|_|"gallery_settings_unavailable")?;
    paths::check_handle(&file)?;
    let mut bytes=Vec::new();
    file.take(MAX_STORE+1).read_to_end(&mut bytes).map_err(|_|"gallery_settings_unavailable")?;
    if bytes.len() as u64>MAX_STORE{return Err("gallery_settings_too_large")}
    let store:Stored=serde_json::from_slice(&bytes).map_err(|_|"gallery_settings_invalid")?;
    let raw=store.values.gallery.ok_or("gallery_not_configured")?.path;
    if raw.is_empty(){return Err("gallery_not_configured")}
    pin_selected(Path::new(&raw),store.revision,true)
}

pub(crate) fn resolve()->Result<PinnedRoot>{
    if std::env::var_os("SHADOWPLAY_NEXT_DATA").is_some()||std::env::var_os("NEXT_OVERLAY_DATA_FILE").is_some(){
        return Err("production_settings_override")
    }
    // Matches the installed Backend default; DEV/TEST overrides are not accepted.
    let app=std::env::var_os("APPDATA").ok_or("gallery_settings_unavailable")?;
    let settings=PathBuf::from(app).join("ShadowPlay NEXT").join("Overlay Data").join("data.json");
    read_selection(&settings)
}

#[cfg(test)]
mod tests{
    use super::*;
    fn selection(path:&Path,root:&Path){
        std::fs::write(path,serde_json::to_vec(&serde_json::json!({"revision":7,"values":{"galleryStorage":{"path":root}}})).unwrap()).unwrap();
    }
    #[test]fn product_binding_is_explicit_read_only_and_stable(){
        let t=tempfile::tempdir().unwrap();let root=t.path().join("Selected");std::fs::create_dir(&root).unwrap();
        let settings=t.path().join("data.json");selection(&settings,&root);
        let p=read_selection(&settings).unwrap();assert_eq!(p.binding.gallery_root,root);
        assert_eq!(p.binding.storage_revision,7);assert!(!root.join(OWNED_DIR).exists());
        let binding=p.binding.clone();drop(p);assert!(binding.job_parent(false).is_err());assert!(!root.join(OWNED_DIR).exists());
        let (parent,guard)=binding.job_parent(true).unwrap();assert_eq!(parent,root.join(OWNED_DIR));drop(guard);
        let old=t.path().join("Old");std::fs::rename(&root,&old).unwrap();std::fs::create_dir(&root).unwrap();
        assert_eq!(binding.repin().err(),Some("gallery_root_changed"));
    }
    #[test]fn missing_remote_drive_root_and_junction_fail_closed(){
        let t=tempfile::tempdir().unwrap();let settings=t.path().join("data.json");
        std::fs::write(&settings,br#"{"revision":1,"values":{}}"#).unwrap();
        assert_eq!(read_selection(&settings).err(),Some("gallery_not_configured"));
        for path in [Path::new(r"C:\"),Path::new(r"\\host\share"),Path::new(r"C:relative")]{assert!(pin_selected(path,1,true).is_err())}
        let target=t.path().join("Original");std::fs::create_dir(&target).unwrap();
        let link=t.path().join("Redirect");junction::create(&target,&link).unwrap();
        assert!(pin_selected(&link,1,true).is_err());junction::delete(&link).unwrap();
    }
    #[test]fn root_selection_changes_do_not_retarget_accepted_binding(){
        let t=tempfile::tempdir().unwrap();let old=t.path().join("A");let new=t.path().join("B");std::fs::create_dir(&old).unwrap();std::fs::create_dir(&new).unwrap();
        let settings=t.path().join("data.json");selection(&settings,&old);
        let previous=read_selection(&settings).unwrap().binding;selection(&settings,&new);
        assert_eq!(read_selection(&settings).unwrap().binding.gallery_root,new);
        assert_eq!(previous.repin().unwrap().binding.gallery_root,old);
    }
}
