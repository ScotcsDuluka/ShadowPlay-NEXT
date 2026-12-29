// ShadowPlay Helper catalog. Recognition is not permission to execute an action.
pub(super) const APPLICATIONS: &[&str] = &[
    "OpenShare",
    "PTT",
    "FPS",
    "Screenshot",
    "RecordSave",
    "RecordToggle",
    "BroadcastToggle",
    "BroadcastPauseToggle",
    "CameraToggle",
    "MicToggle",
    "DVRToggle",
    "InstantReplayToggle",
    "CommentsToggle",
    "OverlayASwitch",
    "OverlayBSwitch",
    "OverlayCSwitch",
    "ModsUI",
    "ModsToggle",
    "ModsPreset1",
    "ModsPreset2",
    "ModsPreset3",
    "NvCameraUI",
    "OcToolUIToggle",
    "OverlayFocus",
    "PMOCOverlayCycle",
    "PMOCOverlayVisibility",
    "PMOCLoggingToggle",
    "PMOCResetAverageMetrics",
];
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum OpenShareIntent {
    Set(bool),
    Toggle,
}
pub(super) fn open_share(command: &str) -> Option<OpenShareIntent> {
    match command {
        "overlay.open" => Some(OpenShareIntent::Set(true)),
        "overlay.close" => Some(OpenShareIntent::Set(false)),
        "overlay.hotkey.OpenShare" => Some(OpenShareIntent::Toggle),
        _ => None,
    }
}
pub(super) fn accepts(command: &str) -> bool {
    open_share(command).is_some()
        || command
            .strip_prefix("overlay.hotkey.")
            .is_some_and(|action| APPLICATIONS.contains(&action))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn launcher_open_is_never_a_toggle_and_hotkey_is_always_a_toggle() {
        assert_eq!(open_share("overlay.open"), Some(OpenShareIntent::Set(true)));
        assert_eq!(
            open_share("overlay.close"),
            Some(OpenShareIntent::Set(false))
        );
        assert_eq!(
            open_share("overlay.hotkey.OpenShare"),
            Some(OpenShareIntent::Toggle)
        );
        assert_eq!(open_share("overlay.hotkey.FPS"), None);
        assert!(!accepts("overlay.toggle"));
        assert!(!accepts("overlay.hotkey.OpenShare.false"));
    }
    #[test]
    fn native_performance_shortcuts_are_distinct_non_toggle_commands() {
        for action in ["PMOCOverlayCycle", "PMOCOverlayVisibility", "PMOCLoggingToggle", "PMOCResetAverageMetrics"] {
            let command = format!("overlay.hotkey.{action}");
            assert!(accepts(&command));
            assert_eq!(open_share(&command), None);
            assert!(hotkey_request(action, &"0".repeat(64)).is_some());
        }
    }
    #[test]
    fn hotkeys_other_than_open_share_are_queued_with_the_control_token() {
        let token = "0".repeat(64);
        assert_eq!(
            hotkey_request("FPS", &token),
            Some(format!(
                "POST /?hk=FPS HTTP/1.1\r\nHost: 127.0.0.1:59015\r\nX-SPN-Overlay-Control: {token}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
            ))
        );
        for bad in ["", "Open Share", "../x", "FPS\r\nX: y", "\u{e9}"] {
            assert!(hotkey_request(bad, &token).is_none(), "{bad:?}");
        }
        let cursor = "0123456789abcdef-1";
        assert!(hotkey_request_with_cursor("FPS",&token,Some(cursor)).unwrap().starts_with("POST /?hk=FPS&cursor=0123456789abcdef-1 HTTP/1.1"));
        assert!(hotkey_request_with_cursor("FPS",&token,Some("bad")).is_none());
        assert!(hotkey_request(&"a".repeat(40), &token).is_some());
        assert!(hotkey_request(&"a".repeat(41), &token).is_none());
        assert_eq!(status("HTTP/1.1 200 OK\r\n\r\n"), Some("200"));
        assert_eq!(
            status("HTTP/1.0 503 Service Unavailable\r\n\r\n"),
            Some("503")
        );
        assert_eq!(status(""), None);
    }
    #[test]
    fn hotkey_is_taken_only_when_the_backend_accepts_the_queue() {
        use std::io::{Read, Write};
        let control = BackendControl("0".repeat(64), None);
        // A stand-in for NEXT Backend: it notes the request and answers as told.
        let answer = |reply: &'static str| {
            let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let port = listener.local_addr().unwrap().port();
            let (sender, seen) = std::sync::mpsc::channel();
            let server = std::thread::spawn(move || {
                let (mut socket, _) = listener.accept().unwrap();
                let mut request = [0u8; 1024];
                let n = socket.read(&mut request).unwrap();
                sender
                    .send(String::from_utf8_lossy(&request[..n]).into_owned())
                    .unwrap();
                socket.write_all(reply.as_bytes()).unwrap();
            });
            let taken = control.exchange(port, hotkey_request("FPS", &control.0).unwrap());
            server.join().unwrap();
            (taken, seen.recv().unwrap())
        };
        let (taken, request) = answer(
            "HTTP/1.1 202 Accepted\r\nContent-Length: 11\r\nConnection: close\r\n\r\n{\"ok\":true}",
        );
        assert_eq!(taken.as_deref().and_then(status), Some("202"));
        assert!(request.starts_with(&format!(
            "POST /?hk=FPS HTTP/1.1\r\nHost: 127.0.0.1:59015\r\nX-SPN-Overlay-Control: {}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            control.0
        )), "{request}");
        let (taken, _) = answer(
            "HTTP/1.1 503 Service Unavailable\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
        );
        assert_eq!(taken.as_deref().and_then(status), Some("503"));
        // Nobody listening: no verdict, so the helper's acknowledgement is unaffected.
        let free = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let closed = free.local_addr().unwrap().port();
        drop(free);
        assert!(control
            .exchange(closed, hotkey_request("FPS", &control.0).unwrap())
            .is_none());
    }
}
const BACKEND: u16 = 59015;
pub(super) struct BackendControl(String, Option<super::paths::Paths>);
impl BackendControl {
    pub(super) fn from_paths(paths: &super::paths::Paths) -> Option<Self> {
        use std::io::Read;
        let path = paths.control_token();
        super::paths::reject_link(&paths.shared).ok()?;
        super::paths::reject_link(&path).ok()?;
        let mut data = String::new();
        std::fs::File::open(path)
            .ok()?
            .take(80)
            .read_to_string(&mut data)
            .ok()?;
        let data = data.trim();
        (data.len() == 64
            && data
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)))
        .then(|| Self(data.to_owned(), Some(super::paths::Paths{root:paths.root.clone(),shared:paths.shared.clone(),local:paths.local.clone()})))
    }
    pub(super) fn port(&self) -> u16 {
        if self.1.as_ref().is_some_and(super::overlay::OverlayPower::legacy_selected) { 59011 } else { BACKEND }
    }
    pub(super) fn apply(&self, intent: OpenShareIntent) -> bool {
        self.apply_inner(intent, None).unwrap_or(false)
    }
    fn apply_inner(&self, intent: OpenShareIntent, cursor: Option<&str>) -> Option<bool> {
        let raw = match intent {
            OpenShareIntent::Set(true) => "true",
            OpenShareIntent::Set(false) => "false",
            OpenShareIntent::Toggle => "\"toggle\"",
        };
        let body = match cursor { Some(cursor) if super::hotkey_config::valid_cursor(cursor) && intent == OpenShareIntent::Toggle => format!("{{\"mode\":{raw},\"cursor\":\"{cursor}\"}}"), Some(_) => return None, None => format!("{{\"mode\":{raw}}}") };
        let port=self.port();
        let reply=self.exchange(port,format!("POST /Backend/v.1.0/OpenShare HTTP/1.0\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\nContent-Type: application/json\r\nX-SPN-Overlay-Control: {}\r\nContent-Length: {}\r\n\r\n{body}",self.0,body.len()))?;
        let (head, body) = reply.split_once("\r\n\r\n")?;
        let raw: serde_json::Value = serde_json::from_str(body).ok()?;
        let open = raw.get("open")?.as_bool()?;
        Some(
            status(head) == Some("200")
                && raw.get("ok")?.as_bool()?
                && match intent {
                    OpenShareIntent::Set(wanted) => open == wanted,
                    OpenShareIntent::Toggle => true,
                },
        )
    }
    // The Backend enqueues a Crimson hotkey event; 202 means it accepted the event.
    pub(super) fn hotkey(&self, action: &str, cursor: &str) -> bool {
        if action == "OpenShare" { return self.apply_inner(OpenShareIntent::Toggle, Some(cursor)).unwrap_or(false); }
        hotkey_request_with_cursor(action, &self.0, Some(cursor))
            .and_then(|request| { let port=self.port(); self.exchange(port, request.replace("Host: 127.0.0.1:59015",&format!("Host: 127.0.0.1:{port}"))) })
            .is_some_and(|reply| status(&reply) == Some("202"))
    }
    // One bounded request to NEXT Overlay Backend; None when it does not answer in time.
    fn exchange(&self, port: u16, request: String) -> Option<String> {
        use std::{
            io::{Read, Write},
            net::{SocketAddr, TcpStream},
            time::{Duration, Instant},
        };
        let budget = Duration::from_millis(180);
        let mut stream =
            TcpStream::connect_timeout(&SocketAddr::from(([127, 0, 0, 1], port)), budget).ok()?;
        stream.set_write_timeout(Some(budget)).ok()?;
        stream.write_all(request.as_bytes()).ok()?;
        let deadline = Instant::now() + budget;
        let mut response = Vec::new();
        let mut buf = [0; 512];
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return None;
            }
            stream.set_read_timeout(Some(left)).ok()?;
            let n = stream.read(&mut buf).ok()?;
            if n == 0 {
                break;
            }
            response.extend_from_slice(&buf[..n]);
            if response.len() > 2048 {
                return None;
            }
        }
        std::str::from_utf8(&response).ok().map(str::to_owned)
    }
}
// The status code of a response's first line.
fn status(reply: &str) -> Option<&str> {
    reply.lines().next()?.split_whitespace().nth(1)
}
// A hotkey name and token are bounded before constructing an HTTP request.
#[cfg(test)]
fn hotkey_request(action: &str, token: &str) -> Option<String> { hotkey_request_with_cursor(action,token,None) }
fn hotkey_request_with_cursor(action: &str, token: &str, cursor: Option<&str>) -> Option<String> {
    if action.is_empty()
        || action.len() > 40
        || !action
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_')
        || token.len() != 64
        || !token
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    {
        return None;
    }
    let query = match cursor { Some(c) if super::hotkey_config::valid_cursor(c) => format!("&cursor={c}"), Some(_) => return None, None => String::new() };
    Some(format!("POST /?hk={action}{query} HTTP/1.1\r\nHost: 127.0.0.1:{BACKEND}\r\nX-SPN-Overlay-Control: {token}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"))
}
