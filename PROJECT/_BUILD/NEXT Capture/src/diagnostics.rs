use crate::paths::{check_file, check_handle, LOG_NAMES};
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Write},
    os::windows::fs::OpenOptionsExt,
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
};
use tracing::Dispatch;
use windows_sys::Win32::Storage::FileSystem::{FILE_FLAG_OPEN_REPARSE_POINT, FILE_SHARE_READ};

const MAX_BYTES: u64 = 4 * 1024 * 1024;

struct RollingLog {
    dir: PathBuf,
    limit: u64,
}

impl RollingLog {
    fn current(&self) -> io::Result<File> {
        let path = self.dir.join(LOG_NAMES[0]);
        check_file(&path).map_err(io::Error::other)?;
        let file = OpenOptions::new()
            .create(true)
            .append(true)
            .share_mode(FILE_SHARE_READ)
            .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
            .open(path)?;
        check_handle(&file).map_err(io::Error::other)?;
        Ok(file)
    }

    fn append(&self, bytes: &[u8]) -> io::Result<()> {
        if bytes.len() as u64 > self.limit {
            return Err(io::Error::other("log_record_too_large"));
        }
        let mut file = self.current()?;
        if file.metadata()?.len() > self.limit - bytes.len() as u64 {
            drop(file);
            for names in LOG_NAMES.windows(2).rev() {
                let from = self.dir.join(names[0]);
                let to = self.dir.join(names[1]);
                if check_file(&from).map_err(io::Error::other)? {
                    check_file(&to).map_err(io::Error::other)?;
                    fs::rename(from, to)?;
                }
            }
            file = self.current()?;
        }
        file.write_all(bytes)?;
        file.flush()
    }
}

// tracing formats one complete event per write but does not propagate sink
// errors back to the caller. Preserve the failure for the lifecycle owner.
struct LogSink<F> {
    append: F,
    failed: Arc<AtomicBool>,
}

impl<F: Fn(&[u8]) -> io::Result<()>> Write for LogSink<F> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if let Err(e) = (self.append)(bytes) {
            self.failed.store(true, Ordering::Relaxed);
            return Err(e);
        }
        Ok(bytes.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// Scope tracing to the fixed lifecycle records below. No command lines,
/// untrusted config strings, raw I/O errors or third-party events enter this log.
pub struct Diagnostics {
    dispatch: Dispatch,
    failed: Arc<AtomicBool>,
}

impl Diagnostics {
    pub fn new(dir: PathBuf) -> Self {
        let log = RollingLog {
            dir,
            limit: MAX_BYTES,
        };
        Self::with_sink(move |bytes| log.append(bytes))
    }

    fn with_sink(append: impl Fn(&[u8]) -> io::Result<()> + Send + 'static) -> Self {
        let failed = Arc::new(AtomicBool::new(false));
        let sink = LogSink {
            append,
            failed: failed.clone(),
        };
        let subscriber = tracing_subscriber::fmt()
            .with_target(false)
            .log_internal_errors(false)
            .with_writer(Mutex::new(sink))
            .finish();
        Self {
            dispatch: Dispatch::new(subscriber),
            failed,
        }
    }

    pub fn record(&self, runtime_id: &str, event: &'static str, reason: &'static str) -> bool {
        tracing::dispatcher::with_default(&self.dispatch, || {
            tracing::info!(runtime_id, event, reason);
        });
        if self.failed.swap(false, Ordering::Relaxed) {
            eprintln!("next_capture: log_unavailable");
            return false;
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn r06_rotate_only_our_five_files() {
        let dir = tempfile::tempdir().unwrap();
        let log = RollingLog {
            dir: dir.path().into(),
            limit: 4,
        };
        let other = dir.path().join("untouched.log");
        fs::write(&other, "existing").unwrap();
        for i in 0..12 {
            log.append(format!("{i:03}\n").as_bytes()).unwrap();
        }
        for (i, name) in LOG_NAMES.iter().enumerate() {
            assert_eq!(
                fs::read_to_string(dir.path().join(name)).unwrap(),
                format!("{:03}\n", 11 - i)
            );
        }
        assert_eq!(fs::read_to_string(other).unwrap(), "existing");
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 6);
    }

    #[test]
    fn r06_disk_full_reaches_runtime() {
        use windows_sys::Win32::Foundation::ERROR_DISK_FULL;
        let log =
            Diagnostics::with_sink(|_| Err(io::Error::from_raw_os_error(ERROR_DISK_FULL as i32)));
        assert!(!log.record("test", "initialized", "ok"));
    }
}
