/// Authenticated, generation-bound retirement. A verified receipt on the
/// original pipe is required before the worker is allowed to exit.
use std::sync::{Condvar,Mutex};
use std::time::{Duration,Instant};
use super::setup_maintenance::new_generation;
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]enum Phase{#[default] Idle,Pending,Ready,Denied,Committed}
#[derive(Default)]struct State{phase:Phase,generation:u64}
#[derive(Default)]pub(super) struct Retirement{state:Mutex<State>,changed:Condvar}
impl Retirement{
 pub(super) fn pending_generation(&self)->Option<u64>{let s=self.state.lock().ok()?;(s.phase==Phase::Pending).then_some(s.generation)}
 pub(super) fn pending(&self)->bool{self.pending_generation().is_some()}
 pub(super) fn request_generation(&self)->Option<u64>{
  let mut s=self.state.lock().ok()?;if s.phase!=Phase::Idle{return None}
  let generation=new_generation();s.generation=generation;s.phase=Phase::Pending;self.changed.notify_all();
  let until=Instant::now()+Duration::from_secs(15);
  while s.generation==generation&&s.phase==Phase::Pending{
   let (next,_)=self.changed.wait_timeout(s,until.saturating_duration_since(Instant::now())).ok()?;s=next;
   if Instant::now()>=until{break}
  }
  if s.generation!=generation{return None}
  if s.phase==Phase::Ready{return Some(generation)}
  s.phase=Phase::Idle;self.changed.notify_all();None
 }
 #[cfg(test)]pub(super) fn request(&self)->bool{self.request_generation().is_some()}
 pub(super) fn decide_for(&self,generation:u64,idle:bool)->bool{
  let Ok(mut s)=self.state.lock()else{return false};if s.generation!=generation||s.phase!=Phase::Pending{return false}
  s.phase=if idle{Phase::Ready}else{Phase::Denied};self.changed.notify_all();idle
 }
 #[cfg(test)]pub(super) fn decide(&self,idle:bool)->bool{self.pending_generation().is_some_and(|g|self.decide_for(g,idle))}
 pub(super) fn reply_sent_for(&self,generation:u64,received:bool){
  if let Ok(mut s)=self.state.lock(){if s.generation==generation&&s.phase==Phase::Ready{s.phase=if received{Phase::Committed}else{Phase::Idle};self.changed.notify_all();}}
 }
 #[cfg(test)]pub(super) fn reply_sent(&self,received:bool){let g=self.state.lock().ok().map(|s|s.generation);if let Some(g)=g{self.reply_sent_for(g,received)}}
 pub(super) fn wait_commit_for(&self,generation:u64)->bool{
  let Ok(mut s)=self.state.lock()else{return false};let until=Instant::now()+Duration::from_secs(12);
  while s.generation==generation&&s.phase==Phase::Ready{
   let Ok((next,_))=self.changed.wait_timeout(s,until.saturating_duration_since(Instant::now()))else{return false};s=next;
   if Instant::now()>=until{break}
  }
  if s.generation!=generation{return false}
  if s.phase==Phase::Committed{return true}s.phase=Phase::Idle;self.changed.notify_all();false
 }
 #[cfg(test)]pub(super) fn wait_commit(&self)->bool{let g=self.state.lock().ok().map(|s|s.generation);g.is_some_and(|g|self.wait_commit_for(g))}
 pub(super) fn cancel(&self){if let Ok(mut s)=self.state.lock(){s.phase=Phase::Idle;s.generation=new_generation();self.changed.notify_all();}}
}
#[cfg(test)]mod tests{
 use super::*;use std::{sync::Arc,thread};
 fn pending(g:&Retirement)->u64{let until=Instant::now()+Duration::from_secs(2);loop{if let Some(x)=g.pending_generation(){return x}assert!(Instant::now()<until);thread::sleep(Duration::from_millis(1));}}
 #[test]fn active_is_denied_and_retryable(){let g=Arc::new(Retirement::default());let x=g.clone();let t=thread::spawn(move||x.request_generation());let a=pending(&g);assert!(!g.decide_for(a,false));assert!(t.join().unwrap().is_none());let x=g.clone();let t=thread::spawn(move||x.request_generation());let b=pending(&g);assert_ne!(a,b);assert!(!g.decide_for(a,true));assert!(g.decide_for(b,true));assert_eq!(t.join().unwrap(),Some(b));g.reply_sent_for(a,true);g.reply_sent_for(b,true);assert!(g.wait_commit_for(b));}
 #[test]fn write_failure_does_not_exit(){let g=Arc::new(Retirement::default());let x=g.clone();let t=thread::spawn(move||x.request_generation());let e=pending(&g);assert!(g.decide_for(e,true));assert_eq!(t.join().unwrap(),Some(e));g.reply_sent_for(e,false);assert!(!g.wait_commit_for(e));}
 #[test]fn cancel_and_duplicate_are_rejected(){let g=Arc::new(Retirement::default());let x=g.clone();let t=thread::spawn(move||x.request_generation());let e=pending(&g);assert!(g.request_generation().is_none());g.cancel();assert!(t.join().unwrap().is_none());assert!(!g.decide_for(e,true));}
}