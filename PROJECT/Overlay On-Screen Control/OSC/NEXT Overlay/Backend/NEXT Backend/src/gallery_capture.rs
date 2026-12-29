//! Private TEST admission of immutable Capture-owned verified media receipts.
//! No renderer-provided path; no file movement or capture state mutation.
use super::{gallery_inventory, prefs, SharedState};
use serde_json::{json, Value};
use std::{collections::{HashSet,HashMap}, sync::Arc, time::{Duration,Instant}};

const LEDGER: &str = "galleryCaptureDelivered";

fn key(value: &Value) -> Option<String> {
    let id = |name: &str| value[name].as_str().filter(|s| {
        (1..=64).contains(&s.len()) && s.bytes().all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-'|b'_'))
    });
    Some(format!("{}:{}:{}", id("runtimeId")?, id("jobId")?, id("sessionId")?))
}

// Admission and delivery are separate: a verified card can be restored from
// the owner's receipt after backend restart, without replaying its toast.
fn apply(state: &SharedState, root: &str, receipt: &Value) -> bool {
    let Some(identity) = key(receipt) else { return false };
    let Ok(mut rt) = state.runtime.lock() else { return false };
    let doc = rt.store.snapshot();
    if prefs(&doc)["path"].as_str() != Some(root) || super::approved_test_root(root).is_none() {
        return false; // no registration or publication for an obsolete root
    }
    let Ok(event) = gallery_inventory::register_capture_receipt(root, receipt) else { return false };
    let mut ledger = doc["values"][LEDGER].as_array().cloned().unwrap_or_default();
    if ledger.iter().any(|v| v.as_str() == Some(&identity)) {
        return true; // card admission remains idempotent
    }
    if ledger.len() >= 4096 { return false; }
    ledger.push(json!(identity));
    let rev = doc["revision"].as_u64().unwrap_or(0);
    // Commit before publish. On ambiguous crash, prefer no duplicate toast;
    // a rehydrated gallery can still read its one verified card.
    if rt.store.patch(rev,json!({(LEDGER):ledger})).is_err() { return false; }
    if super::super::push_event(&mut rt,"Gallery","GalleryNotifications",event.to_string()).is_err() {
        return false;
    }
    state.changed.notify_all();
    true
}

pub(super) fn watch(state: Arc<SharedState>) {
    // Only the current isolated synthetic engine is authorized to issue receipts.
    // The native production source remains a separate acceptance gate.
    if std::env::var_os("SHADOWPLAY_NEXT_DATA").is_none()
        || std::env::var("NEXT_CAPTURE_GALLERY_TEST").as_deref() != Ok("1")
    { return; }
    std::thread::spawn(move || {
        let mut processed = HashSet::new();
        let mut retry_after = HashMap::<String,Instant>::new();
        let mut previous_root = String::new();
        loop {
            let root = state.runtime.lock().ok().and_then(|rt| {
                prefs(&rt.store.snapshot())["path"].as_str().map(str::to_owned)
            }).unwrap_or_default();
            if previous_root != root { processed.clear(); retry_after.clear(); previous_root = root.clone(); }
            if super::approved_test_root(&root).is_some() {
                if let Ok(keys) = super::super::capture_ui::gallery_keys() {
                    let current=keys.iter().filter_map(key).collect::<HashSet<_>>();
                    processed.retain(|id|current.contains(id));
                    retry_after.retain(|id,_|current.contains(id));
                    let now=Instant::now();
                    for (id,k) in keys.iter().filter_map(|v| key(v).map(|id| (id,v)))
                        .filter(|(id,_)| !processed.contains(id) && retry_after.get(id).is_none_or(|at| *at<=now))
                        .take(4).collect::<Vec<_>>() {
                        let admitted=super::super::capture_ui::gallery_receipt(k).ok()
                            .is_some_and(|receipt| key(&receipt).as_deref()==Some(&id) && apply(&state,&root,&receipt));
                        if admitted { retry_after.remove(&id); processed.insert(id); }
                        else { retry_after.insert(id,Instant::now()+Duration::from_secs(15)); }
                    }
                }
            }
            std::thread::sleep(Duration::from_secs(1));
        }
    });
}

