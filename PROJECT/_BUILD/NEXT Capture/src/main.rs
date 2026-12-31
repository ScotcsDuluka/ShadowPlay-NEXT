use next_capture::{Runtime, State};
use std::{
    env,
    io::{self, Write},
    process::ExitCode,
    sync::{
        atomic::{AtomicBool, Ordering},
        OnceLock,
    },
    thread,
};
use windows_sys::Win32::System::Console::{SetConsoleCtrlHandler, CTRL_BREAK_EVENT, CTRL_C_EVENT};

static MAIN: OnceLock<thread::Thread> = OnceLock::new();
static STOP: AtomicBool = AtomicBool::new(false);

unsafe extern "system" fn handle_control(signal: u32) -> i32 {
    if matches!(signal, CTRL_C_EVENT | CTRL_BREAK_EVENT) {
        STOP.store(true, Ordering::Release);
        if let Some(main) = MAIN.get() {
            main.unpark();
        }
        return 1;
    }
    0
}

fn run() -> next_capture::Result<ExitCode> {
    let mut args = env::args_os().skip(1);
    let mode = args.next();
    #[cfg(feature = "dev-synthetic-smoke")]
    let dev_smoke = mode.as_deref() == Some(std::ffi::OsStr::new("--dev-synthetic-once"));
    let (check, synthetic, desktop) = match mode {
        None => (false, false, None),
        #[cfg(feature = "dev-synthetic-smoke")]
        Some(_) if dev_smoke && args.next().is_none() => (false, false, None),
        Some(arg) if arg == "--check" && args.next().is_none() => (true, false, None),
        Some(arg) if !cfg!(feature="product-manual") && arg == "--synthetic-engine" && args.next().is_none() => (false, true, None),
        Some(arg) if !cfg!(feature="product-manual") && arg == "--desktop-test-engine" => {
            let plan=std::path::PathBuf::from(args.next().ok_or("desktop_plan_required")?);
            if args.next().as_deref()!=Some(std::ffi::OsStr::new("--cleared-video-only"))||args.next().is_some()||!plan.is_absolute(){
                return Err("desktop_scope_required");
            }
            use std::io::Read;
            let f=std::fs::File::open(plan).map_err(|_|"desktop_plan_unreadable")?;
            let mut bytes=Vec::new();f.take(8193).read_to_end(&mut bytes).map_err(|_|"desktop_plan_unreadable")?;
            if bytes.len()>8192{return Err("desktop_plan_invalid")}
            let selection: duluka_control::DesktopTestPlan=serde_json::from_slice(&bytes).map_err(|_|"desktop_plan_invalid")?;
            if !selection.valid(){return Err("desktop_plan_invalid")}
            (false,false,Some(selection))
        },
        _ => return Err("invalid_arguments"),
    };
    if desktop.is_some() && !Runtime::isolated_test_layout() {
        return Err("desktop_test_only");
    }
    if !check {
        MAIN.get_or_init(thread::current);
        // SAFETY: the callback and its state remain live until process exit.
        if unsafe { SetConsoleCtrlHandler(Some(handle_control), 1) } == 0 {
            return Err("console_control_unavailable");
        }
    }
    #[cfg(feature = "dev-synthetic-smoke")]
    let (mut runtime, initial) = if dev_smoke {
        let (runtime, adapter) = next_capture::adapter::Adapter::dev_smoke()?;
        (runtime, Some(adapter))
    } else {
        (Runtime::start()?, None)
    };
    #[cfg(not(feature = "dev-synthetic-smoke"))]
    let (mut runtime, initial) = (Runtime::start()?, None);
    let server = if check {
        None
    } else {
        Some(next_capture::ipc::Server::open()?)
    };
    let mut adapter = if synthetic {
        Some(next_capture::adapter::Adapter::enable(&mut runtime)?)
    } else if let Some(plan)=desktop {
        Some(next_capture::adapter::Adapter::enable_desktop(&mut runtime,plan)?)
    } else {
        #[cfg(feature="dev-manual")]
        if !check && initial.is_none() {
            next_capture::adapter::Adapter::installed_manual(&mut runtime)
                .unwrap_or_else(|err| {eprintln!("dev manual: {err}"); None})
        } else {initial}
        #[cfg(not(feature="dev-manual"))]
        {initial}
    };
    let status = runtime.status();
    let ready = status.runtime_state == State::Ready;
    let message = serde_json::to_string(&status).map_err(|_| "status_unavailable")?;
    if writeln!(io::stdout().lock(), "{message}").is_err() {
        eprintln!("next_capture: status_unavailable");
    }
    if let Some(mut server) = server {
        #[cfg(feature="product-manual")]
        let mut attempted_product_revision=None;
        while !STOP.load(Ordering::Acquire) {
            #[cfg(feature="product-manual")]
            if runtime.status().channel=="Product" && runtime.status().recording_state==next_capture::session::RecordingState::Idle {
                let revision=runtime.status().config_revision;
                if attempted_product_revision!=Some(revision) {
                    attempted_product_revision=Some(revision);
                    if let Some(old)=adapter.as_mut(){if !old.retire_idle(){return Err("product_adapter_busy")}}
                    adapter=next_capture::adapter::Adapter::installed_product(&mut runtime).unwrap_or_else(|err|{eprintln!("product adapter: {err}");None});
                }
            }
            if let Some(adapter) = adapter.as_mut() {
                adapter.tick(&mut runtime)?;
            }
            server.tick(&mut runtime);
            if runtime.status().runtime_state==State::ShuttingDown{
                if adapter.as_mut().is_none_or(|a|a.retire_idle()){
                    let finish=std::time::Instant::now()+std::time::Duration::from_millis(100);
                    while std::time::Instant::now()<finish{server.tick(&mut runtime);thread::park_timeout(std::time::Duration::from_millis(5));}
                    break
                }
            }
            thread::park_timeout(std::time::Duration::from_millis(5));
        }
    }
    runtime.shutdown()?;
    Ok(if ready {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(2)
    })
}

fn main() -> ExitCode {
    match run() {
        Ok(code) => code,
        Err(code) => {
            eprintln!("next_capture: {code}");
            ExitCode::from(if code == "already_running" { 3 } else { 1 })
        }
    }
}
