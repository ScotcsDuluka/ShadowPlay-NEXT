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
    fn hotkeys_other_than_open_share_use_the_helper_contract() {
        assert_eq!(hotkey_request("FPS"),Some("POST /?hk=FPS HTTP/1.1\r\nHost: 127.0.0.1:59011\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_owned()));
        for bad in ["", "Open Share", "../x", "FPS\r\nX: y", "\u{e9}"] {
            assert!(hotkey_request(bad).is_none(), "{bad:?}");
        }
        assert!(hotkey_request(&"a".repeat(40)).is_some());
        assert!(hotkey_request(&"a".repeat(41)).is_none());
        assert_eq!(status("HTTP/1.1 200 OK\r\n\r\n"), Some("200"));
        assert_eq!(
            status("HTTP/1.0 503 Service Unavailable\r\n\r\n"),
            Some("503")
        );
        assert_eq!(status(""), None);
    }
    #[test]
    fn hotkey_is_taken_only_on_a_200_from_the_node_service() {
        use std::io::{Read, Write};
        let control = BackendControl("0".repeat(64));
        // A stand-in for the Node service: it notes the request and answers as told.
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
            let taken = control.exchange(port, hotkey_request("FPS").unwrap());
            server.join().unwrap();
            (taken, seen.recv().unwrap())
        };
        let (taken, request) =
            answer("HTTP/1.1 200 OK\r\nContent-Length: 9\r\nConnection: close\r\n\r\nfired FPS");
        assert_eq!(taken.as_deref().and_then(status), Some("200"));
        assert!(request.starts_with("POST /?hk=FPS HTTP/1.1\r\nHost: 127.0.0.1:59011\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"),"{request}");
        let (taken, _) = answer(
            "HTTP/1.1 503 Service Unavailable\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
        );
        assert_eq!(taken.as_deref().and_then(status), Some("503"));
        // Nobody listening: no verdict, so the helper's acknowledgement is unaffected.
        let free = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let closed = free.local_addr().unwrap().port();
        drop(free);
        assert!(control
            .exchange(closed, hotkey_request("FPS").unwrap())
            .is_none());
    }
}
const NODE: u16 = 59011;
pub(super) struct BackendControl(String);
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
        .then(|| Self(data.to_owned()))
    }
    pub(super) fn apply(&self, intent: OpenShareIntent) -> bool {
        self.apply_inner(intent).unwrap_or(false)
    }
    fn apply_inner(&self, intent: OpenShareIntent) -> Option<bool> {
        let raw = match intent {
            OpenShareIntent::Set(true) => "true",
            OpenShareIntent::Set(false) => "false",
            OpenShareIntent::Toggle => "\"toggle\"",
        };
        let body = format!("{{\"mode\":{raw}}}");
        let reply=self.exchange(NODE,format!("POST /Backend/v.1.0/OpenShare HTTP/1.0\r\nHost: 127.0.0.1:{NODE}\r\nConnection: close\r\nContent-Type: application/json\r\nX-SPN-Overlay-Control: {}\r\nContent-Length: {}\r\n\r\n{body}",self.0,body.len()))?;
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
    // A hotkey other than OpenShare reaches the page through the Node service's
    // legacy helper contract (`POST /?hk=<Name>`); 200 means the page took it.
    pub(super) fn hotkey(&self, action: &str) -> bool {
        hotkey_request(action)
            .and_then(|request| self.exchange(NODE, request))
            .is_some_and(|reply| status(&reply) == Some("200"))
    }
    // One bounded request to the Node service; None when nothing usable answered in time.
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
// Only a name the Node route accepts (`[A-Za-z0-9_]+`), bounded like the pipe message.
fn hotkey_request(action: &str) -> Option<String> {
    if action.is_empty()
        || action.len() > 40
        || !action
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_')
    {
        return None;
    }
    Some(format!("POST /?hk={action} HTTP/1.1\r\nHost: 127.0.0.1:{NODE}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"))
}
