use super::*;
use windows::{
    Win32::Devices::Display::*,
    Win32::Graphics::Gdi::{DISPLAY_DEVICEW, EnumDisplayDevicesW},
    core::PCWSTR,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    pub monitor_id: String,
    pub luid: u64,
    pub output: u32,
    pub width: u32,
    pub height: u32,
    pub rotation: i32,
}
fn inventory() -> Result<Vec<(Target, IDXGIOutput)>> {
    let mut targets = vec![];
    for (luid, adapter) in adapters()? {
        for output in 0.. {
            // SAFETY: DXGI owns the descriptor, GDI writes only the provided struct.
            unsafe {
                let o = match adapter.EnumOutputs(output) {
                    Ok(o) => o,
                    Err(e) if e.code() == DXGI_ERROR_NOT_FOUND => break,
                    Err(e) => return Err(e.into()),
                };
                let d = o.GetDesc()?;
                if !d.AttachedToDesktop.as_bool() {
                    continue;
                }
                let r = d.DesktopCoordinates;
                for i in 0.. {
                    let mut m = DISPLAY_DEVICEW {
                        cb: std::mem::size_of::<DISPLAY_DEVICEW>() as u32,
                        ..Default::default()
                    };
                    if !EnumDisplayDevicesW(PCWSTR(d.DeviceName.as_ptr()), i, &mut m, 1).as_bool() {
                        break;
                    }
                    if m.StateFlags.0 & 1 == 0 || m.DeviceID[0] == 0 {
                        continue;
                    }
                    let monitor_id = String::from_utf16_lossy(
                        m.DeviceID.split(|c| *c == 0).next().unwrap_or_default(),
                    );
                    targets.push((
                        Target {
                            monitor_id,
                            luid,
                            output,
                            width: (r.right - r.left) as u32,
                            height: (r.bottom - r.top) as u32,
                            rotation: d.Rotation.0,
                        },
                        o.clone(),
                    ));
                }
            }
        }
    }
    Ok(targets)
}
pub fn displays() -> Result<Vec<Target>> {
    Ok(inventory()?.into_iter().map(|v| v.0).collect())
}
fn exact<T>(wanted: &Target, items: Vec<(Target, T)>) -> Result<T> {
    let mut found = items
        .into_iter()
        .filter(|(d, _)| d.monitor_id == wanted.monitor_id);
    let (current, o) = found.next().ok_or(Error::Target)?;
    if current != *wanted || found.next().is_some() {
        return Err(Error::Target);
    }
    if current.rotation != DXGI_MODE_ROTATION_IDENTITY.0 {
        return Err(Error::Format);
    }
    Ok(o)
}
/// Fail closed on virtual/indirect/ambiguous CCD paths. Metadata only.
fn physical_technology(tech: i32) -> bool {
    matches!(tech, 0 | 4 | 5 | 6 | 9 | 10 | 11 | 12 | 13 | i32::MIN)
}
fn wide(v: &[u16]) -> String {
    String::from_utf16_lossy(v.split(|c| *c == 0).next().unwrap_or_default())
}
fn physical_path(target: &Target, o: &IDXGIOutput) -> Result<()> {
    let gdi = wide(&unsafe { o.GetDesc()? }.DeviceName);
    // Query active topology a bounded number of times; no capture or device changes.
    for _ in 0..3 {
        let (mut paths, mut modes) = (0u32, 0u32);
        let result =
            unsafe { GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut paths, &mut modes) };
        if result.0 != 0 || paths == 0 || paths > 256 || modes > 1024 {
            return Err(Error::Target);
        }
        let mut p: Vec<_> = (0..paths)
            .map(|_| DISPLAYCONFIG_PATH_INFO::default())
            .collect();
        let mut m: Vec<_> = (0..modes)
            .map(|_| DISPLAYCONFIG_MODE_INFO::default())
            .collect();
        let result = unsafe {
            QueryDisplayConfig(
                QDC_ONLY_ACTIVE_PATHS,
                &mut paths,
                p.as_mut_ptr(),
                &mut modes,
                m.as_mut_ptr(),
                None,
            )
        };
        if result.0 == 122 {
            continue;
        }
        if result.0 != 0 {
            return Err(Error::Target);
        }
        let mut found = 0;
        for path in p.iter().take(paths as usize) {
            let mut source = DISPLAYCONFIG_SOURCE_DEVICE_NAME::default();
            source.header = DISPLAYCONFIG_DEVICE_INFO_HEADER {
                r#type: DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME,
                size: std::mem::size_of::<DISPLAYCONFIG_SOURCE_DEVICE_NAME>() as u32,
                adapterId: path.sourceInfo.adapterId,
                id: path.sourceInfo.id,
            };
            if unsafe { DisplayConfigGetDeviceInfo(&mut source.header) } != 0 {
                return Err(Error::Target);
            }
            if !wide(&source.viewGdiDeviceName).eq_ignore_ascii_case(&gdi) {
                continue;
            }
            found += 1;
            let luid = |x: windows::Win32::Foundation::LUID| {
                ((x.HighPart as u64) << 32) | u64::from(x.LowPart)
            };
            if luid(path.sourceInfo.adapterId) != target.luid
                || luid(path.targetInfo.adapterId) != target.luid
                || !path.targetInfo.targetAvailable.as_bool()
                || !physical_technology(path.targetInfo.outputTechnology.0)
            {
                return Err(Error::Target);
            }
            let mut dest = DISPLAYCONFIG_TARGET_DEVICE_NAME::default();
            dest.header = DISPLAYCONFIG_DEVICE_INFO_HEADER {
                r#type: DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME,
                size: std::mem::size_of::<DISPLAYCONFIG_TARGET_DEVICE_NAME>() as u32,
                adapterId: path.targetInfo.adapterId,
                id: path.targetInfo.id,
            };
            if unsafe { DisplayConfigGetDeviceInfo(&mut dest.header) } != 0 {
                return Err(Error::Target);
            }
            if !wide(&dest.monitorDevicePath).eq_ignore_ascii_case(&target.monitor_id)
                || !physical_technology(dest.outputTechnology.0)
            {
                return Err(Error::Target);
            }
        }
        return if found == 1 {
            Ok(())
        } else {
            Err(Error::Target)
        };
    }
    Err(Error::Target)
}
impl Target {
    pub fn validate(&self) -> Result<()> {
        let o = exact(self, inventory()?)?;
        physical_path(self, &o)
    }
    fn duplicate(&self, device: &ID3D11Device) -> Result<IDXGIOutputDuplication> {
        let o = exact(self, inventory()?)?;
        physical_path(self, &o)?;
        let o: IDXGIOutput1 = o.cast()?;
        Ok(unsafe { o.DuplicateOutput(device)? })
    }
}
/// A 30fps average cadence gate using raw QPC. No CPU copies or synthetic frames.
struct Cadence {
    hz: u64,
    origin: Option<u64>,
    slot: u64,
    last: Option<u64>,
}
impl Cadence {
    fn new(hz: u64) -> Self {
        Self {
            hz,
            origin: None,
            slot: 0,
            last: None,
        }
    }
    fn accept(&mut self, raw: u64) -> bool {
        if self.last.is_some_and(|l| raw <= l) {
            return false;
        }
        self.last = Some(raw);
        let first = *self.origin.get_or_insert(raw);
        let slot = ((raw - first) as u128 * 30 / u128::from(self.hz)) as u64;
        if raw == first || slot > self.slot {
            self.slot = slot;
            true
        } else {
            false
        }
    }
}
pub enum DesktopStep {
    Waiting,
    SourceLost,
    Recreated { generation: u64 },
    Frame(Packet),
}
/// For an explicitly selected, verified display only. The controller does not
/// expose desktop capture in P9. No other API or monitor is a fallback.
pub struct Desktop {
    target: Target,
    source: Option<IDXGIOutputDuplication>,
    pipe: Pipeline,
    recovery: recovery::RecoveryBudget,
    after: i64,
    cadence: Cadence,
}
impl Desktop {
    pub fn open(target: Target) -> Result<Self> {
        target.validate()?;
        let pipe = Pipeline::new(target.luid, target.width, target.height)?;
        let source = Some(target.duplicate(&pipe.device)?);
        Ok(Self {
            target,
            source,
            pipe,
            recovery: recovery::RecoveryBudget::default(),
            after: duluka_session::qpc()? as i64,
            cadence: Cadence::new(duluka_session::qpc_frequency()?),
        })
    }
    fn mark_source_lost(&mut self)->Result<()> {
        if self.source.take().is_none(){return Err(Error::Closed)}
        self.recovery.lost(std::time::Instant::now()).map_err(Error::Recovery)
    }
    /// TEST-only fault injection: actually release and reacquire the same physical
    /// DXGI source, without changing Windows display settings or touching encoder.
    /// This simulates the ACCESS_LOST event, not an OS-reported error.
    #[cfg(feature="desktop-recovery-test")]
    pub fn exercise_recovery<R,F>(engine:&mut Engine<R>,key:&Binding,access:F)->Result<()>
    where F:for<'a> Fn(&'a mut R)->&'a mut Self {
        let (active,state,_)=engine.status().ok_or(Error::Closed)?;
        if active!=key || state!=duluka_session::State::Recording {return Err(Error::Closed)}
        access(engine.resources(key)?).mark_source_lost()
    }
    fn copy_next(&mut self) -> Result<Option<u64>> {
        let dup = self.source.as_ref().ok_or(Error::Closed)?;
        let mut info = DXGI_OUTDUPL_FRAME_INFO::default();
        let mut res = None;
        // SAFETY: one acquired resource per successful call, released on all return paths.
        unsafe {
            match dup.AcquireNextFrame(16, &mut info, &mut res) {
                Err(e) if e.code() == DXGI_ERROR_WAIT_TIMEOUT => return Ok(None),
                other => other?,
            }
            let result = (|| -> Result<Option<u64>> {
                if info.ProtectedContentMaskedOut.as_bool() {
                    return Err(Error::Format);
                }
                if info.LastPresentTime <= self.after
                    || !self.cadence.accept(info.LastPresentTime as u64)
                {
                    return Ok(None);
                }
                let texture: ID3D11Texture2D = res.take().ok_or(Error::Format)?.cast()?;
                self.pipe.compose(&texture)?;
                Ok(Some(info.LastPresentTime as u64))
            })();
            drop(res);
            let released = dup.ReleaseFrame();
            // A protected or invalid frame remains fatal even if ReleaseFrame also failed.
            let value = result?;
            released?;
            Ok(value)
        }
    }
    pub fn next(engine: &mut Engine<Self>, key: &Binding) -> Result<Option<Packet>> {
        match Self::step(engine, key, |d| d)? {
            DesktopStep::Frame(p) => Ok(Some(p)),
            _ => Ok(None),
        }
    }
    /// Access the desktop source inside the one session-owned resource bundle.
    pub fn step<R, F>(engine: &mut Engine<R>, key: &Binding, access: F) -> Result<DesktopStep>
    where
        F: for<'a> Fn(&'a mut R) -> &'a mut Self + Copy,
    {
        let (active, state, generation) = engine.status().ok_or(Error::Closed)?;
        if active != key {
            return Err(Error::Session(duluka_session::Error::Stale));
        }
        if !matches!(
            state,
            duluka_session::State::Starting | duluka_session::State::Recording
        ) {
            return Err(Error::Closed);
        }
        let desktop = access(engine.resources(key)?);
        if desktop.source.is_none() {
            use recovery::RecoveryAction;
            match desktop
                .recovery
                .poll(std::time::Instant::now())
                .map_err(Error::Recovery)?
            {
                RecoveryAction::Wait => return Ok(DesktopStep::Waiting),
                RecoveryAction::Reopen => {}
            }
            match desktop.target.duplicate(&desktop.pipe.device) {
                Ok(fresh) => {
                    desktop
                        .recovery
                        .reopened(std::time::Instant::now())
                        .map_err(Error::Recovery)?;
                    let now = duluka_session::qpc()?;
                    let next = engine.switch_source(key, generation, now)?;
                    let d = access(engine.resources(key)?);
                    d.after = now as i64;
                    d.source = Some(fresh);
                    return Ok(DesktopStep::Recreated { generation: next });
                }
                Err(Error::Windows(e)) if e.code() == DXGI_ERROR_ACCESS_LOST => {
                    desktop
                        .recovery
                        .retry(std::time::Instant::now())
                        .map_err(Error::Recovery)?;
                    return Ok(DesktopStep::Waiting);
                }
                Err(e) => return Err(e),
            }
        }
        let raw = match desktop.copy_next() {
            Ok(Some(raw)) => raw,
            Ok(None) => return Ok(DesktopStep::Waiting),
            Err(Error::Windows(e)) if e.code() == DXGI_ERROR_ACCESS_LOST => {
                desktop.mark_source_lost()?;
                return Ok(DesktopStep::SourceLost);
            }
            Err(e) => return Err(e),
        };
        let pts = match engine.real_frame(key, generation, raw) {
            Err(duluka_session::Error::Clock) => return Ok(DesktopStep::Waiting),
            v => v?,
        };
        let d = access(engine.resources(key)?);
        d.after = raw as i64;
        d.pipe.encode(pts).map(DesktopStep::Frame)
    }
    pub fn close(&mut self) -> Result<()> {
        self.source.take();
        self.pipe.close()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_display_or_reject() {
        let d = Target {
            monitor_id: "m".into(),
            luid: 1,
            output: 0,
            width: 640,
            height: 360,
            rotation: 1,
        };
        assert_eq!(exact(&d, vec![(d.clone(), 9)]).unwrap(), 9);
        for other in [
            Target {
                luid: 2,
                ..d.clone()
            },
            Target {
                output: 1,
                ..d.clone()
            },
            Target {
                width: 1280,
                ..d.clone()
            },
            Target {
                rotation: 2,
                ..d.clone()
            },
            Target {
                monitor_id: "n".into(),
                ..d.clone()
            },
        ] {
            assert!(exact(&d, vec![(other, ())]).is_err());
        }
        assert!(exact(&d, vec![(d.clone(), ()), (d.clone(), ())]).is_err());
    }
}

#[cfg(test)]
mod cadence_tests {
    use super::*;
    #[test]
    fn cadence_limits_75hz_to_30hz_without_fake_frames() {
        let mut p = Cadence::new(75000);
        let accepted: Vec<_> = (0..75).filter(|n| p.accept(n * 1000 + 1)).collect();
        assert_eq!(accepted.len(), 30);
        assert!(!p.accept(74001));
        assert!(p.accept(75001));
    }
    #[test]
    fn ccd_rejects_indirect_virtual_other() {
        for t in [16, 17, -1, 15] {
            assert!(!physical_technology(t));
        }
        for t in [4, 5, 10] {
            assert!(physical_technology(t));
        }
    }
}
