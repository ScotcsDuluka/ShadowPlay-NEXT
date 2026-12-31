use serde_json::Value;
use std::{
    io::{Read, Write},
    net::{SocketAddr, TcpStream},
    time::{Duration, Instant},
};

pub(super) fn snapshot(after: Option<&str>, port: u16) -> Option<Value> {
    if !matches!(port,59011|59015) { return None; }
    let budget = Duration::from_millis(120);
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let mut socket = TcpStream::connect_timeout(&addr, budget).ok()?;
    socket.set_write_timeout(Some(budget)).ok()?;
    let path = match after {
        None => "/Backend/v.1.0/HotkeyConfig".to_owned(),
        Some(s) if valid_cursor(s) => format!("/Backend/v.1.0/HotkeyConfig?after={s}"),
        _ => return None,
    };
    write!(
        socket,
        "GET {path} HTTP/1.0\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n"
    )
    .ok()?;
    let deadline = Instant::now()
        + if after.is_some() {
            Duration::from_millis(3300)
        } else {
            budget
        };
    let mut bytes = Vec::new();
    let mut block = [0; 512];
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return None;
        }
        socket.set_read_timeout(Some(left)).ok()?;
        let n = socket.read(&mut block).ok()?;
        if n == 0 {
            break;
        }
        bytes.extend_from_slice(&block[..n]);
        if bytes.len() > 4096 {
            return None;
        }
    }
    let text = std::str::from_utf8(&bytes).ok()?;
    let (head, body) = text.split_once("\r\n\r\n")?;
    match head.lines().next()?.split_whitespace().nth(1)? {
        "204" if after.is_some() => {
            return Some(serde_json::json!({"v":1,"ok":true,"unchanged":true}))
        }
        "200" => {}
        _ => return None,
    }
    let raw: Value = serde_json::from_str(body).ok()?;
    let cursor = raw.get("cursor")?.as_str().filter(|s| valid_cursor(s))?;
    let enabled = raw.get("enabled")?.as_bool()?;
    let generation = raw.get("generation")?.as_u64()?;
    let hotkeys = raw.get("hotkeys")?.as_object()?;
    let mut sanitized = serde_json::Map::new();
    for (key, value) in hotkeys {
        let known = super::overlay_control::APPLICATIONS
            .iter()
            .any(|name| name.eq_ignore_ascii_case(key));
        let keys = value.as_array()?;
        if !known || keys.len() > 6 || keys.iter().any(|v| !v.as_u64().is_some_and(|n| n <= 255)) {
            return None;
        }
        sanitized.insert(key.to_ascii_lowercase(), value.clone());
    }
    Some(
        serde_json::json!({"v":1,"ok":true,"cursor":cursor,"enabled":enabled,"generation":generation,"hotkeys":sanitized}),
    )
}

pub(super) fn valid_cursor(s: &str) -> bool {
    s.split_once('-').is_some_and(|(epoch, seq)| {
        epoch.len() == 16
            && epoch
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
            && !seq.is_empty()
            && seq.len() <= 15
            && seq.bytes().all(|b| b.is_ascii_digit())
    })
}
