use super::paths::{reject_link, Paths};
use std::{
    fs::OpenOptions,
    io::{self, Write},
    time::{SystemTime, UNIX_EPOCH},
};
pub fn write(paths: &Paths, enabled: bool, message: &str) -> io::Result<()> {
    if !enabled {
        return Ok(());
    }
    let p = paths.log();
    reject_link(&p)?;
    let mut file = OpenOptions::new().create(true).append(true).open(p)?;
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    writeln!(file, "{now} {message}")
}
