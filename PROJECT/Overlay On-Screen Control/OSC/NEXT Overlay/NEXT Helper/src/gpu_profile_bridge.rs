use super::{request_is_authorized, send_json, Request};
use serde_json::{json, Value};
use std::{
    io::{self, Read, Write},
    net::{SocketAddr, TcpStream},
    time::{Duration, Instant},
};

const CONTAINER_ADDR: &str = "127.0.0.1:59012";
const PREFIX: &str = "/Duluka/v1/gpu/";
const MAX_BODY: usize = 8192;
const MAX_RESPONSE: usize = 8 * 1024 * 1024;

fn target(method: &str, path: &str) -> Option<&'static str> {
    match (method, path) {
        ("GET", "/Duluka/v1/gpu/manager") => Some("/v1/gpu/manager"),
        ("GET", "/Duluka/v1/gpu/profiles") => Some("/v1/gpu/profiles"),
        ("GET", "/Duluka/v1/gpu/running-games") => Some("/v1/gpu/running-games"),
        ("GET", "/Duluka/v1/gpu/running-profile-paths") => Some("/v1/gpu/running-profile-paths"),
        ("GET", "/Duluka/v1/gpu/file-picker/executable") => Some("/v1/gpu/file-picker/executable"),
        ("POST", "/Duluka/v1/gpu/profiles/add") => Some("/v1/gpu/profiles/add"),
        ("POST", "/Duluka/v1/gpu/profiles/save") => Some("/v1/gpu/profiles/save"),
        ("POST", "/Duluka/v1/gpu/profiles/remove") => Some("/v1/gpu/profiles/remove"),
        ("POST", "/Duluka/v1/gpu/preference/apply") => Some("/v1/gpu/preference/apply"),
        ("POST", "/Duluka/v1/gpu/preference/remove") => Some("/v1/gpu/preference/remove"),
        _ => None,
    }
}
pub(super) fn handles(path: &str) -> bool {
    path.starts_with(PREFIX)
}
fn payload(route: &str, method: &str, input: &[u8]) -> Option<Vec<u8>> {
    if method == "GET" {
        return input.is_empty().then(Vec::new);
    }
    if input.len() > MAX_BODY {
        return None;
    }
    let value: Value = serde_json::from_slice(input).ok()?;
    let fields = value.as_object()?;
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
fn response(bytes: &[u8]) -> Option<(u16, Value)> {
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
fn request_upstream(address: SocketAddr, method: &str, route: &str, body: &[u8]) -> io::Result<Vec<u8>> {
    let timeout = if route.ends_with("/file-picker/executable") {
        Duration::from_secs(120)
    } else {
        Duration::from_secs(8)
    };
    let deadline = Instant::now() + timeout;
    let mut upstream = TcpStream::connect_timeout(&address, Duration::from_secs(2))?;
    upstream.set_write_timeout(Some(Duration::from_secs(2)))?;
    write!(upstream, "{method} {route} HTTP/1.1\r\nHost: 127.0.0.1:59012\r\nConnection: close\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n", body.len())?;
    upstream.write_all(body)?;
    upstream.flush()?;
    let mut out = Vec::new();
    let mut block = [0u8; 8192];
    loop {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() { return Err(io::ErrorKind::TimedOut.into()); }
        upstream.set_read_timeout(Some(remaining))?;
        let n = upstream.read(&mut block)?;
        if n == 0 { return Ok(out); }
        if out.len() + n > MAX_RESPONSE { return Err(io::ErrorKind::InvalidData.into()); }
        out.extend_from_slice(&block[..n]);
    }
}
pub(super) fn proxy(stream: &mut TcpStream, req: &Request) -> io::Result<()> {
    proxy_to(stream, req, CONTAINER_ADDR.parse().expect("fixed loopback address"))
}
fn proxy_to(stream: &mut TcpStream, req: &Request, address: SocketAddr) -> io::Result<()> {
    if !request_is_authorized(req) || req.game_profile_header.as_deref() != Some("1") ||
        req.sec_fetch_site.as_deref().is_some_and(|s| s != "same-origin") {
        return send_json(stream, 403, json!({"error":"game_profile_origin_denied"}));
    }
    let Some(route) = target(&req.method, &req.path) else {
        return send_json(stream, 404, json!({"error":"game_profile_route_not_found"}));
    };
    if req.method == "POST" &&
        !req.content_type.as_deref().is_some_and(|v| v == "application/json" || v.starts_with("application/json;")) {
        return send_json(stream, 415, json!({"error":"game_profile_json_required"}));
    }
    let Some(body) = payload(route, &req.method, &req.body) else {
        return send_json(stream, 400, json!({"error":"invalid_game_profile_request"}));
    };
    match request_upstream(address,&req.method,route,&body) {
        Ok(bytes) => match response(&bytes) {
            // Only the game/GPU API allowlist is reachable; its status is kept.
            Some((status, value)) => send_json(stream,status,value),
            None => send_json(stream,502,json!({"error":"invalid_game_profile_response"})),
        },
        Err(e) if matches!(e.kind(),io::ErrorKind::TimedOut|io::ErrorKind::WouldBlock) =>
            send_json(stream,504,json!({"error":"game_profile_service_timeout"})),
        _ => send_json(stream,502,json!({"error":"game_profile_service_unavailable"})),
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fixed_routes_only() {
        assert_eq!(target("GET","/Duluka/v1/gpu/manager"),Some("/v1/gpu/manager"));
        assert_eq!(target("GET","/Duluka/v1/gpu/running-profile-paths"),Some("/v1/gpu/running-profile-paths"));
        assert_eq!(target("POST","/Duluka/v1/gpu/running-profile-paths"),None);
        assert_eq!(target("POST","/Duluka/v1/gpu/preference/apply"),Some("/v1/gpu/preference/apply"));
        assert_eq!(target("GET","/Duluka/v1/gpu/manager?x=1"),None);
        assert_eq!(target("POST","/Duluka/v1/gpu/backups/restore"),None);
        assert_eq!(target("GET","/Duluka/v1/gpu/preference/apply"),None);
    }
    #[test]
    fn validate_request_shapes_and_paths() {
        assert!(payload("/v1/gpu/profiles/save","POST",br#"{"exePath":"C:\\Games\\X.exe","name":"X","selectedAdapterId":""}"#).is_some());
        assert!(payload("/v1/gpu/profiles/save","POST",br#"{"exePath":"C:\\Games\\X.exe","name":"X"}"#).is_some());
        assert!(payload("/v1/gpu/preference/apply","POST",br#"{"exePath":"C:\\Games\\X.exe","selectedAdapterId":"gpu1"}"#).is_some());
        assert!(payload("/v1/gpu/preference/apply","POST",br#"{"exePath":"C:\\Games\\X.exe","selectedAdapterId":""}"#).is_none());
        assert!(payload("/v1/gpu/profiles/add","POST",br#"{"exePath":"\\\\server\\X.exe"}"#).is_none());
        assert!(payload("/v1/gpu/profiles/add","POST",br#"{"exePath":"C:\\Games\\X.exe","arbitrary":true}"#).is_none());
        assert!(payload("/v1/gpu/manager","GET",b"{}").is_none());
    }
    #[test]
    fn same_origin_bridge_forwards_bounded_read_only_request_and_blocks_missing_header() {
        use std::{net::TcpListener, thread};
        let upstream=TcpListener::bind("127.0.0.1:0").unwrap();
        let addr=upstream.local_addr().unwrap();
        let mock=thread::spawn(move||{
            let (mut stream,_)=upstream.accept().unwrap();
            stream.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
            let mut data=Vec::new();let mut block=[0u8;512];
            while !data.windows(4).any(|w|w==b"\r\n\r\n"){
                let n=stream.read(&mut block).unwrap();assert!(n>0);data.extend_from_slice(&block[..n]);
            }
            assert!(std::str::from_utf8(&data).unwrap().starts_with("GET /v1/gpu/manager HTTP/1.1\r\nHost: 127.0.0.1:59012\r\n"));
            let json=br#"{"profiles":[],"adapters":[],"windowsApps":[]}"#;
            write!(stream,"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",json.len()).unwrap();
            stream.write_all(json).unwrap();
        });
        let listener=TcpListener::bind("127.0.0.1:0").unwrap();
        let local=listener.local_addr().unwrap();
        let helper=thread::spawn(move||{
            for header in [None,Some("1".to_owned())]{
                let (mut stream,_)=listener.accept().unwrap();
                let request=Request {
                    method:"GET".into(),path:"/Duluka/v1/gpu/manager".into(),body:Vec::new(),
                    wait_for_event:false,host:Some("localhost:59014".into()),
                    origin:Some("http://localhost:59014".into()),referer:None,
                    sec_fetch_site:Some("same-origin".into()),game_profile_header:header,content_type:None,
                };
                proxy_to(&mut stream,&request,addr).unwrap();
            }
        });
        for expected in ["HTTP/1.1 403","HTTP/1.1 200"] {
            let mut stream=TcpStream::connect(local).unwrap();
            stream.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
            let mut result=String::new();stream.read_to_string(&mut result).unwrap();
            assert!(result.starts_with(expected),"{result}");
        }
        helper.join().unwrap();mock.join().unwrap();
    }

    #[test]
    fn response_status_and_exact_length() {
        let b=br#"{"error":"conflict"}"#;
        let mut wire=format!("HTTP/1.1 409 Conflict\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n",b.len()).into_bytes();
        wire.extend(b);
        assert_eq!(response(&wire).unwrap().0,409);
        wire.push(b'X');
        assert!(response(&wire).is_none());
    }
}
