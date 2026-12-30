//! Metadata only: never activates, initializes or opens audio endpoints.
use duluka_audio::{Wasapi,Track};
#[test]
#[ignore="Read active Windows endpoint metadata only; no audio device activation"]
fn actual_capture_endpoint_metadata(){
    let rows=Wasapi::capture_endpoints().unwrap();
    assert!(rows.len()<=256);
    let mut ids=std::collections::BTreeSet::new();
    for row in &rows{
        assert!(!row.id.is_empty()&&!row.name.is_empty());
        assert!(ids.insert(row.id.as_str()),"duplicate endpoint ID");
        Wasapi::validate_endpoint(Track::Mic,&row.id).unwrap();
    }
    assert!(rows.iter().filter(|x|x.is_default).count()<=1);
    println!("metadata-only capture endpoints={}, default={}",rows.len(),rows.iter().filter(|x|x.is_default).count());
}
