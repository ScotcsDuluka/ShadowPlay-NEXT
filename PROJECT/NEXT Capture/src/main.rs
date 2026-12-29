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
    let (check, synthetic, desktop) = match args.next() {
        None => (false, false, None),
        Some(arg) if arg == "--check" && args.next().is_none() => (true, false, None),
        Some(arg) if arg == "--synthetic-engine" && args.next().is_none() => (false, true, None),
        Some(arg) if arg == "--desktop-test-engine" => {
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
    let mut runtime = Runtime::start()?;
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
        None
    };
    let status = runtime.status();
    let ready = status.runtime_state == State::Ready;
    let message = serde_json::to_string(&status).map_err(|_| "status_unavailable")?;
    if writeln!(io::stdout().lock(), "{message}").is_err() {
        eprintln!("next_capture: status_unavailable");
    }
    if let Some(mut server) = server {
        while !STOP.load(Ordering::Acquire) {
            if let Some(adapter) = adapter.as_mut() {
                adapter.tick(&mut runtime)?;
            }
            server.tick(&mut runtime);
            thread::park_timeout(std::time::Duration::from_millis(20));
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
