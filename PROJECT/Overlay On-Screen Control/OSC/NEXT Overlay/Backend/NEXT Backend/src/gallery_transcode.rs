use std::{collections::HashMap,fs,io,path::{Path,PathBuf},process::{Command,Stdio},sync::{Mutex,OnceLock},time::{Duration,Instant,SystemTime}};
use serde_json::{json,Value};
use sha2::{Digest,Sha256};
use super::Media;
const SEGMENT:u64=2;
const LIMIT:u64=512*1024*1024;
static PROBE:OnceLock<Mutex<HashMap<String,Value>>>=OnceLock::new();
static GENERATE:OnceLock<Mutex<()>>=OnceLock::new();
fn hash(m:&Media,part:&str)->String{let mut h=Sha256::new();h.update(b"next-native-gallery-webm-v2-2s");h.update(m.path.to_string_lossy().as_bytes());h.update(m.size.to_le_bytes());h.update(m.modified.to_le_bytes());h.update(part);format!("{:x}",h.finalize())}
fn tools()->Option<PathBuf>{let p=std::env::current_exe().ok()?.parent()?.join("GalleryMedia");if p.join("ffmpeg.exe").is_file()&&p.join("ffprobe.exe").is_file(){Some(p)}else{None}}
fn child(exe:&Path)->Command{let mut c=Command::new(exe);c.stdin(Stdio::null()).stderr(Stdio::null());#[cfg(windows)]{use std::os::windows::process::CommandExt;c.creation_flags(0x08000000);}c}
fn bounded(c:&mut Command,timeout:Duration)->io::Result<std::process::Output>{let mut p=c.spawn()?;let start=Instant::now();loop{if p.try_wait()?.is_some(){return p.wait_with_output()}if start.elapsed()>timeout{let _=p.kill();let _=p.wait();return Err(io::Error::new(io::ErrorKind::TimedOut,"gallery decode timed out"))}std::thread::sleep(Duration::from_millis(35))}}
pub(super) fn info(m:&Media)->Option<Value>{let key=hash(m,"metadata");let lock=PROBE.get_or_init(Default::default);if let Some(v)=lock.lock().ok()?.get(&key){return Some(v.clone())}
 let p=tools()?;let out=bounded(child(&p.join("ffprobe.exe")).args(["-v","error","-show_entries","format=duration:stream=codec_type","-of","json"]).arg(&m.path).stdout(Stdio::piped()),Duration::from_secs(8)).ok()?;
 if !out.status.success()||out.stdout.len()>65536{return None}
 let data:Value=serde_json::from_slice(&out.stdout).ok()?;let d=data["format"]["duration"].as_str()?.parse::<f64>().ok()?;if !d.is_finite()||d<=0.0{return None}
 let streams=data["streams"].as_array()?;if !streams.iter().any(|s|s["codec_type"]=="video"){return None}let v=json!({"duration":d,"segmentDuration":SEGMENT,"audio":streams.iter().any(|s|s["codec_type"]=="audio")});
 let mut c=lock.lock().ok()?;if c.len()>=256{c.clear()}c.insert(key,v.clone());Some(v)}
fn dir()->Option<PathBuf>{let p=PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("Duluka Studios").join("ShadowPlay NEXT").join("GalleryPlayback-v1");fs::create_dir_all(&p).ok()?;let meta=fs::symlink_metadata(&p).ok()?;if meta.is_dir()&&!meta.file_type().is_symlink(){Some(p)}else{None}}
fn valid(p:&Path)->bool{fs::symlink_metadata(p).is_ok_and(|m|m.is_file()&&!m.file_type().is_symlink()&&m.len()>0&&m.len()<=32*1024*1024)}
fn trim(p:&Path){let Ok(it)=fs::read_dir(p)else{return};let mut files=Vec::new();let mut total=0u64;for f in it.take(8192).flatten(){let p=f.path();if p.extension().and_then(|e|e.to_str())!=Some("webm"){continue}let Ok(meta)=fs::symlink_metadata(&p)else{continue};if !meta.is_file()||meta.file_type().is_symlink(){continue}total+=meta.len();files.push((meta.modified().unwrap_or(SystemTime::UNIX_EPOCH),p,meta.len()))}if total>LIMIT{files.sort_by_key(|v|v.0);for(_,p,n)in files{if total<=LIMIT{break}if fs::remove_file(p).is_ok(){total-=n}}}}
pub(super) fn segment(m:&Media,start:u64,track:&str)->Option<PathBuf>{
 if start%SEGMENT!=0||!matches!(track,"video"|"audio"){return None}
 let info=info(m)?;if start as f64>=info["duration"].as_f64()?||track=="audio"&&info["audio"]!=true{return None}
 let p=dir()?;let key=hash(m,&format!("{start}-{track}"));let final_path=p.join(format!("{key}.webm"));if valid(&final_path){return Some(final_path)}
 let _guard=GENERATE.get_or_init(Default::default).lock().ok()?;if valid(&final_path){return Some(final_path)}
 let ff=tools()?.join("ffmpeg.exe");let tmp=p.join(format!("{key}.{}.tmp.webm",std::process::id()));let offset=format!("{:.2}",start as f64+0.05);
 let duration=SEGMENT.to_string();let gop=(SEGMENT*30).to_string();let mut c=child(&ff);c.stdout(Stdio::null()).args(["-nostdin","-v","error","-n","-ss",&start.to_string(),"-i"]).arg(&m.path);
 if track=="video"{c.args(["-map","0:v:0","-an","-sn","-dn","-t",&duration,"-c:v","libvpx","-deadline","realtime","-cpu-used","8","-b:v","4M","-g",&gop,"-vf","scale=1280:720:force_original_aspect_ratio=decrease","-r","30","-threads","2"]);}else{c.args(["-map","0:a:0","-vn","-sn","-dn","-t",&duration,"-c:a","libvorbis","-ac","2","-ar","48000","-af","asetpts=PTS+0.01/TB","-b:a","128k"]);}
 c.args(["-output_ts_offset",&offset,"-cluster_time_limit","10000","-f","webm"]).arg(&tmp);
 let out=bounded(&mut c,Duration::from_secs(25)).ok();if out.is_none_or(|v|!v.status.success())||!valid(&tmp){let _=fs::remove_file(&tmp);return None}
 if fs::rename(&tmp,&final_path).is_err(){let _=fs::remove_file(&tmp);}if !valid(&final_path){return None}trim(&p);Some(final_path)
}