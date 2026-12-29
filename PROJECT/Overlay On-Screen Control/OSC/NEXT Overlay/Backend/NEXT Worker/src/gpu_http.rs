use serde_json::Value;
use std::{io::{self,Read,Write},net::{SocketAddr,TcpStream},time::{Duration,Instant}};
const MAX_BODY: usize = 8192;
const MAX_RESPONSE: usize = 8 * 1024 * 1024;
pub(super) fn payload(route: &str, method: &str, input: &[u8]) -> Option<Vec<u8>> {
    if method == "GET" {
        return input.is_empty().then(Vec::new);
    }
    if input.len() > MAX_BODY {
        return None;
    }
    let value: Value = serde_json::from_slice(input).ok()?;
    let fields = value.as_object()?;
    if route == "/v1/gpu/preference/mode" {
        if fields.len()!=2 || !matches!(fields.get("mode")?.as_str()?, "default" | "powerSaving" | "highPerformance") {return None}
        let exe=fields.get("exePath")?.as_str()?;let b=exe.as_bytes();
        if b.len()<7||b.len()>512||!b[0].is_ascii_alphabetic()||b[1]!=b':'||!matches!(b[2],b'\\'|b'/')||!exe.to_ascii_lowercase().ends_with(".exe")||exe.chars().any(char::is_control)||exe[2..].contains(':'){return None}
        return serde_json::to_vec(&value).ok()
    }
    if route == "/v1/gpu/restart" {
        if fields.len()!=2 || fields.get("confirmed")?.as_bool()!=Some(true){return None}
        let exe=fields.get("exePath")?.as_str()?;let b=exe.as_bytes();
        if b.len()<7||b.len()>512||!b[0].is_ascii_alphabetic()||b[1]!=b':'||!matches!(b[2],b'\\'|b'/')||!exe.to_ascii_lowercase().ends_with(".exe")||exe.chars().any(char::is_control){return None}
        return serde_json::to_vec(&value).ok()
    }
    let allowed: &[&str] = match route {
        "/v1/gpu/profiles/save" => &["exePath", "name", "selectedAdapterId"],
        "/v1/gpu/preference/apply" => &["exePath", "selectedAdapterId"],
        _ => &["exePath"],
    };
    if fields.keys().any(|key| !allowed.contains(&key.as_str())) ||
        allowed.iter().any(|key| {
            let Some(s) = fields.get(*key).and_then(Value::as_str) else {
                return *key != "selectedAdapterId" || route != "/v1/gpu/profiles/save";
            };
            let limit = if *key == "exePath" { 512 } else { 128 };
            s.chars().count() > limit || s.chars().any(char::is_control)
                || (s.is_empty() && !(*key == "selectedAdapterId" && route == "/v1/gpu/profiles/save"))
        }) {
        return None;
    }
    let exe = fields.get("exePath")?.as_str()?;
    let b = exe.as_bytes();
    // Only ordinary absolute executable paths; the Container validates the
    // filesystem and profile/adapter ownership, and backs up registry edits.
    if b.len() < 7 || !b[0].is_ascii_alphabetic() || b[1] != b':' ||
        !matches!(b[2], b'\\' | b'/') || !exe.to_ascii_lowercase().ends_with(".exe") {
        return None;
    }
    serde_json::to_vec(&value).ok()
}
pub(super) fn response(bytes: &[u8]) -> Option<(u16, Value)> {
    let split = bytes.windows(4).position(|w| w == b"\r\n\r\n")?;
    if split > 16 * 1024 {
        return None;
    }
    let head = std::str::from_utf8(&bytes[..split]).ok()?;
    let mut lines = head.split("\r\n");
    let mut status_line = lines.next()?.split_whitespace();
    if status_line.next()? != "HTTP/1.1" { return None; }
    let status = status_line.next()?.parse::<u16>().ok()?;
    if !(200..=599).contains(&status) { return None; }
    let mut length = None;
    let mut json_type = false;
    for header in lines {
        let (key, value) = header.split_once(':')?;
        if key.eq_ignore_ascii_case("transfer-encoding") { return None; }
        if key.eq_ignore_ascii_case("content-length") {
            if length.is_some() { return None; }
            length = Some(value.trim().parse::<usize>().ok()?);
        }
        if key.eq_ignore_ascii_case("content-type") {
            json_type = value.trim().to_ascii_lowercase().starts_with("application/json");
        }
    }
    let body = &bytes[split+4..];
    if !json_type || length != Some(body.len()) { return None; }
    let value: Value = serde_json::from_slice(body).ok()?;
    value.is_object().then_some((status, value))
}
pub(super) fn request_upstream(address: SocketAddr, method: &str, route: &str, body: &[u8]) -> io::Result<Vec<u8>> {
    request(address, method, route, body, "127.0.0.1:59012", None, false)
}
// Only Backend uses this path: wait on the actual native dialog response,
// even if the original UI HTTP caller has timed out. A closed Container
// connection releases the Backend guard without a timer or heartbeat.
#[allow(dead_code)]
pub(super) fn request_picker_lifetime(address:SocketAddr)->io::Result<Vec<u8>> {
    request(address,"GET","/v1/gpu/file-picker/executable",b"","127.0.0.1:59012",None,true)
}
pub(super) fn request_backend(address: SocketAddr, method: &str, route: &str, body: &[u8], token: &str) -> io::Result<Vec<u8>> {
    if token.len()!=64 || !token.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)) {return Err(io::ErrorKind::PermissionDenied.into());}
    request(address,method,route,body,"127.0.0.1:59015",Some(token),false)
}
fn request(address:SocketAddr, method:&str,route:&str,body:&[u8],host:&str,token:Option<&str>,wait_dialog:bool)->io::Result<Vec<u8>> {
    let timeout = if route.ends_with("/restart"){Duration::from_secs(40)} else if route.ends_with("/file-picker/executable") {
        Duration::from_secs(if token.is_some(){125}else{120})
    } else if token.is_some() {Duration::from_secs(15)} else {
        Duration::from_secs(8)
    };
    let deadline = Instant::now() + timeout;
    let mut upstream = TcpStream::connect_timeout(&address, Duration::from_secs(2))?;
    upstream.set_write_timeout(Some(Duration::from_secs(2)))?;
    write!(upstream, "{method} {route} HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\nContent-Type: application/json\r\nContent-Length: {}\r\n", body.len())?;
    if let Some(token)=token {write!(upstream,"X-SPN-Overlay-Control: {token}\r\n")?;}
    upstream.write_all(b"\r\n")?;
    upstream.write_all(body)?;
    upstream.flush()?;
    let mut out = Vec::new();
    let mut block = [0u8; 8192];
    loop {
        if wait_dialog { upstream.set_read_timeout(None)?; }
        else {let remaining=deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero(){return Err(io::ErrorKind::TimedOut.into());}
            upstream.set_read_timeout(Some(remaining))?;}
        let n = upstream.read(&mut block)?;
        if n == 0 { return Ok(out); }
        if out.len() + n > MAX_RESPONSE { return Err(io::ErrorKind::InvalidData.into()); }
        out.extend_from_slice(&block[..n]);
    }
}
