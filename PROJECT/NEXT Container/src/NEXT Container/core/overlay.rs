use super::paths::{reject_link, Paths};
use std::{
    fs::File,
    io::{self, Read},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum OverlayPower {
    On,
    Off,
    Unavailable,
}

impl OverlayPower {
    pub(crate) fn read(paths: &Paths) -> Self {
        Self::read_checked(paths).unwrap_or(Self::Unavailable)
    }

    pub(crate) fn next_ui(paths: &Paths) -> bool {
        Self::read_bytes(paths)
            .ok()
            .and_then(|bytes| {
                let data = bytes.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(&bytes);
                let value: serde_json::Value = serde_json::from_slice(data).ok()?;
                Some(value.get("Overlay")?.get("OverlayUi")?.as_str()? == "next")
            })
            .unwrap_or(false)
    }

    fn read_checked(paths: &Paths) -> io::Result<Self> {
        Ok(Self::parse(&Self::read_bytes(paths)?))
    }

    fn read_bytes(paths: &Paths) -> io::Result<Vec<u8>> {
        let dir = &paths.shared;
        let file = paths.launcher_config();
        reject_link(dir)?;
        reject_link(&file)?;
        let handle = File::open(file)?;
        if !handle.metadata()?.is_file() {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let mut bytes = Vec::new();
        handle.take(1_048_577).read_to_end(&mut bytes)?;
        if bytes.len() > 1_048_576 {
            return Err(io::ErrorKind::InvalidData.into());
        }
        Ok(bytes)
    }

    fn parse(bytes: &[u8]) -> Self {
        let bytes = bytes.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(bytes);
        let enabled = serde_json::from_slice::<serde_json::Value>(bytes)
            .ok()
            .and_then(|v| v.get("OSC")?.get("Enabled")?.as_bool());
        match enabled {
            Some(true) => Self::On,
            Some(false) => Self::Off,
            None => Self::Unavailable,
        }
    }

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::On => "on",
            Self::Off => "off",
            Self::Unavailable => "unavailable; treated as off",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_launcher_boolean_is_authoritative() {
        assert_eq!(
            OverlayPower::parse(br#"{"OSC":{"Enabled":true},"User":{"Enabled":false}}"#),
            OverlayPower::On
        );
        assert_eq!(
            OverlayPower::parse(br#"{"OSC":{"Enabled":false},"Overlay":{"Enabled":true}}"#),
            OverlayPower::Off
        );
        assert_eq!(
            OverlayPower::parse(br#"{"OSC":{"Enabled":"true"}}"#),
            OverlayPower::Unavailable
        );
        assert_eq!(
            OverlayPower::parse(br#"{"Overlay":{"Enabled":true}}"#),
            OverlayPower::Unavailable
        );
        assert_eq!(OverlayPower::parse(b"{"), OverlayPower::Unavailable);
    }
}
