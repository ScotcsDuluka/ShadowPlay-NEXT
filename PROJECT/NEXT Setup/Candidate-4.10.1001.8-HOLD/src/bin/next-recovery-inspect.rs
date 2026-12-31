//! Local read-only diagnostic of the exact Product recovery proof. Does not
//! start/stop tasks or services, change files, recover, install or publish.
#[path="../startup_elevation.rs"] mod startup_elevation;
use next_rust_setup::identity_transaction::recovery;
fn main(){
    let path=match std::env::var_os("ProgramFiles") {Some(p)=>std::path::PathBuf::from(p).join("Duluka Studios\u{2122}").join("ShadowPlay NEXT"),None=>{eprintln!("ProgramFiles unavailable");return}};
    match startup_elevation::desktop_owner_mode(){
       Err(e)=>eprintln!("Desktop proof: {e}"),
       Ok((id,full))=>{println!("Verified desktop, full-admin mode={full}");match recovery::inspect_fresh_committed_for_replacement(&path,&id.sid){Ok(Some(p))=>println!("Verified pending Global replacement proof: version {}",p.global_version),Ok(None)=>println!("No eligible pending Global replacement"),Err(e)=>eprintln!("Pending recovery safety check: {e}")}}
    }
}