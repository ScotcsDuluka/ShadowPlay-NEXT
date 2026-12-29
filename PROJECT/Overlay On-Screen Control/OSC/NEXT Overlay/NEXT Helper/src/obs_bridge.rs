use super::{send_json, Request};
use serde_json::{json, Value};
use std::{
    io::{self, Read, Write},
    net::{SocketAddr, TcpStream},
    time::Duration,
};

pub(super) const CONTAINER_ADDR: &str = "127.0.0.1:59012";
const MAX_RESPONSE: usize = 65_536;
const MAX_BODY: usize = 8192;

fn target(method: &str, path: &str) -> Option<&'static str> {
    match (method, path) {
        ("GET" | "POST", "/api/obs/settings") => Some("/v1/obs/settings"),
        ("GET", "/api/obs/status") => Some("/v1/obs/status"),
        _ => None,
    }
}
fn body(input: &[u8]) -> Option<Vec<u8>> {
    if input.len() > MAX_BODY {
        return None;
    }
    let data: Value = serde_json::from_slice(input).ok()?;
    let data = data.as_object()?;
    if data.keys().any(|key| {
        !matches!(
            key.as_str(),
            "enabled" | "host" | "port" | "password" | "clearPassword"
        )
    }) || data.get("enabled")?.as_bool().is_none()
        || data.get("host")?.as_str().is_none_or(|host| {
            host.is_empty() || host.len() > 255 || host.chars().any(char::is_control)
        })
        || data
            .get("port")?
            .as_u64()
            .is_none_or(|port| !(1..=65535).contains(&port))
        || data
            .get("password")
            .is_some_and(|v| v.as_str().is_none_or(|p| p.len() > 1024))
        || data.get("clearPassword").is_some_and(|v| !v.is_boolean())
    {
        return None;
    }
    serde_json::to_vec(data).ok()
}
fn unwrap(response: &[u8], kind: &str) -> Option<(u16, Value)> {
    let split = response.windows(4).position(|w| w == b"\r\n\r\n")?;
    let head = std::str::from_utf8(&response[..split]).ok()?;
    let status = head
        .lines()
        .next()?
        .split_whitespace()
        .nth(1)?
        .parse::<u16>()
        .ok()?;
    if status != 200 {
        return None;
    }
    let envelope: Value = serde_json::from_slice(&response[split + 4..]).ok()?;
    if envelope["handled"].as_bool() != Some(true) {
        return None;
    }
    let status = u16::try_from(envelope["statusCode"].as_u64()?).ok()?;
    if !(200..=599).contains(&status) {
        return None;
    }
    let value = envelope["body"].as_object()?;
    // Only the documented public settings/status fields may cross into the
    // renderer. Never expose a password, unexpected credential, or event envelope.
    if !(200..=299).contains(&status) {
        let mut public = serde_json::Map::new();
        for key in ["error", "message"] {
            if let Some(v) = value.get(key).filter(|v| v.is_string()) {
                public.insert(key.to_owned(), v.clone());
            }
        }
        return Some((status, Value::Object(public)));
    }
    let keys: &[&str] = if kind.ends_with("settings") {
        &["enabled", "host", "port", "passwordConfigured"]
    } else {
        &[
            "enabled",
            "connected",
            "recording",
            "recordingKnown",
            "host",
            "port",
            "version",
            "error",
        ]
    };
    if !keys.iter().all(|key| value.contains_key(*key)) {
        return None;
    }
    let mut public = serde_json::Map::new();
    for key in keys {
        public.insert((*key).to_owned(), value.get(*key)?.clone());
    }
    if kind.ends_with("settings") {
        if let Some(v) = value
            .get("forward")
            .and_then(|v| v.get("record_state_changed"))
            .and_then(Value::as_bool)
        {
            public.insert("forward".to_owned(), json!({"record_state_changed":v}));
        }
    }
    Some((status, Value::Object(public)))
}

pub(super) fn proxy(
    stream: &mut TcpStream,
    request: &Request,
    address: SocketAddr,
) -> io::Result<()> {
    let Some(route) = target(&request.method, &request.path) else {
        return send_json(stream, 404, json!({"error":"obs_route_not_found"}));
    };
    let payload = if request.method == "POST" {
        match body(&request.body) {
            Some(value) => value,
            None => return send_json(stream, 400, json!({"error":"invalid_obs_settings"})),
        }
    } else {
        if !request.body.is_empty() {
            return send_json(stream, 400, json!({"error":"invalid_obs_request"}));
        }
        Vec::new()
    };
    let result = (|| -> io::Result<Vec<u8>> {
        let mut upstream = TcpStream::connect_timeout(&address, Duration::from_secs(2))?;
        upstream.set_read_timeout(Some(Duration::from_secs(4)))?;
        upstream.set_write_timeout(Some(Duration::from_secs(3)))?;
        write!(upstream,"{} {route} HTTP/1.1\r\nHost: 127.0.0.1:59012\r\nConnection: close\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n",request.method,payload.len())?;
        upstream.write_all(&payload)?;
        upstream.flush()?;
        let mut bytes = Vec::new();
        upstream
            .take((MAX_RESPONSE + 1) as u64)
            .read_to_end(&mut bytes)?;
        Ok(bytes)
    })();
    match result {
        Ok(bytes) if bytes.len() <= MAX_RESPONSE => match unwrap(&bytes, route) {
            Some((status, data)) => send_json(stream, status, data),
            None => send_json(stream, 502, json!({"error":"invalid_obs_response"})),
        },
        Err(e)
            if matches!(
                e.kind(),
                io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock
            ) =>
        {
            send_json(stream, 504, json!({"error":"obs_service_timeout"}))
        }
        _ => send_json(stream, 502, json!({"error":"obs_service_unavailable"})),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fixed_routes_and_strict_json() {
        assert_eq!(target("GET", "/api/obs/status"), Some("/v1/obs/status"));
        assert_eq!(
            target("POST", "/api/obs/settings"),
            Some("/v1/obs/settings")
        );
        assert_eq!(target("POST", "/api/obs/status"), None);
        assert_eq!(target("GET", "/api/obs/settings?x=1"), None);
        assert_eq!(target("GET", "http://example.org"), None);
        assert!(body(br#"{"enabled":false,"host":"127.0.0.1","port":4455}"#).is_some());
        assert!(
            body(br#"{"enabled":true,"host":"localhost","port":4455,"password":"draft"}"#)
                .is_some()
        );
        assert!(body(br#"{"enabled":true,"host":"localhost","port":65536}"#).is_none());
        assert!(
            body(br#"{"enabled":true,"host":"localhost","port":4455,"path":"/etc"}"#).is_none()
        );
    }
    #[test]
    fn unwrap_preserves_status_but_never_returns_unexpected_password() {
        let response=b"HTTP/1.1 200 OK\r\n\r\n{\"handled\":true,\"statusCode\":200,\"body\":{\"enabled\":false,\"host\":\"127.0.0.1\",\"port\":4455,\"passwordConfigured\":true,\"password\":\"never-expose\",\"forward\":{\"record_state_changed\":true}},\"events\":[]}";
        let (status, result) = unwrap(response, "/v1/obs/settings").unwrap();
        assert_eq!(status, 200);
        assert_eq!(result["passwordConfigured"], true);
        assert!(result.get("password").is_none());
        let error=b"HTTP/1.1 200 OK\r\n\r\n{\"handled\":true,\"statusCode\":400,\"body\":{\"error\":\"invalid port\"},\"events\":[]}";
        assert_eq!(unwrap(error, "/v1/obs/settings").unwrap().0, 400);
        assert!(unwrap(b"invalid", "/v1/obs/status").is_none());
    }
}
#[test]
fn loopback_transport_unwraps_settings_and_preserves_password_omission() {
    use std::{net::TcpListener, thread};
    let container = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = container.local_addr().unwrap();
    let upstream = thread::spawn(move || {
        let (mut wire, _) = container.accept().unwrap();
        wire.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
        let mut received = Vec::new();
        loop {
            let mut b = [0u8; 1024];
            let n = wire.read(&mut b).unwrap();
            assert!(n > 0);
            received.extend_from_slice(&b[..n]);
            if let Some(split) = received.windows(4).position(|w| w == b"\r\n\r\n") {
                let head = std::str::from_utf8(&received[..split]).unwrap();
                let len = head
                    .lines()
                    .find_map(|l| l.strip_prefix("Content-Length: "))
                    .unwrap()
                    .parse::<usize>()
                    .unwrap();
                if received.len() >= split + 4 + len {
                    assert!(head.starts_with("POST /v1/obs/settings HTTP/1.1"));
                    let p: Value = serde_json::from_slice(&received[split + 4..]).unwrap();
                    assert_eq!(p["enabled"], true);
                    assert_eq!(p["port"], 4455);
                    assert!(p.get("password").is_none());
                    break;
                }
            }
        }
        wire.write_all(b"HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n{\"handled\":true,\"statusCode\":200,\"body\":{\"enabled\":true,\"host\":\"127.0.0.1\",\"port\":4455,\"passwordConfigured\":true,\"forward\":{\"record_state_changed\":true}},\"events\":[]}").unwrap();
    });
    let downstream = TcpListener::bind("127.0.0.1:0").unwrap();
    let local = downstream.local_addr().unwrap();
    let worker = thread::spawn(move || {
        let (mut server, _) = downstream.accept().unwrap();
        let request = Request {
            method: "POST".into(),
            path: "/api/obs/settings".into(),
            body: br#"{"enabled":true,"host":"127.0.0.1","port":4455}"#.to_vec(),
            wait_for_event: false,
            host: Some("localhost:59014".into()),
            origin: Some("http://localhost:59014".into()),
            referer: None,
            sec_fetch_site: Some("same-origin".into()),
            game_profile_header: None,
            content_type: None, media_range: None,
        };
        assert!(crate::request_is_authorized(&request));
        proxy(&mut server, &request, address).unwrap();
    });
    let mut client = TcpStream::connect(local).unwrap();
    let mut response = Vec::new();
    client.read_to_end(&mut response).unwrap();
    upstream.join().unwrap();
    worker.join().unwrap();
    let split = response.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
    let data: Value = serde_json::from_slice(&response[split + 4..]).unwrap();
    assert_eq!(data["enabled"], true);
    assert_eq!(data["passwordConfigured"], true);
    assert!(data.get("password").is_none());
}
