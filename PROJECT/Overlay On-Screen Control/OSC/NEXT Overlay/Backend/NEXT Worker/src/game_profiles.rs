// NEXT Worker: event-driven Game Profile data owner (container remains authoritative).
// One sleeping Rust worker thread per Backend, no background timer, no polling,
// no additional process. Each confirmed overlay opening schedules one refresh.
// A generation barrier prevents in-flight pre-write snapshots from becoming current.
#[path = "gpu_http.rs"] mod gpu_http;
#[path = "gpu_restart.rs"] mod gpu_restart;
#[path = "gpu_policy.rs"] mod gpu_policy;
use serde_json::{json,Value};
use std::{io,net::SocketAddr,sync::{Arc,Condvar,Mutex},thread,time::{Duration,Instant}};

pub(super) const INTERNAL_PREFIX:&str="/v1/internal/game-profiles/";
const CONTAINER:&str="127.0.0.1:59012";
type Reply=(u16,Value);
type Fetch= dyn Fn(&str,&str,&[u8])->Reply+Send+Sync+'static;
#[derive(Clone)] pub(super) struct Worker(Arc<Controller>);
struct Controller { inner:Arc<Inner>, fetch:Arc<Fetch> }
struct Inner { state:Mutex<Cache>, changed:Condvar, write_gate:Mutex<()> }
#[derive(Default)] struct Cache {
    generation:u64,
    pending:bool,
    fetching:bool,
    result:Option<Reply>,
    refresh_failure:Option<Reply>,
    shutdown:bool,
}
impl Drop for Controller {
    fn drop(&mut self){let mut c=self.inner.state.lock().unwrap_or_else(|e|e.into_inner()); c.shutdown=true;self.inner.changed.notify_all();}
}
fn unavailable(status:u16,reason:&str)->Reply {(status,json!({"error":reason}))}
fn fetch_container(method:&str,route:&str,body:&[u8])->Reply {
    let address:SocketAddr=CONTAINER.parse().expect("fixed loopback");
    if route=="/v1/gpu/preference/mode" {
        // The exact saved desktop profile must still exist in Container USER.
        // Backend owns this one native policy transaction while Container retains
        // the specific-GPU and remove operations.
        return gpu_policy::apply(body,|exe|saved_profile_exists(address,exe));
    }
    if route=="/v1/gpu/restart" {
        // Backend has already authenticated the Helper and validated the body.
        // Container remains the authoritative saved profile owner; check the exact
        // record fresh, before closing and again before launching.
        return gpu_restart::restart(body, |exe|saved_profile_exists(address,exe))
    }
    let result=if method=="GET" && route=="/v1/gpu/file-picker/executable" {gpu_http::request_picker_lifetime(address)} else {gpu_http::request_upstream(address,method,route,body)};
    match result {
        Ok(bytes)=>gpu_http::response(&bytes).unwrap_or_else(||unavailable(502,"invalid_game_profile_response")),
        Err(e) if matches!(e.kind(),io::ErrorKind::TimedOut|io::ErrorKind::WouldBlock)=>unavailable(504,"game_profile_service_timeout"),
        Err(_)=>unavailable(502,"game_profile_service_unavailable"),
    }
}
fn saved_profile_exists(address:SocketAddr,exe:&str)->Option<bool>{
    let (status,value)=gpu_http::response(&gpu_http::request_upstream(address,"GET","/v1/gpu/profiles",&[]).ok()?)?;
    if !(200..300).contains(&status){return None}
    let profiles=value["profiles"].as_array()?;
    let count=profiles.iter().filter(|profile|profile["exePath"].as_str().is_some_and(|p|p.eq_ignore_ascii_case(exe))).count();
    match count {0=>Some(false),1=>Some(true),_=>None}
}
impl Worker {
    pub(super) fn new()->Self {
        #[cfg(not(test))] { let worker=Self::with_fetch(fetch_container); worker.opened(); worker }
        // Native Backend protocol unit tests must never reach a live Container.
        #[cfg(test)] {Self::with_fetch(|_,_,_|unavailable(503,"test_container_unavailable"))}
    }
    fn with_fetch(fetch:impl Fn(&str,&str,&[u8])->Reply+Send+Sync+'static)->Self {
        let inner=Arc::new(Inner{state:Mutex::new(Cache::default()),changed:Condvar::new(),write_gate:Mutex::new(())});
        let fetch:Arc<Fetch>=Arc::new(fetch);
        let (bg,bg_fetch)=(inner.clone(),fetch.clone());
        thread::Builder::new().name("NEXT Worker / Game Profiles".into()).spawn(move|| {
            loop {
                let mut c=bg.state.lock().unwrap_or_else(|e|e.into_inner());
                while !c.pending && !c.shutdown {c=bg.changed.wait(c).unwrap_or_else(|e|e.into_inner());}
                if c.shutdown{return}
                c.pending=false;c.fetching=true;
                let generation=c.generation;
                drop(c);
                let _gate=bg.write_gate.lock().unwrap_or_else(|e|e.into_inner());
                // A write or a newer open may have happened while waiting for the gate.
                let mut c=bg.state.lock().unwrap_or_else(|e|e.into_inner());
                if c.generation!=generation {c.fetching=false;bg.changed.notify_all();continue}
                drop(c);
                let mut data=bg_fetch("GET","/v1/gpu/manager",&[]);
                if (200..300).contains(&data.0) &&
                    (!data.1["profiles"].is_array() || !data.1["adapters"].is_array()) {
                    data=unavailable(502,"invalid_gpu_manager_snapshot");
                }
                let mut c=bg.state.lock().unwrap_or_else(|e|e.into_inner());
                if c.generation==generation {
                    if (200..300).contains(&data.0) {c.result=Some(data);c.refresh_failure=None;}
                    else {c.refresh_failure=Some(data.clone());if c.result.is_none(){c.result=Some(data);}}
                }
                c.fetching=false;bg.changed.notify_all();
            }
        }).expect("start NEXT Worker");
        Self(Arc::new(Controller{inner,fetch}))
    }
    fn invalidate(&self,prepare:bool){
        let mut c=self.0.inner.state.lock().unwrap_or_else(|e|e.into_inner());
        c.generation=c.generation.wrapping_add(1);
        if !prepare {c.result=None;}
        c.refresh_failure=None;
        c.pending|=prepare;
        self.0.inner.changed.notify_all();
    }
    pub(super) fn opened(&self){self.invalidate(true);}
    fn manager(&self)->Reply {self.manager_snapshot(true)}
    fn manager_snapshot(&self,fresh:bool)->Reply {
        let i=&self.0.inner;
        let deadline=Instant::now()+Duration::from_secs(12);
        let mut c=i.state.lock().unwrap_or_else(|e|e.into_inner());
        // Retry on explicit page entry if the last preparation failed; never retry on a timer.
        if c.result.as_ref().is_some_and(|r|!(200..300).contains(&r.0)){c.result=None;c.refresh_failure=None;}
        loop {
            let refreshing=c.pending||c.fetching;
            if fresh && !refreshing {if let Some(failure)=&c.refresh_failure{return failure.clone()}}
            if let Some(r)=&c.result {
                if !fresh || !refreshing {
                    let mut value=r.clone();
                    if !fresh && (200..300).contains(&value.0) {value.1["nextSnapshotRefreshing"]=json!(refreshing);value.1["nextSnapshotStale"]=json!(c.refresh_failure.is_some());}
                    return value;
                }
            }
            if !c.pending && !c.fetching {
                c.pending=true;i.changed.notify_all();
            }
            let remaining=deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero(){return unavailable(504,"game_profile_worker_timeout")}
            let (next,t)=i.changed.wait_timeout(c,remaining).unwrap_or_else(|e|e.into_inner());
            c=next;
            if t.timed_out() && (c.result.is_none() || (fresh && (c.pending||c.fetching))){return unavailable(504,"game_profile_worker_timeout")}
        }
    }
    pub(super) fn handle(&self,method:&str,path:&str,body:&[u8])->Reply {
        let Some(suffix)=path.strip_prefix(INTERNAL_PREFIX) else{return unavailable(404,"game_profile_route_not_found")};
        if method=="GET" && body.is_empty(){
            if suffix=="file-picker/executable" {return (self.0.fetch)(method,"/v1/gpu/file-picker/executable",body)}
            if suffix=="manager" { return self.manager_snapshot(false) }
            if suffix=="manager-fresh" { return self.manager() }
        }
        let route=match (method,suffix){
            ("POST","profiles/add")=>"/v1/gpu/profiles/add",
            ("POST","profiles/save")=>"/v1/gpu/profiles/save",
            ("POST","profiles/remove")=>"/v1/gpu/profiles/remove",
            ("POST","preference/apply")=>"/v1/gpu/preference/apply",
            ("POST","preference/mode")=>"/v1/gpu/preference/mode",
            ("POST","preference/remove")=>"/v1/gpu/preference/remove",
            ("POST","restart")=>"/v1/gpu/restart",
            _=>return unavailable(404,"game_profile_route_not_found")
        };
        let Some(body)=gpu_http::payload(route,method,body) else{return unavailable(400,"invalid_game_profile_request")};
        let _gate=self.0.inner.write_gate.lock().unwrap_or_else(|e|e.into_inner());
        self.invalidate(false);
        let result=(self.0.fetch)(method,route,&body);
        // Even a failed/partial upstream write invalidates the old snapshot.
        self.invalidate(false);
        result
    }
}
#[cfg(test)] mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize,Ordering};
    fn ok(n:usize)->Reply{(200,json!({"profiles":[],"adapters":[],"sequence":n}))}
    #[test] fn prefetch_once_per_open_and_idle_without_polling(){
        let count=Arc::new(AtomicUsize::new(0));let c=count.clone();
        let worker=Worker::with_fetch(move|_,_,_|ok(c.fetch_add(1,Ordering::SeqCst)+1));
        assert_eq!(count.load(Ordering::SeqCst),0);
        worker.opened();assert_eq!(worker.manager().1["sequence"],1);
        assert_eq!(worker.manager().1["sequence"],1);
        thread::sleep(Duration::from_millis(30));assert_eq!(count.load(Ordering::SeqCst),1);
        worker.opened();assert_eq!(worker.manager().1["sequence"],2);
        assert_eq!(count.load(Ordering::SeqCst),2);
    }
    #[test] fn mutation_invalidates_cache_and_does_not_fetch_until_requested(){
        let count=Arc::new(AtomicUsize::new(0));let c=count.clone();
        let worker=Worker::with_fetch(move|method,_,_|if method=="GET"{ok(c.fetch_add(1,Ordering::SeqCst)+1)}else{(200,json!({"saved":true}))});
        worker.opened();assert_eq!(worker.manager().1["sequence"],1);
        let result=worker.handle("POST","/v1/internal/game-profiles/profiles/save",br#"{"exePath":"C:/Games/X.exe","name":"X"}"#);
        assert_eq!(result.0,200);assert_eq!(count.load(Ordering::SeqCst),1);
        assert_eq!(worker.manager().1["sequence"],2);
        assert_eq!(worker.handle("POST","/v1/internal/game-profiles/profiles/save",b"{}").0,400);
        assert_eq!(worker.manager().1["sequence"],2);
    }
    #[test] fn stale_inflight_generation_is_discarded(){
        let count=Arc::new(AtomicUsize::new(0));let c=count.clone();
        let (started,first_started)=std::sync::mpsc::channel();
        let (release,blocked)=std::sync::mpsc::channel();let blocked=Mutex::new(blocked);
        let worker=Worker::with_fetch(move|_,_,_|{
            let n=c.fetch_add(1,Ordering::SeqCst)+1;
            if n==1{started.send(()).unwrap();blocked.lock().unwrap().recv_timeout(Duration::from_secs(3)).unwrap();}
            ok(n)
        });
        worker.opened();first_started.recv_timeout(Duration::from_secs(2)).unwrap();
        worker.opened();release.send(()).unwrap();assert_eq!(worker.manager().1["sequence"],2);
        assert_eq!(count.load(Ordering::SeqCst),2);
    }
    #[test] fn prior_snapshot_available_during_open_refresh(){
        let n=Arc::new(AtomicUsize::new(0));let count=n.clone();
        let (started,entered)=std::sync::mpsc::channel();let (release,hold)=std::sync::mpsc::channel();let hold=Mutex::new(hold);
        let worker=Worker::with_fetch(move|_,_,_|{let v=count.fetch_add(1,Ordering::SeqCst)+1;if v==2{started.send(()).unwrap();hold.lock().unwrap().recv_timeout(Duration::from_secs(2)).unwrap();}ok(v)});
        worker.opened();assert_eq!(worker.manager().1["sequence"],1);worker.opened();entered.recv_timeout(Duration::from_secs(2)).unwrap();
        let cached=worker.manager_snapshot(false);assert_eq!(cached.1["sequence"],1);assert_eq!(cached.1["nextSnapshotRefreshing"],true);
        release.send(()).unwrap();assert_eq!(worker.manager().1["sequence"],2);assert_eq!(n.load(Ordering::SeqCst),2);
    }
    #[test] fn malformed_snapshot_never_becomes_ready(){
        let worker=Worker::with_fetch(|_,_,_|(200,json!({"profiles":[]})));
        assert_eq!(worker.manager().0,502);
    }
}
