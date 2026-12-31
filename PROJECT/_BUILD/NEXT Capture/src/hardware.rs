use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use windows::{
    core::{Result, PCWSTR},
    Win32::{
        Graphics::{Dxgi::*, Gdi::*},
        Media::{Audio::*, MediaFoundation::*},
        System::Com::*,
    },
};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Display {
    pub monitor_id: String,
    pub luid: String,
    pub output: u32,
    pub width: i32,
    pub height: i32,
    pub rotation: i32,
}
fn wide(v: &[u16]) -> String {
    String::from_utf16_lossy(v.split(|c| *c == 0).next().unwrap_or_default())
}

// Only inspect descriptors. No device, duplication session or capture stream.
unsafe fn graphics() -> Result<(Vec<Value>, Vec<Display>)> {
    let f: IDXGIFactory1 = CreateDXGIFactory1()?;
    let (mut adapters, mut screens) = (vec![], vec![]);
    for i in 0.. {
        let a = match f.EnumAdapters1(i) {
            Ok(a) => a,
            Err(e) if e.code() == DXGI_ERROR_NOT_FOUND => break,
            Err(e) => return Err(e),
        };
        let d = a.GetDesc1()?;
        let luid = format!(
            "{:08X}{:08X}",
            d.AdapterLuid.HighPart, d.AdapterLuid.LowPart
        );
        adapters.push(json!({"name":wide(&d.Description),"luid":luid,"vendorId":d.VendorId,"dedicatedBytes":d.DedicatedVideoMemory,"software":d.Flags & 2 !=0}));
        for output in 0.. {
            let o = match a.EnumOutputs(output) {
                Ok(o) => o,
                Err(e) if e.code() == DXGI_ERROR_NOT_FOUND => break,
                Err(e) => return Err(e),
            };
            let desc = o.GetDesc()?;
            if !desc.AttachedToDesktop.as_bool() {
                continue;
            }
            let r = desc.DesktopCoordinates;
            for j in 0.. {
                let mut m = DISPLAY_DEVICEW {
                    cb: std::mem::size_of::<DISPLAY_DEVICEW>() as u32,
                    ..Default::default()
                };
                if !EnumDisplayDevicesW(PCWSTR(desc.DeviceName.as_ptr()), j, &mut m, 1).as_bool() {
                    break;
                }
                if m.StateFlags.0 & 1 == 0 || m.DeviceID[0] == 0 {
                    continue;
                }
                screens.push(Display {
                    monitor_id: wide(&m.DeviceID),
                    luid: luid.clone(),
                    output,
                    width: r.right - r.left,
                    height: r.bottom - r.top,
                    rotation: desc.Rotation.0,
                });
            }
        }
    }
    Ok((adapters, screens))
}
/// Bind the runtime label to the same DXGI LUID checked by the worker.
/// A descriptor identifies the vendor only. Readiness still requires preflight.
pub(crate) fn desktop_encoder(luid: &str) -> crate::Result<&'static str> {
    let (adapters, _) = unsafe { graphics() }.map_err(|_| "graphics_unavailable")?;
    let d = adapters.iter().find(|a| a["luid"].as_str().is_some_and(|id|id.eq_ignore_ascii_case(luid))
        && a["software"]==false).ok_or("adapter_changed")?;
    match d["vendorId"].as_u64() {
        Some(0x10de) => Ok("nvenc"),
        Some(0x8086) => Ok("qsv"),
        _ => Err("unsupported_adapter"),
    }
}
unsafe fn endpoints(flow: EDataFlow) -> Result<Vec<String>> {
    let e: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_INPROC_SERVER)?;
    let devices = e.EnumAudioEndpoints(flow, DEVICE_STATE_ACTIVE)?;
    let mut ids = vec![];
    for i in 0..devices.GetCount()? {
        let id = devices.Item(i)?.GetId()?;
        let name = id.to_string();
        CoTaskMemFree(Some(id.0.cast()));
        ids.push(name?);
    }
    Ok(ids)
}
unsafe fn encoders(flags: MFT_ENUM_FLAG) -> Result<Vec<String>> {
    let mut ptr = std::ptr::null_mut();
    let mut count = 0;
    let format = MFT_REGISTER_TYPE_INFO {
        guidMajorType: MFMediaType_Video,
        guidSubtype: MFVideoFormat_H264,
    };
    MFTEnumEx(
        MFT_CATEGORY_VIDEO_ENCODER,
        flags,
        None,
        Some(&format),
        &mut ptr,
        &mut count,
    )?;
    let mut names = vec![];
    // Release each activation reference before freeing the COM array.
    for i in 0..count {
        if let Some(item) = (*ptr.add(i as usize)).take() {
            let mut buf = [0u16; 512];
            names.push(
                if item
                    .GetString(&MFT_FRIENDLY_NAME_Attribute, &mut buf, None)
                    .is_ok()
                {
                    wide(&buf)
                } else {
                    "unnamed".into()
                },
            );
        }
    }
    CoTaskMemFree(Some(ptr.cast()));
    Ok(names)
}
pub(crate) fn product_display_catalog() -> Value {
    // Metadata-only. A user must select and confirm one identity; no monitor default.
    let Ok((adapters,displays))=(unsafe { graphics() }) else {return Value::Null};
    Value::Array(displays.into_iter().filter_map(|display|{
        if display.rotation!=1 || !(128..=4096).contains(&display.width) ||
            !(128..=4096).contains(&display.height) || (display.width|display.height)&1!=0 {return None}
        let adapter=adapters.iter().find(|a|a["luid"]==display.luid&&a["software"]==false)?;
        let encoder=match adapter["vendorId"].as_u64(){Some(0x10de)=>"nvenc",_=>return None};
        Some(json!({"display":display,"candidateEncoder":encoder,"verified":false}))
    }).collect())
}

pub fn discover() -> Value {
    unsafe {
        let g = graphics().ok();
        let mut report = json!({"adapters":g.as_ref().map(|v|&v.0),"displays":g.map(|v|v.1),"audio":null,"h264Mft":null});
        if CoInitializeEx(None, COINIT_MULTITHREADED).is_ok() {
            report["audio"] =
                json!({"render":endpoints(eRender).ok(),"capture":endpoints(eCapture).ok()});
            if MFStartup(MF_VERSION, MFSTARTUP_LITE).is_ok() {
                report["h264Mft"] = json!({"hardware":encoders(MFT_ENUM_FLAG_HARDWARE).ok(),"software":encoders(MFT_ENUM_FLAG_SYNCMFT|MFT_ENUM_FLAG_ASYNCMFT).ok()});
                let _ = MFShutdown();
            }
            CoUninitialize();
        }
        report
    }
}

fn validate(target: &Display, current: &[Display]) -> crate::Result<()> {
    let mut found = current.iter().filter(|d| d.monitor_id == target.monitor_id);
    let d = found.next().ok_or("monitor_missing")?;
    if found.next().is_some() {
        return Err("monitor_ambiguous");
    }
    if d.luid != target.luid {
        return Err("adapter_changed");
    }
    if d.output != target.output {
        return Err("output_changed");
    }
    if d != target {
        return Err("display_mode_changed");
    }
    Ok(())
}
pub fn revalidate(target: &Display) -> crate::Result<()> {
    let (_, current) = unsafe { graphics() }.map_err(|_| "graphics_unavailable")?;
    validate(target, &current)
}
#[test]
fn s05_display_binding() {
    let a = Display {
        monitor_id: "a".into(),
        luid: "gpu1".into(),
        output: 0,
        width: 640,
        height: 360,
        rotation: 1,
    };
    let b = Display {
        monitor_id: "b".into(),
        luid: "gpu2".into(),
        ..a.clone()
    };
    assert_eq!(validate(&a, &[b.clone(), a.clone()]), Ok(()));
    assert_eq!(validate(&a, &[b]), Err("monitor_missing"));
    assert_eq!(
        validate(&a, &[a.clone(), a.clone()]),
        Err("monitor_ambiguous")
    );
    for (changed, reason) in [
        (
            Display {
                luid: "gpu2".into(),
                ..a.clone()
            },
            "adapter_changed",
        ),
        (
            Display {
                output: 2,
                ..a.clone()
            },
            "output_changed",
        ),
        (
            Display {
                rotation: 2,
                ..a.clone()
            },
            "display_mode_changed",
        ),
    ] {
        assert_eq!(validate(&a, &[changed]), Err(reason));
    }
}
