use super::paths::{reject_link, Paths};
use serde_json::Value;
use std::{fs, io};
const DEFAULT: &str = include_str!("../../../Container.config.json");
#[derive(Debug, PartialEq, Eq)]
pub struct Config {
    pub logging: bool,
    pub user_requested: bool,
    pub control_client_sid: Option<String>,
}
impl Config {
    pub fn load(paths: &Paths) -> io::Result<Self> {
        use std::io::Read;
        let p = paths.config();
        reject_link(&p)?;
        let file = match fs::File::open(&p) {
            Ok(file) => file,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return parse(DEFAULT.as_bytes()),
            Err(e) => return Err(e),
        };
        if !file.metadata()?.is_file() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "config must be a file",
            ));
        }
        let mut bytes = Vec::new();
        file.take(65537).read_to_end(&mut bytes)?;
        if bytes.len() > 65536 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "config too large",
            ));
        }
        parse(&bytes)
    }
}
fn parse(bytes: &[u8]) -> io::Result<Config> {
    let v: Value =
        serde_json::from_slice(bytes).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    if !v.is_object() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "config must be object",
        ));
    }
    let control_client_sid = match v.get("Control") {
        None => None,
        Some(section) if section.is_object() => match section.get("AllowedClientSid") {
            None | Some(Value::Null) => None,
            Some(Value::String(s)) => Some(s.clone()),
            _ => {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "Control.AllowedClientSid must be a string",
                ))
            }
        },
        _ => {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Control must be an object",
            ))
        }
    };
    Ok(Config {
        logging: v["Logging"]["Enabled"].as_bool().unwrap_or(true),
        user_requested: v["User"]["Enabled"].as_bool().unwrap_or(false),
        control_client_sid,
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn defaults() {
        assert_eq!(
            parse(DEFAULT.as_bytes()).unwrap(),
            Config {
                logging: true,
                user_requested: false,
                control_client_sid: None
            }
        );
    }
    #[test]
    fn invalid() {
        assert!(parse(b"bad").is_err());
    }
    #[test]
    fn wrong_type() {
        assert!(
            !parse(br#"{"User":{"Enabled":"true"}}"#)
                .unwrap()
                .user_requested
        );
    }
    #[test]
    fn explicit() {
        assert_eq!(
            parse(br#"{"Logging":{"Enabled":false},"User":{"Enabled":true}}"#).unwrap(),
            Config {
                logging: false,
                user_requested: true,
                control_client_sid: None
            }
        );
    }
}
