//! Product capture is its own lane; only exact managed installed executable paths.
use std::path::{Path,PathBuf};
use crate::{Config,Result};
fn root_match(exe:&Path,root:&Path)->bool {
    exe.as_os_str().eq_ignore_ascii_case(root.join("NEXT Capture").join("NEXT Capture.exe").as_os_str())
}
pub fn installed_product(exe:&Path)->bool {
    cfg!(feature="product-manual") && crate::platform::product_root().is_ok_and(|root|root_match(exe,&root))
        && exe.ancestors().skip(1).all(|d|crate::paths::pin_dir(d).is_ok())
        && crate::paths::check_file(exe)==Ok(true)
        && std::env::var_os("SHADOWPLAY_NEXT_DATA").is_none()
        && std::env::var_os("NEXT_OVERLAY_DATA_FILE").is_none()
}
pub(crate) fn configured(c:&Config)->bool{
    cfg!(feature="product-manual") && c.source=="Desktop" && c.engine_id=="duluka"
        && c.profile=="h264" && c.encoder.as_deref()==Some("nvenc")
        && c.production_output.as_ref().is_some_and(|b|b.validate())
        && c.output_folder=="Desktop" && !c.system_audio && !c.microphone
        && c.desktop_test.as_ref().is_some_and(|p|p.valid()&&p.recreate_after_frames.is_none()
            &&p.video.as_ref().is_some_and(|v|!v.audio.mic_enabled))
}
pub(crate) fn validate_display(c:&Config)->Result<()>{
    let plan=c.desktop_test.as_ref().ok_or("product_display_required")?;
    if !configured(c){return Err("product_configuration_unverified")}
    if crate::hardware::desktop_encoder(&plan.luid).ok()!=c.encoder.as_deref(){return Err("adapter_changed")}
    crate::hardware::revalidate(&crate::hardware::Display{monitor_id:plan.monitor_id.clone(),luid:plan.luid.clone(),output:plan.output,
         width:plan.width as i32,height:plan.height as i32,rotation:plan.rotation})
}
pub(crate) fn worker_path(exe:&Path)->Result<PathBuf>{
    if !installed_product(exe){return Err("product_layout_required")}
    Ok(exe.parent().and_then(Path::parent).ok_or("identity_mismatch")?.join("NEXT Container").join("NEXT Container User.exe"))
}
#[test] fn product_layout_exact(){
    let root=Path::new("C:\\Program Files\\Duluka Studios\u{2122}\\ShadowPlay NEXT");
    assert!(root_match(&root.join("NEXT Capture").join("NEXT Capture.exe"),root));
    assert!(!root_match(Path::new(r"C:\Build-DEV\NEXT Capture\NEXT Capture.exe"),root));
    assert!(!root_match(Path::new(r"V:\ShadowPlay NEXT\NEXT Capture\NEXT Capture.exe"),root));
}
#[test] fn product_missing_configuration_denied(){
    assert!(!configured(&Config::default()));
}
