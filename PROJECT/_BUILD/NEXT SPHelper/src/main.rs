#![cfg_attr(windows, windows_subsystem = "windows")]

use std::{collections::{HashMap, HashSet}, fs::File, io::{self, Read}, path::Path};

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
struct Chord { mods: u32, vk: u32 }
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Binding { action: &'static str, chord: Chord }

#[path = "../../../../Common/next_hotkey_policy.rs"]
mod policy;
const NAMES: &[&str] = policy::ACTIVE_ACTIONS;
const DEFAULTS: &[(&str, &[u32])] = &[
    ("OpenShare",&[18,90]),("Screenshot",&[18,112]),("RecordToggle",&[18,120]),("RecordSave",&[18,121]),
    ("DVRToggle",&[18,16,121]),("InstantReplayToggle",&[18,117]),("BroadcastToggle",&[18,119]),
    ("BroadcastPauseToggle",&[16,18,119]),("CameraToggle",&[18,67]),("MicToggle",&[18,77]),("FPS",&[18,82]),
    ("CommentsToggle",&[18,88]),("ModsUI",&[18,114]),("ModsToggle",&[16,18,114]),
    ("NvCameraUI",&[18,113]),("OverlayFocus",&[18,16,84]),
];
fn modifier(key: u32) -> Option<(u8, u16)> {
    Some(match key {
        16 => (4,1), 160 => (4,2), 161 => (4,4),
        17 => (2,8), 162 => (2,16), 163 => (2,32),
        18 => (1,64), 164 => (1,128), 165 => (1,256),
        91 => (8,512), 92 => (8,1024), _ => return None,
    })
}
fn parse_chord(keys: &[u32]) -> Option<Chord> {
    let (mut mods, mut vk) = (0,0);
    for &key in keys {
        if let Some((flag,_)) = modifier(key) {
            if vk!=0 || mods & u32::from(flag)!=0 {return None;}
            mods|=u32::from(flag);
        } else {
            match key {
                8|9|13|19|20|27|32..=46|48..=57|65..=90|93|96..=135|144|145|166..=183|186..=192|219..=223|226 if vk == 0 => vk = key,
                _ => return None,
            }
        }
    }
    let reserved = vk==123 || (mods&3==3 && vk==46) ||
        (mods&1!=0 && matches!(vk,9|27|115)) || (mods&2!=0 && vk==27) ||
        (mods&8!=0 && matches!(vk,9|27|68|69|73|76|82|83|88));
    (mods != 0 && vk != 0 && !reserved).then_some(Chord { mods, vk })
}
// Windows owns the registered modifier set. Validate its payload against the current registration.
fn matches_registered_message(chord: Chord, payload: isize) -> bool {
    let bits=payload as u32;
    (bits & 0xffff)==chord.mods && (bits >> 16)==chord.vk
}

/// Re-arm only after the assignment chord has been released. Check generic and
/// side-specific modifier VKs, and all main keys in the desired registration plan.
fn keys_released(bindings: &[Binding], mut is_down: impl FnMut(u32) -> bool) -> bool {
    const MODIFIER_KEYS: &[u32] = &[16,17,18,91,92,160,161,162,163,164,165];
    !MODIFIER_KEYS.iter().copied().any(&mut is_down) &&
        !bindings.iter().any(|binding| is_down(binding.chord.vk))
}
fn bindings(body: &[u8]) -> io::Result<Vec<Binding>> {
    let body = body.strip_prefix(&[0xef,0xbb,0xbf]).unwrap_or(body);
    let root: serde_json::Value = serde_json::from_slice(body)?;
    if !root.is_object() { return Err(io::Error::new(io::ErrorKind::InvalidData,"settings root must be an object")); }
    let mut claimed = HashSet::new();
    let mut chords = HashSet::new();
    let mut out = Vec::new();
    let mut add = |action, keys: &[u32]| {
        if !policy::is_active(action) || !claimed.insert(action) { return; }
        if let Some(chord) = parse_chord(keys) {
            if chords.insert((chord.mods,chord.vk)) { out.push(Binding { action, chord }); }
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
        fn GetAsyncKeyState(key:i32)->i16;
        fn SetTimer(hwnd:Handle,id:usize,interval:u32,callback:*const c_void)->usize;
        fn KillTimer(hwnd:Handle,id:usize)->i32;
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
        let (send, recv)=mpsc::sync_channel::<(&'static str, u64, String, Instant)>(32);
        let dispatch_gate=Arc::clone(&gate);
        let _dispatch=thread::spawn(move ||{
            while let Ok((action,state,cursor,queued))=recv.recv(){
                if state&1!=0 && state==dispatch_gate.load(Ordering::Acquire) &&
                    queued.elapsed()<Duration::from_millis(750){
                    let _=control_client::send_live(action,&cursor,control_client::PIPE);
                }
            }
        });
        let worker_gate=Arc::clone(&gate);
        let plan=Arc::new(Mutex::new((Vec::<Binding>::new(),None::<String>)));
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
                let cursor_changed=cursor!=next;
                cursor=next;
                {
                    let mut active=worker_plan.lock().unwrap();
                    let old=worker_gate.load(Ordering::Relaxed);
                    if cursor_changed || active.0!=bindings || (old&1!=0)!=enabled {
                        *active=(bindings,cursor.clone());
                        worker_gate.store(((old&!1).wrapping_add(2))|u64::from(enabled),Ordering::Release);
                        unsafe{PostThreadMessageW(thread_id,MODE_CHANGED,0,0);}
                    }
                }
                if cursor.is_none(){thread::sleep(Duration::from_millis(500));}
            }
        });
        let mut keys=Keys(HashMap::new());
        let mut desired=0;
        let mut observed=0;
        let mut registered_cursor:Option<String>=None;
        let mut rearm_timer=0usize;
        let mut next_id=1;
        loop {
            let mut msg:Msg=unsafe{std::mem::zeroed()};
            let status=unsafe{GetMessageW(&mut msg,ptr::null_mut(),0,0)};
            if status<0{return Err(io::Error::last_os_error());}
            if status==0{return Ok(());}
            let snapshot=gate.load(Ordering::Acquire);

            // Any authoritative cursor/plan change revokes old registrations,
            // even when a disabled-and-resumed cycle gives the same bindings.
            if desired!=snapshot {
                desired=snapshot;
                keys.clear();
                observed=0;
                registered_cursor=None;
                if rearm_timer!=0 {
                    unsafe{KillTimer(ptr::null_mut(),rearm_timer);}
                    rearm_timer=0;
                }
            }
            if desired&1!=0 && observed!=desired {
                let active=plan.lock().unwrap();
                if gate.load(Ordering::Acquire)==desired {
                    if keys_released(&active.0,|vk| unsafe{GetAsyncKeyState(vk as i32)}<0) {
                        keys.replace(&active.0,&mut next_id);
                        registered_cursor=active.1.clone();
                        observed=desired;
                        if rearm_timer!=0 {
                            unsafe{KillTimer(ptr::null_mut(),rearm_timer);}
                            rearm_timer=0;
                        }
                    } else if rearm_timer==0 {
                        // Use the owner's message queue, not a second hotkey
                        // registrar. A held chord can never force registration.
                        rearm_timer=unsafe{SetTimer(ptr::null_mut(),0,25,ptr::null())};
                        if rearm_timer==0 {return Err(io::Error::last_os_error());}
                    }
                }
            }

            // No stale WM_HOTKEY may dispatch while waiting for release or
            // from a revoked plan. Registration IDs are never reused.
            if msg.message==0x0312 && snapshot&1!=0 && snapshot==observed &&
                snapshot==gate.load(Ordering::Acquire) {
                if let Some(binding)=keys.0.get(&(msg.wparam as i32)){
                    if !matches_registered_message(binding.chord,msg.lparam) { continue; }
                    if let Some(cursor)=registered_cursor.as_ref(){
                        let _=send.try_send((binding.action,snapshot,cursor.clone(),Instant::now()));
                    }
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
    #[test] fn modern_osc_defaults(){let b=bindings(b"{}").unwrap();assert!(b.contains(&Binding{action:"FPS",chord:Chord{mods:1,vk:82}}));assert!(b.contains(&Binding{action:"DVRToggle",chord:Chord{mods:5,vk:121}}));assert!(b.contains(&Binding{action:"RecordSave",chord:Chord{mods:1,vk:121}}));}
    #[test] fn saved_binding_wins_over_defaults(){
        let b=bindings(br#"{"hotkeys":{"recordtoggle":[18,90]}}"#).unwrap();
        assert!(b.contains(&Binding{action:"RecordToggle",chord:Chord{mods:1,vk:90}}));
        assert!(!b.iter().any(|v|v.action=="OpenShare"));
    }
    #[test] fn ignores_unknown_and_supports_explicit_empty(){
        let b=bindings(br#"{"hotkeys":{"OpenShare":[],"unknown":[18,90]}}"#).unwrap();
        assert!(!b.iter().any(|v|v.action=="OpenShare"||v.chord==Chord{mods:1,vk:90}));
    }
    #[test] fn left_right_modifiers_normalize_and_rearm_requires_release(){
        for (left,right,generic,flags) in [(160,161,16,4),(162,163,17,2),(164,165,18,1),(91,92,91,8)] {
            assert_eq!(parse_chord(&[left,90]),Some(Chord{mods:flags,vk:90}));
            assert_eq!(parse_chord(&[right,90]),parse_chord(&[generic,90]));
            let plan=[Binding{action:"OpenShare",chord:Chord{mods:flags,vk:90}}];
            assert!(!keys_released(&plan,|vk|vk==left));
            assert!(!keys_released(&plan,|vk|vk==right));
            assert!(!keys_released(&plan,|vk|vk==90));
            assert!(keys_released(&plan,|_|false));
        }
    }
    #[test] fn dormant_defaults_and_overrides_never_claim_physical_chords(){
        let defaults=bindings(b"{}").unwrap();
        for action in ["PTT","ModsToggle","InstantReplayToggle","CameraToggle","BroadcastToggle",
            "BroadcastPauseToggle","CommentsToggle","OverlayFocus","OverlayASwitch","OverlayBSwitch",
            "OverlayCSwitch","OcToolUIToggle"] {
            assert!(!NAMES.contains(&action),"{action}");
            assert!(!defaults.iter().any(|b| b.action==action),"{action}");
        }
        // A dormant override cannot claim Alt+Z, Alt+F1 or Alt+F3 ahead of
        // the active defaults; active edits can use hidden default chords.
        let custom=bindings(br#"{"hotkeys":{"modstoggle":[18,90],
            "instantreplaytoggle":[18,112],"PTT":[18,114],
            "PMOCOverlayCycle":[18,117],"ModsPreset1":[18,16,114]}}"#).unwrap();
        for (action,keys) in [("OpenShare",vec![18,90]),("Screenshot",vec![18,112]),
            ("ModsUI",vec![18,114]),("PMOCOverlayCycle",vec![18,117]),
            ("ModsPreset1",vec![18,16,114])] {
            assert!(custom.contains(&Binding{action,chord:parse_chord(&keys).unwrap()}),"{action}");
        }
    }
    #[test] fn native_perfmon_actions_are_known_but_have_no_invented_defaults(){
        let actions=["PMOCOverlayCycle","PMOCOverlayVisibility","PMOCLoggingToggle","PMOCResetAverageMetrics"];
        let defaults=bindings(b"{}").unwrap();
        for action in actions {
            assert!(NAMES.contains(&action));
            assert!(!defaults.iter().any(|b|b.action==action));
        }
        let custom=bindings(br#"{"hotkeys":{"PMOCOverlayCycle":[17,82],"PMOCOverlayVisibility":[18,86],"PMOCLoggingToggle":[16,76],"PMOCResetAverageMetrics":[17,16,82]}}"#).unwrap();
        for action in actions { assert!(custom.iter().any(|b|b.action==action)); }
    }
    #[test] fn reserved_and_non_keyboard_keys_fail_closed(){
        for keys in [&[17,18,46][..],&[16,17,18,46],&[18,9],&[18,27],&[18,115],&[17,27],&[91,82],&[92,76],&[17,123],&[18,1],&[17,0]] {
            assert_eq!(parse_chord(keys),None,"{keys:?}");
        }
        assert!(parse_chord(&[17,18,112]).is_some());
        assert!(parse_chord(&[91,90]).is_some());
        assert_eq!(parse_chord(&[]),None);
        assert_eq!(parse_chord(&[0]),None);
    }
    #[test] fn rejects_malformed_json_and_invalid_chords(){
        assert!(bindings(b"{").is_err());
        assert_eq!(parse_chord(&[90]),None);
        assert_eq!(parse_chord(&[18,90,91,88]),None);
        assert_eq!(parse_chord(&[165,90]),Some(Chord{mods:1,vk:90}));
    }
}

#[cfg(test)]
mod native_tests {
    use super::*;
    #[test] fn modifier_order_irrelevant_and_duplicates_rejected(){
        assert_eq!(parse_chord(&[18,16,90]),parse_chord(&[16,18,90]));
        assert!(parse_chord(&[18,164,90]).is_none());
        assert!(parse_chord(&[18,90,16]).is_none());
        let plan=bindings(br#"{"hotkeys":{"OpenShare":[18,16,90],"RecordToggle":[16,18,90]}}"#).unwrap();
        assert_eq!(plan.iter().filter(|x|x.chord.mods==5&&x.chord.vk==90).count(),1);
    }
    #[test] fn function_key_combinations_native_payload(){
        for vk in 112u32..=123 {
            for mods in [&[18][..],&[18,16],&[16,18]] {
                let mut keys=mods.to_vec();keys.push(vk);
                let c=parse_chord(&keys);
                if vk==115||vk==123 {assert!(c.is_none());continue;}
                let c=c.unwrap();
                let p=((vk<<16)|c.mods) as isize;
                assert!(matches_registered_message(c,p));
                assert!(!matches_registered_message(c,p^2));
                assert!(!matches_registered_message(c,p^(1<<16)));
            }
        }
    }
    #[test] fn native_message_requires_exact_registered_binding(){
        let c=parse_chord(&[18,90]).unwrap();
        assert!(matches_registered_message(c,0x005a0001));
        assert!(!matches_registered_message(c,0x005a0005));
        assert!(!matches_registered_message(c,0x005b0001));
    }
}