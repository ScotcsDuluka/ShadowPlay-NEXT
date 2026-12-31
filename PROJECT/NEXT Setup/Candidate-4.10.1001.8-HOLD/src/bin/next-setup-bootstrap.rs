#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
use sevenz_rust2::{ArchiveReader, Error, Password};
use sha2::{Digest, Sha256};
use std::{
    env, fs,
    io::{Cursor, Write},
    path::Path,
    process::{Command, Stdio},
    time::{SystemTime, UNIX_EPOCH},
};
#[path = "../dynamic_handoff.rs"]
mod dynamic_handoff;
#[path = "../protected_stage.rs"]
mod protected_stage;
#[path = "../setup_instance.rs"]
mod setup_instance;
#[path = "../startup_elevation.rs"]
mod startup_elevation;
const PAYLOAD: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/setup-sfx.7z"));
const EXPECTED: &str = env!("NEXT_SETUP_INNER_SHA256");
const INNER: &str = "NEXT Setup Web.exe";
type R<T> = Result<T, Box<dyn std::error::Error>>;
fn fail(s: &str) -> Box<dyn std::error::Error> {
    std::io::Error::other(s).into()
}
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

#[derive(Debug, PartialEq, Eq)]
enum Route {
    DirectExisting,
    Fresh,
    Ticket,
}
fn route(ticket: Option<&str>, installed: bool) -> R<Route> {
    match (ticket, installed) {
        (None, true) => Ok(Route::DirectExisting),
        (None, false) => Ok(Route::Fresh),
        (Some(t), true) if startup_elevation::valid_nonce(t) => Ok(Route::Ticket),
        _ => Err(fail("A valid ticket and installed Launcher are required")),
    }
}
fn extract(exe: &Path) -> R<fs::File> {
    if PAYLOAD.is_empty() || EXPECTED.len() != 64 {
        return Err(fail("Setup package not embedded"));
    }
    let mut reader =
        ArchiveReader::new_with_memory_limit(Cursor::new(PAYLOAD), Password::empty(), 64 * 1024)?;
    reader.set_thread_count(1);
    let entries = &reader.archive().files;
    if entries.len() != 1 {
        return Err(fail("Unexpected embedded Setup entries"));
    }
    let e = &entries[0];
    if e.name() != INNER
        || e.is_directory
        || e.is_anti_item
        || e.windows_attributes & 0x400 != 0
        || e.size > 64 * 1024 * 1024
        || e.size == 0
    {
        return Err(fail("Invalid embedded Setup entry"));
    }
    let size = e.size;
    let mut digest = Sha256::new();
    let mut count = 0u64;
    reader.for_each_entries(|e, r| {
        if e.name() != INNER {
            return Err(Error::Other("Unexpected embedded file".into()));
        }
        let mut f =
            protected_stage::create_file(exe).map_err(|e| Error::Other(e.to_string().into()))?;
        let mut buf = [0u8; 65536];
        loop {
            let n = r.read(&mut buf)?;
            if n == 0 {
                break;
            }
            count += n as u64;
            if count > size {
                return Err(Error::Other("Embedded size mismatch".into()));
            }
            digest.update(&buf[..n]);
            f.write_all(&buf[..n])?
        }
        f.sync_all()?;
        Ok(true)
    })?;
    if count != size || !format!("{:x}", digest.finalize()).eq_ignore_ascii_case(EXPECTED) {
        return Err(fail("Embedded Setup SHA-256 mismatch"));
    }
    let file = protected_stage::lock_file(exe)?;
    let (hash, n) = dynamic_handoff::image_identity(&file)?;
    if n != size || !hash.eq_ignore_ascii_case(EXPECTED) {
        return Err(fail("Protected inner image readback mismatch"));
    }
    Ok(file)
}
fn run() -> R<()> {
    let args = env::args_os().skip(1).collect::<Vec<_>>();
    let startup_child = args.first().is_some_and(|a| a == "--startup-elevated");
    let rest = if startup_child {
        startup_elevation::validate_marker(&args, "--startup-elevated")?
    } else {
        if !startup_elevation::interactive_args(&args) {
            return Err(fail("Unexpected NEXT Setup arguments"));
        }
        args
    };
    let ticket = rest.get(1).and_then(|s| s.to_str());
    let id = startup_elevation::desktop_identity()?;
    let root = dynamic_handoff::product()?;
    let launcher = root.join("Launcher.exe");
    // Direct launch enters protected Setup; the inner verifies the installed identity and selects mode.
    let _route=route(ticket, launcher.try_exists()?)?;
    let _bootstrap_guard = if startup_child {
        None
    } else {
        let Some(guard) = setup_instance::Guard::acquire(setup_instance::Role::Bootstrap)? else {
            setup_instance::duplicate_notice();
            return Ok(());
        };
        Some(guard)
    };
    let exe = env::current_exe()?;
    let _launch_parents = protected_stage::lock_parent_chain(
        exe.parent()
            .ok_or_else(|| fail("Missing Setup executable directory"))?,
    )?;
    if !startup_elevation::elevated()? {
        // Cancel or failure leaves Launcher open. Only the elevated process
        // may read the embedded archive or submit a ticket.
        return startup_elevation::relaunch_elevated(&id, &rest);
    }
    let Some(_elevated) = setup_instance::Guard::acquire(setup_instance::Role::ElevatedBootstrap)?
    else {
        setup_instance::duplicate_notice();
        return Ok(());
    };
    let image = dynamic_handoff::lock_image(&exe)?;
    let (setup_sha256, setup_size) = dynamic_handoff::image_identity(&image)?;
    let grant = ticket
        .map(|t| dynamic_handoff::redeem(&id, t, &exe, &setup_sha256))
        .transpose()?;
    let ctx = dynamic_handoff::Context {
        setup_sha256,
        setup_size,
        grant,
    };

    let parent = dynamic_handoff::local_appdata()?.join("Temp");
    let _parents = protected_stage::lock_parent_chain(&parent)?;
    let stage = parent.join(format!(
        "NEXT-Setup-Elevated-{}-{}",
        std::process::id(),
        SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos()
    ));
    let _stage = protected_stage::create_directory(&stage)?;
    let inner = stage.join(INNER);
    let image_guard = extract(&inner)?;
    // Only the verified desktop marker goes on the command line. No ticket,
    // channel, version, account or mutable grant file enters the inner UI.
    let mut child = Command::new(&inner)
        .current_dir(&stage)
        .args(startup_elevation::forwarded(&id, "--startup-ui", &[]))
        .stdin(Stdio::piped())
        .stderr(Stdio::piped())
        .stdout(Stdio::null())
        .spawn()?;
    let ack = dynamic_handoff::start_inner(&mut child, &ctx, &id, ticket);
    // If validation or servicing the event failed, the pipes are closed.
    // The child must exit before its locked image can be removed.
    let result = child.wait()?;
    drop(image_guard);
    let _ = fs::remove_file(&inner);
    if result.success() {
        let _ = fs::remove_file(stage.join("setup-runtime.log"));
    }
    ack?;
    if !result.success() {
        return Err(fail("Setup did not complete successfully"));
    }
    Ok(())
}
fn main() {
    if let Err(e) = run() {
        let text = wide(&format!("ShadowPlay NEXT Setup could not launch: {e}"));
        let caption = wide("NEXT Setup");
        unsafe {
            windows_sys::Win32::UI::WindowsAndMessaging::MessageBoxW(
                std::ptr::null_mut(),
                text.as_ptr(),
                caption.as_ptr(),
                0x10,
            );
        }
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fresh_and_existing_standalone_do_not_redeem() {
        assert_eq!(route(None, false).unwrap(), Route::Fresh);
        assert_eq!(route(None, true).unwrap(), Route::DirectExisting);
    }
    #[test]
    fn launcher_handoff_never_falls_back_to_fresh() {
        let nonce = "b".repeat(43);
        assert_eq!(route(Some(&nonce), true).unwrap(), Route::Ticket);
        assert!(route(Some(&nonce), false).is_err());
        assert!(route(Some("CBTTEST"), true).is_err());
    }
}
