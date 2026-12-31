use super::{request_is_authorized, send_json, Request};
use serde_json::json;
use std::{io,net::{SocketAddr,TcpStream}};
#[path = "../../Backend/NEXT Worker/src/gpu_http.rs"]
mod gpu_http;
use gpu_http::{payload,response,request_upstream};

const CONTAINER_ADDR: &str = "127.0.0.1:59012";
const PREFIX: &str = "/Duluka/v1/gpu/";

fn target(method: &str, path: &str) -> Option<&'static str> {
    match (method, path) {
        ("GET", "/Duluka/v1/gpu/manager") => Some("/v1/gpu/manager"),
        ("GET", "/Duluka/v1/gpu/manager-fresh") => Some("/v1/gpu/manager-fresh"),
        ("GET", "/Duluka/v1/gpu/profiles") => Some("/v1/gpu/profiles"),
        ("GET", "/Duluka/v1/gpu/running-games") => Some("/v1/gpu/running-games"),
        ("GET", "/Duluka/v1/gpu/running-profile-paths") => Some("/v1/gpu/running-profile-paths"),
        ("GET", "/Duluka/v1/gpu/file-picker/executable") => Some("/v1/gpu/file-picker/executable"),
        ("POST", "/Duluka/v1/gpu/profiles/add") => Some("/v1/gpu/profiles/add"),
        ("POST", "/Duluka/v1/gpu/profiles/save") => Some("/v1/gpu/profiles/save"),
        ("POST", "/Duluka/v1/gpu/profiles/remove") => Some("/v1/gpu/profiles/remove"),
        ("POST", "/Duluka/v1/gpu/preference/apply") => Some("/v1/gpu/preference/apply"),
        ("POST", "/Duluka/v1/gpu/preference/mode") => Some("/v1/gpu/preference/mode"),
        ("POST", "/Duluka/v1/gpu/preference/remove") => Some("/v1/gpu/preference/remove"),
        ("POST", "/Duluka/v1/gpu/restart") => Some("/v1/gpu/restart"),
        _ => None,
    }
}
pub(super) fn handles(path: &str) -> bool {
    path.starts_with(PREFIX)
}
pub(super) fn proxy(stream: &mut TcpStream, req: &Request) -> io::Result<()> {
    // Manager reads and mutations share the Backend-owned NEXT Worker cache.
    // Other explicit reads go to the original Container USER bridge.
    proxy_impl(stream, req, CONTAINER_ADDR.parse().expect("fixed loopback address"), true)
}
#[cfg(test)]
fn proxy_to(stream: &mut TcpStream, req: &Request, address: SocketAddr) -> io::Result<()> {
    proxy_impl(stream, req, address, false)
}
fn proxy_impl(stream: &mut TcpStream, req: &Request, address: SocketAddr, use_worker: bool) -> io::Result<()> {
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
    if matches!(route,"/v1/gpu/restart"|"/v1/gpu/preference/mode") && (!use_worker || !req.origin.as_deref().is_some_and(|o|matches!(o,"http://localhost:59014"|"http://127.0.0.1:59014"))) {
        let code=if route.ends_with("/restart"){"restart_denied"}else{"gpu_policy_denied"};
        return send_json(stream,403,json!({"error":code,"code":code}));
    }
    let Some(body) = payload(route, &req.method, &req.body) else {
        return send_json(stream, 400, json!({"error":"invalid_game_profile_request"}));
    };
    let result = if use_worker && (matches!(route, "/v1/gpu/manager" | "/v1/gpu/manager-fresh" | "/v1/gpu/file-picker/executable") || req.method == "POST") {
        match super::read_control_token() {
            Ok(Some(token)) => {
                let internal=format!("/v1/internal/game-profiles/{}", route.trim_start_matches("/v1/gpu/"));
                gpu_http::request_backend(super::BACKEND_ADDR.parse().expect("fixed backend address"), &req.method, &internal, &body, &token)
            },
            // A standalone Helper without the launch token retains its old direct,
            // same-origin bridge; it cannot reach a protected worker endpoint.
            Ok(None) if matches!(route,"/v1/gpu/restart"|"/v1/gpu/preference/mode")=>{let code=if route.ends_with("/restart"){"restart_denied"}else{"gpu_policy_denied"};return send_json(stream,403,json!({"error":code,"code":code}))},
            Ok(None) => request_upstream(address,&req.method,if route=="/v1/gpu/manager-fresh" {"/v1/gpu/manager"}else{route},&body),
            Err(e) => Err(e),
        }
    } else { request_upstream(address,&req.method,if route=="/v1/gpu/manager-fresh" {"/v1/gpu/manager"}else{route},&body) };
    match result {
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
    use std::{io::{Read,Write},time::Duration};
    #[test]
    fn fixed_routes_only() {
        assert_eq!(target("GET","/Duluka/v1/gpu/manager"),Some("/v1/gpu/manager"));
        assert_eq!(target("GET","/Duluka/v1/gpu/running-profile-paths"),Some("/v1/gpu/running-profile-paths"));
        assert_eq!(target("POST","/Duluka/v1/gpu/running-profile-paths"),None);
        assert_eq!(target("POST","/Duluka/v1/gpu/preference/apply"),Some("/v1/gpu/preference/apply"));
        assert_eq!(target("POST","/Duluka/v1/gpu/preference/mode"),Some("/v1/gpu/preference/mode"));
        assert_eq!(target("GET","/Duluka/v1/gpu/preference/mode"),None);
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
                    sec_fetch_site:Some("same-origin".into()),game_profile_header:header,content_type:None, media_range: None,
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
