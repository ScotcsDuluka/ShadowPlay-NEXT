#![cfg_attr(windows, windows_subsystem = "windows")]

use std::{collections::{HashMap, HashSet}, fs::File, io::{self, Read}, path::Path};

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
struct Chord { mods: u32, vk: u32 }
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Binding { action: &'static str, chord: Chord }

const NAMES: &[&str] = &["OpenShare","PTT","FPS","Screenshot","RecordSave","RecordToggle",
    "BroadcastToggle","BroadcastPauseToggle","CameraToggle","MicToggle","DVRToggle","InstantReplayToggle",
    "CommentsToggle","OverlayASwitch","OverlayBSwitch","OverlayCSwitch","ModsUI","ModsToggle",
    "ModsPreset1","ModsPreset2","ModsPreset3","NvCameraUI","OcToolUIToggle","OverlayFocus"];
const DEFAULTS: &[(&str, &[u32])] = &[
    ("OpenShare",&[18,90]),("Screenshot",&[18,112]),("RecordToggle",&[18,120]),("RecordSave",&[18,121]),
    ("DVRToggle",&[17,18,121]),("InstantReplayToggle",&[18,117]),("BroadcastToggle",&[18,119]),
    ("BroadcastPauseToggle",&[16,18,119]),("CameraToggle",&[18,67]),("MicToggle",&[18,77]),("FPS",&[18,80]),
    ("CommentsToggle",&[18,88]),("ModsUI",&[18,114]),("ModsToggle",&[16,18,114]),
    ("NvCameraUI",&[18,113]),("OverlayFocus",&[18,16,84]),
];
fn parse_chord(keys: &[u32]) -> Option<Chord> {
    let (mut mods, mut vk) = (0,0);
    for &key in keys {
        match key {
            16|160|161 => mods |= 4, 17|162|163 => mods |= 2, 18|164|165 => mods |= 1, 91|92 => mods |= 8,
            1..=254 if vk == 0 => vk = key, _ => return None,
        }
    }
    (mods != 0 && vk != 0).then_some(Chord { mods, vk })
}
fn bindings(body: &[u8]) -> io::Result<Vec<Binding>> {
    let body = body.strip_prefix(&[0xef,0xbb,0xbf]).unwrap_or(body);
    let root: serde_json::Value = serde_json::from_slice(body)?;
    if !root.is_object() { return Err(io::Error::new(io::ErrorKind::InvalidData,"settings root must be an object")); }
    let mut claimed = HashSet::new();
    let mut chords = HashSet::new();
    let mut out = Vec::new();
    let mut add = |action, keys: &[u32]| {
        if !claimed.insert(action) { return; }
        if let Some(chord) = parse_chord(keys) {
            if chords.insert(chord) { out.push(Binding { action, chord }); }
        }
    };
    if let Some(keys) = root.get("hotkeys") {
        let keys = keys.as_object().ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData,"hotkeys must be an object"))?;
        for (name, raw) in keys {
            let Some(action) = NAMES.iter().copied().find(|n| n.eq_ignore_ascii_case(name)) else { continue };
            let vals = raw.as_array().and_then(|v| v.iter().map(|x| u32::try_from(x.as_u64()?).ok()).collect::<Option<Vec<_>>>());
            // Explicit [] disables the default; malformed bindings are skipped safely.
            add(action, vals.as_deref().unwrap_or(&[]));
        }
    }
    for &(action, keys) in DEFAULTS { add(action, keys); }
    Ok(out)
}
fn read_settings(path: &Path) -> io::Result<Vec<Binding>> {
    let mut bytes = Vec::new();
    match File::open(path) {
        Ok(f) => { f.take(1_048_577).read_to_end(&mut bytes)?; },
        Err(e) if e.kind() == io::ErrorKind::NotFound => return bindings(b"{}"),
        Err(e) => return Err(e),
    }
    if bytes.len() > 1_048_576 { return Err(io::Error::new(io::ErrorKind::InvalidData,"settings too large")); }
    bindings(&bytes)
}
#[cfg(windows)]
mod control_client;
#[cfg(windows)]
mod desktop {
    use super::*;
    use std::{ffi::c_void, ptr,
        sync::{Arc, Mutex, atomic::{AtomicU64, Ordering}, mpsc},
        thread, time::{Duration, Instant}};
    type Handle = *mut c_void;
    #[repr(C)] struct Msg { hwnd: Handle, message:u32, wparam:usize, lparam:isize, time:u32, x:i32,y:i32, private:u32 }
    #[link(name="user32")]
    unsafe extern "system" {
        fn PeekMessageW(msg:*mut Msg,hwnd:Handle,lo:u32,hi:u32,remove:u32)->i32;
        fn PostThreadMessageW(id:u32,msg:u32,wparam:usize,lparam:isize)->i32;
        fn RegisterHotKey(hwnd:Handle,id:i32,mods:u32,vk:u32)->i32;
        fn UnregisterHotKey(hwnd:Handle,id:i32)->i32;
        fn GetMessageW(msg:*mut Msg,hwnd:Handle,lo:u32,hi:u32)->i32;
    }
    #[link(name="kernel32")]
    unsafe extern "system" {
        fn GetCurrentThreadId()->u32;
        fn CreateMutexW(attr:Handle,owns:i32,name:*const u16)->Handle;
        fn GetLastError()->u32;
        fn CloseHandle(handle:Handle)->i32;
        fn ProcessIdToSessionId(pid:u32, id:*mut u32)->i32;
    }
    struct MutexHandle(Handle);
    impl Drop for MutexHandle {fn drop(&mut self){unsafe{CloseHandle(self.0);}}}
    struct Keys(HashMap<i32, Binding>);
    impl Keys {
        fn clear(&mut self) { for (id,_) in self.0.drain() {unsafe{UnregisterHotKey(ptr::null_mut(),id);}} }
        fn replace(&mut self, bindings:&[Binding], next_id: &mut i32) {
            self.clear();
            for &b in bindings {
                // Don't reuse IDs from queued WM_HOTKEY messages after rebind.
                if *next_id >= 0xbfff { break; }
                let id = *next_id; *next_id += 1;
                if unsafe{RegisterHotKey(ptr::null_mut(),id,b.chord.mods|0x4000,b.chord.vk)} != 0 {
                    self.0.insert(id,b);
                }
            }
        }
    }
    impl Drop for Keys {fn drop(&mut self){self.clear();}}

    pub fn run()->io::Result<()> {
        let mut session=0;
        if unsafe{ProcessIdToSessionId(std::process::id(),&mut session)}==0 || session==0 {
            return Err(io::Error::new(io::ErrorKind::PermissionDenied,"requires a desktop session"));
        }
        let name:Vec<u16>="Global\\Duluka.nvsphelper".encode_utf16().chain(Some(0)).collect();
        let handle=unsafe{CreateMutexW(ptr::null_mut(),0,name.as_ptr())};
        let err=unsafe{GetLastError()};
        if handle.is_null(){return Err(io::Error::from_raw_os_error(err as i32));}
        let _instance=MutexHandle(handle);
        if err==183{return Ok(());}

                const MODE_CHANGED:u32=0x8000+32;
        let thread_id=unsafe{GetCurrentThreadId()};
        let mut initial:Msg=unsafe{std::mem::zeroed()};
        unsafe{PeekMessageW(&mut initial,ptr::null_mut(),0,0,0);}
        let gate=Arc::new(AtomicU64::new(0));
        let (send, recv)=mpsc::sync_channel::<(&'static str, u64, Instant)>(32);
        let dispatch_gate=Arc::clone(&gate);
        let _dispatch=thread::spawn(move ||{
            while let Ok((action,state,queued))=recv.recv(){
                if state&1!=0 && state==dispatch_gate.load(Ordering::Acquire) &&
                    queued.elapsed()<Duration::from_millis(750){
                    let _=control_client::send(action,control_client::PIPE);
                }
            }
        });
        let worker_gate=Arc::clone(&gate);
        let plan=Arc::new(Mutex::new(Vec::<Binding>::new()));
        let worker_plan=Arc::clone(&plan);
        let _watch=thread::spawn(move || {
            let mut cursor=None::<String>;
            loop {
                let answer=control_client::snapshot(cursor.as_deref()).ok()
                    .and_then(|bytes|serde_json::from_slice::<serde_json::Value>(&bytes).ok());
                if answer.as_ref().is_some_and(|v|v.get("ok").and_then(|x|x.as_bool())==Some(true) &&
                    v.get("unchanged").and_then(|x|x.as_bool())==Some(true)){continue;}
                let desired=answer.as_ref().and_then(|v|{
                    if v.get("ok")?.as_bool()!=Some(true){return None;}
                    let enabled=v.get("enabled")?.as_bool()?;
                    let cursor=v.get("cursor")?.as_str()?.to_owned();
                    if !v.get("hotkeys")?.is_object(){return None;}
                    Some((cursor,enabled,bindings(&serde_json::to_vec(v).ok()?).ok()?))
                });
                let (next, enabled, bindings)=match desired{Some((c,e,b))=>(Some(c),e,b),None=>(None,false,Vec::new())};
                cursor=next;
                {
                    let mut active=worker_plan.lock().unwrap();
                    let old=worker_gate.load(Ordering::Relaxed);
                    if *active!=bindings || (old&1!=0)!=enabled {
                        *active=bindings;
                        worker_gate.store(((old&!1).wrapping_add(2))|u64::from(enabled),Ordering::Release);
                        unsafe{PostThreadMessageW(thread_id,MODE_CHANGED,0,0);}
                    }
                }
                if cursor.is_none(){thread::sleep(Duration::from_millis(500));}
            }
        });
let mut keys=Keys(HashMap::new());

        let mut observed=0;

        let mut next_id=1;
        loop {
            let mut msg:Msg=unsafe{std::mem::zeroed()};
            let status=unsafe{GetMessageW(&mut msg,ptr::null_mut(),0,0)};
            if status<0{return Err(io::Error::last_os_error());}
            if status==0{return Ok(());}
            let snapshot=gate.load(Ordering::Acquire);
            if msg.message==MODE_CHANGED {
                if observed!=snapshot {
                    observed=snapshot;
                    if snapshot&1!=0 {
                        let bindings=plan.lock().unwrap();
                        keys.replace(&bindings,&mut next_id);
                    } else {keys.clear();}
                }
            } else if msg.message==0x0312 && snapshot&1!=0 && snapshot==observed {
                if let Some(binding)=keys.0.get(&(msg.wparam as i32)){
                    let _=send.try_send((binding.action,snapshot,Instant::now()));
                }
            }
        }
    }
}

fn main() -> io::Result<()> {
    let mut args=std::env::args_os().skip(1);
    let mode=args.next();
    #[cfg(windows)]
    if mode.as_deref()==Some(std::ffi::OsStr::new("--check-control")) {
        let name=args.next().and_then(|x|x.into_string().ok())
            .filter(|x|x.strip_prefix(r"\\.\pipe\Duluka.ShadowPlay.Next.Control.v1.test.").is_some_and(|p|!p.is_empty()&&p.bytes().all(|b|b.is_ascii_digit())))
            .ok_or_else(||io::Error::new(io::ErrorKind::InvalidInput,"test pipe name expected"))?;
        return control_client::send("OpenShare",&name);
    }
    if mode.as_deref()==Some(std::ffi::OsStr::new("--check-config")) {
        let path=args.next().ok_or_else(||io::Error::new(io::ErrorKind::InvalidInput,"missing settings file"))?;
        let plan=read_settings(Path::new(&path))?;
        return if plan.is_empty() {Err(io::Error::new(io::ErrorKind::InvalidData,"no bindings"))} else {Ok(())};
    }
    #[cfg(windows)] {desktop::run()}
    #[cfg(not(windows))] {Err(io::Error::new(io::ErrorKind::Unsupported,"Windows only"))}
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn alt_z_is_default(){assert!(bindings(b"{}").unwrap().contains(&Binding{action:"OpenShare",chord:Chord{mods:1,vk:90}}));}
    #[test] fn saved_binding_wins_over_defaults(){
        let b=bindings(br#"{"hotkeys":{"recordtoggle":[18,90]}}"#).unwrap();
        assert!(b.contains(&Binding{action:"RecordToggle",chord:Chord{mods:1,vk:90}}));
        assert!(!b.iter().any(|v|v.action=="OpenShare"));
    }
    #[test] fn ignores_unknown_and_supports_explicit_empty(){
        let b=bindings(br#"{"hotkeys":{"OpenShare":[],"unknown":[18,90]}}"#).unwrap();
        assert!(!b.iter().any(|v|v.action=="OpenShare"||v.chord==Chord{mods:1,vk:90}));
    }
    #[test] fn rejects_malformed_json_and_invalid_chords(){
        assert!(bindings(b"{").is_err());
        assert_eq!(parse_chord(&[90]),None);
        assert_eq!(parse_chord(&[18,90,91,88]),None);
        assert_eq!(parse_chord(&[165,90]),Some(Chord{mods:1,vk:90}));
    }
}
