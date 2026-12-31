use std::sync::{Condvar, Mutex, atomic::{AtomicU64,Ordering}};
use std::time::{Duration, Instant};
static NEXT_GENERATION:AtomicU64=AtomicU64::new(1);
pub(super) fn new_generation()->u64{NEXT_GENERATION.fetch_add(1,Ordering::Relaxed)}
struct Lease{ticket:String, generation:u64, ready:bool, dispatched:bool}
#[derive(Default)]
pub(super) struct Maintenance {
    state: Mutex<Option<Lease>>,
    changed: Condvar,
}
impl Maintenance {
    pub(super) fn begin(&self,ticket:&str)->bool{
        let Ok(mut s)=self.state.lock()else{return false};
        if s.is_some(){return false}
        *s=Some(Lease{ticket:ticket.to_owned(),generation:new_generation(),ready:false,dispatched:false});self.changed.notify_all();true
    }
    pub(super) fn generation(&self)->Option<u64>{self.state.lock().ok()?.as_ref().map(|x|x.generation)}
    pub(super) fn active(&self)->bool{self.generation().is_some()}
    pub(super) fn owns(&self,ticket:&str)->bool{self.state.lock().is_ok_and(|s|s.as_ref().is_some_and(|x|x.ticket==ticket))}
    pub(super) fn ready(&self,ticket:&str)->bool{self.state.lock().is_ok_and(|s|s.as_ref().is_some_and(|x|x.ticket==ticket&&x.ready))}
    pub(super) fn observe_idle(&self,generation:u64,idle:bool){
        if let Ok(mut s)=self.state.lock(){if let Some(x)=s.as_mut(){if x.generation==generation&&x.ready!=idle{x.ready=idle;self.changed.notify_all();}}}
    }
    pub(super) fn wait_ready(&self,ticket:&str,timeout:Duration)->bool{
        let until=Instant::now()+timeout;let Ok(mut s)=self.state.lock()else{return false};
        loop{match s.as_ref(){Some(x) if x.ticket==ticket=>{if x.ready{return true}},_=>return false}
            let left=until.saturating_duration_since(Instant::now());if left.is_zero(){return false}
            let Ok((next,_))=self.changed.wait_timeout(s,left)else{return false};s=next;
        }
    }
    pub(super) fn accept_dispatch(&self,generation:u64,received:bool){
        if let Ok(mut s)=self.state.lock(){if let Some(x)=s.as_mut(){if x.generation==generation{
            if received{x.dispatched=true;}else{*s=None;}self.changed.notify_all();
        }}}
    }
    pub(super) fn wait_dispatch(&self,ticket:&str,timeout:Duration)->bool{
        let until=Instant::now()+timeout;let Ok(mut s)=self.state.lock()else{return false};
        loop{match s.as_ref(){Some(x) if x.ticket==ticket=>{if x.dispatched{return true}},_=>return false}
            let left=until.saturating_duration_since(Instant::now());if left.is_zero(){return false}
            let Ok((next,_))=self.changed.wait_timeout(s,left)else{return false};s=next;
        }
    }
    pub(super) fn clear(&self,ticket:&str){if let Ok(mut s)=self.state.lock(){if s.as_ref().is_some_and(|x|x.ticket==ticket){*s=None;self.changed.notify_all();}}}
    pub(super) fn cancel_all(&self){if let Ok(mut s)=self.state.lock(){*s=None;self.changed.notify_all();}}
}
#[cfg(test)]mod tests{
    use super::*;
    #[test]fn exclusive_and_generation_bound(){
        let m=Maintenance::default();assert!(m.begin("a"));assert!(!m.begin("b"));let a=m.generation().unwrap();
        m.observe_idle(a,true);assert!(m.wait_ready("a",Duration::from_millis(1)));m.clear("a");
        assert!(m.begin("b"));let b=m.generation().unwrap();assert_ne!(a,b);
        m.observe_idle(a,true);assert!(!m.ready("b"));m.observe_idle(b,true);assert!(m.ready("b"));m.cancel_all();assert!(!m.active());
    }
    #[test]fn never_ack_before_idle(){let m=Maintenance::default();assert!(m.begin("a"));assert!(!m.wait_ready("a",Duration::from_millis(2)));m.clear("a");assert!(!m.active());}
 #[test]fn dispatch_requires_current_receipt(){let m=Maintenance::default();assert!(m.begin("a"));let a=m.generation().unwrap();m.observe_idle(a,true);assert!(m.ready("a"));assert!(!m.wait_dispatch("a",Duration::from_millis(1)));m.accept_dispatch(a+1,true);assert!(!m.wait_dispatch("a",Duration::from_millis(1)));m.accept_dispatch(a,true);assert!(m.wait_dispatch("a",Duration::from_millis(1)));}
}