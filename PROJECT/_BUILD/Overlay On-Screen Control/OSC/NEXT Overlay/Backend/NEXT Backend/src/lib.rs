use serde_json::{json, Map, Value};
use std::{
    fs::{self, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

const SCHEMA_VERSION: u64 = 1;
const MAX_DATA_BYTES: usize = 1_048_576;
static TEMP_SEQUENCE: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, PartialEq, Eq)]
pub enum StoreError {
    Conflict { current_revision: u64 },
    InvalidData(&'static str),
    Io(io::ErrorKind),
}

impl From<io::Error> for StoreError {
    fn from(error: io::Error) -> Self {
        Self::Io(error.kind())
    }
}

pub struct OverlayDataStore {
    path: PathBuf,
    revision: u64,
    values: Map<String, Value>,
}

impl OverlayDataStore {
    pub fn open(path: impl Into<PathBuf>) -> Result<Self, StoreError> {
        let path = path.into();
        reject_reparse_points(&path)?;
        let (revision, values) = match fs::read(&path) {
            Ok(bytes) => {
                if bytes.len() > MAX_DATA_BYTES {
                    return Err(StoreError::InvalidData("Overlay Data file is too large"));
                }
                if bytes.is_empty() {
                    (0, Map::new())
                } else {
                    decode_document(&bytes)?
                }
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => (0, Map::new()),
            Err(error) => return Err(error.into()),
        };
        Ok(Self {
            path,
            revision,
            values,
        })
    }

    pub fn snapshot(&self) -> Value {
        json!({
            "schemaVersion": SCHEMA_VERSION,
            "revision": self.revision,
            "values": self.values
        })
    }

    pub fn replace(&mut self, expected_revision: u64, values: Value) -> Result<Value, StoreError> {
        self.check_revision(expected_revision)?;
        let values = values
            .as_object()
            .cloned()
            .ok_or(StoreError::InvalidData("values must be a JSON object"))?;
        self.commit(values)
    }

    pub fn patch(&mut self, expected_revision: u64, patch: Value) -> Result<Value, StoreError> {
        self.check_revision(expected_revision)?;
        let patch = patch
            .as_object()
            .ok_or(StoreError::InvalidData("patch must be a JSON object"))?;
        let mut values = self.values.clone();
        for (key, value) in patch {
            values.insert(key.clone(), value.clone());
        }
        self.commit(values)
    }

    fn check_revision(&self, expected_revision: u64) -> Result<(), StoreError> {
        if expected_revision != self.revision {
            return Err(StoreError::Conflict {
                current_revision: self.revision,
            });
        }
        Ok(())
    }

    fn commit(&mut self, values: Map<String, Value>) -> Result<Value, StoreError> {
        let revision = self
            .revision
            .checked_add(1)
            .ok_or(StoreError::InvalidData("revision counter exhausted"))?;
        let document = json!({
            "schemaVersion": SCHEMA_VERSION,
            "revision": revision,
            "values": values
        });
        let bytes = serde_json::to_vec_pretty(&document)
            .map_err(|_| StoreError::InvalidData("Overlay Data could not be serialized"))?;
        if bytes.len() > MAX_DATA_BYTES {
            return Err(StoreError::InvalidData(
                "Overlay Data exceeds the size limit",
            ));
        }

        let parent = self
            .path
            .parent()
            .ok_or(StoreError::InvalidData("Overlay Data path has no parent"))?;
        fs::create_dir_all(parent)?;
        reject_reparse_points(&self.path)?;

        let sequence = TEMP_SEQUENCE.fetch_add(1, Ordering::Relaxed);
        let temp = parent.join(format!(
            ".overlay-data-{}-{sequence}.tmp",
            std::process::id()
        ));
        let write_result = write_temp(&temp, &bytes);
        if let Err(error) = write_result {
            let _ = fs::remove_file(&temp);
            return Err(error.into());
        }
        if let Err(error) = fs::rename(&temp, &self.path) {
            let _ = fs::remove_file(&temp);
            return Err(error.into());
        }

        self.revision = revision;
        self.values = document["values"]
            .as_object()
            .cloned()
            .expect("serialized Overlay Data values remain an object");
        Ok(self.snapshot())
    }
}

fn decode_document(bytes: &[u8]) -> Result<(u64, Map<String, Value>), StoreError> {
    let document: Value = serde_json::from_slice(bytes)
        .map_err(|_| StoreError::InvalidData("Overlay Data is not valid JSON"))?;
    let object = document.as_object().ok_or(StoreError::InvalidData(
        "Overlay Data root must be an object",
    ))?;
    let schema =
        object
            .get("schemaVersion")
            .and_then(Value::as_u64)
            .ok_or(StoreError::InvalidData(
                "Overlay Data schemaVersion is missing",
            ))?;
    if schema != SCHEMA_VERSION {
        return Err(StoreError::InvalidData(
            "Overlay Data schema version is unsupported",
        ));
    }
    let revision = object
        .get("revision")
        .and_then(Value::as_u64)
        .ok_or(StoreError::InvalidData("Overlay Data revision is missing"))?;
    let values = object
        .get("values")
        .and_then(Value::as_object)
        .cloned()
        .ok_or(StoreError::InvalidData(
            "Overlay Data values must be an object",
        ))?;
    Ok((revision, values))
}

fn write_temp(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut file = OpenOptions::new().write(true).create_new(true).open(path)?;
    file.write_all(bytes)?;
    file.sync_all()
}

fn reject_reparse_points(path: &Path) -> io::Result<()> {
    let mut current = PathBuf::new();
    for component in path.components() {
        current.push(component);
        match fs::symlink_metadata(&current) {
            Ok(metadata) => {
                if metadata.file_type().is_symlink() {
                    return Err(io::Error::new(
                        io::ErrorKind::PermissionDenied,
                        "Overlay Data path contains a symbolic link",
                    ));
                }
                #[cfg(windows)]
                {
                    use std::os::windows::fs::MetadataExt;
                    if metadata.file_attributes() & 0x400 != 0 {
                        return Err(io::Error::new(
                            io::ErrorKind::PermissionDenied,
                            "Overlay Data path contains a reparse point",
                        ));
                    }
                }
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error),
        }
    }
    Ok(())
}

pub fn default_data_path() -> io::Result<PathBuf> {
    if let Some(path) = std::env::var_os("NEXT_OVERLAY_DATA_FILE").filter(|p| !p.is_empty()) {
        let file = PathBuf::from(path);
        if !file.is_absolute() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "NEXT_OVERLAY_DATA_FILE must be an absolute path",
            ));
        }
        return Ok(file);
    }
        // Resolve the runtime installation rather than the compiler's staging directory.
    // Test builds may still discover their repository fixture, but released binaries
    // never use the build machine's source path.
    #[cfg(test)]
    for ancestor in Path::new(env!("CARGO_MANIFEST_DIR")).ancestors() {
        let directory = ancestor.join("DataOverlay");
        if directory.is_dir() { return Ok(directory.join("data.json")); }
    }
    let exe = std::env::current_exe()?;
    let package = exe.ancestors().find(|a| a.join("Launcher.exe").is_file() && a.join("NEXT Container").is_dir());
    let name = package.and_then(|a|a.file_name()).and_then(|a|a.to_str()).unwrap_or("");
    let product = name.eq_ignore_ascii_case("ShadowPlay NEXT")
        || name.split_once(' ').is_some_and(|(version,tag)| version.split('.').count()==4
            && version.split('.').all(|v|!v.is_empty()&&v.bytes().all(|c|c.is_ascii_digit()))
            && tag.starts_with('[')&&tag.ends_with(']'));
    if name.eq_ignore_ascii_case("Build-DEV") {
        // Preserve the existing developer repository's data only when discovered
        // from the actual executable, never from a compiled absolute path.
        if let Some(root)=package {
            for ancestor in root.ancestors() {
                let file=ancestor.join("PROJECT").join("DataOverlay").join("data.json");
                if file.is_file(){return Ok(file)}
            }
        }
    }
    let app_data = std::env::var_os("APPDATA").filter(|p| !p.is_empty())
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "APPDATA is not available"))?;
    let folder=if product {"ShadowPlay NEXT"} else if name.ends_with("-TEST") {"ShadowPlay NEXT TEST"} else {"ShadowPlay NEXT DEV"};
    Ok(PathBuf::from(app_data).join(folder).join("Overlay Data").join("data.json"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    struct TestDir(PathBuf);

    impl TestDir {
        fn new() -> Self {
            let nonce = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            Self(
                std::env::temp_dir()
                    .join(format!("next-overlay-data-{}-{nonce}", std::process::id())),
            )
        }

        fn file(&self) -> PathBuf {
            self.0.join("Overlay Data").join("overlay-data.json")
        }
    }

    impl Drop for TestDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn absent_file_starts_empty_and_commits_survive_reopen() {
        let dir = TestDir::new();
        let mut store = OverlayDataStore::open(dir.file()).unwrap();
        assert_eq!(
            store.snapshot(),
            json!({"schemaVersion": 1, "revision": 0, "values": {}})
        );

        let saved = store
            .replace(0, json!({"opacity": 0.8, "position": {"x": 20, "y": 30}}))
            .unwrap();
        assert_eq!(saved["revision"], 1);

        let reopened = OverlayDataStore::open(dir.file()).unwrap();
        assert_eq!(reopened.snapshot(), saved);
    }

    #[test]
    fn existing_empty_placeholder_is_initialized_on_first_write() {
        let dir = TestDir::new();
        fs::create_dir_all(dir.file().parent().unwrap()).unwrap();
        fs::write(dir.file(), []).unwrap();
        let mut store = OverlayDataStore::open(dir.file()).unwrap();
        assert_eq!(store.snapshot()["revision"], 0);
        store.replace(0, json!({"visible": true})).unwrap();
        assert_eq!(
            OverlayDataStore::open(dir.file()).unwrap().snapshot()["values"]["visible"],
            true
        );
    }

    #[test]
    fn default_path_resolves_to_project_dataoverlay() {
        if std::env::var_os("NEXT_OVERLAY_DATA_FILE").is_some() {
            return;
        }
        let project = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .find(|ancestor| ancestor.join("DataOverlay").is_dir())
            .expect("repository DataOverlay directory should be discoverable");
        assert_eq!(
            default_data_path().unwrap(),
            project.join("DataOverlay").join("data.json")
        );
    }

    #[test]
    fn patch_merges_only_supplied_top_level_values() {
        let dir = TestDir::new();
        let mut store = OverlayDataStore::open(dir.file()).unwrap();
        store
            .replace(0, json!({"opacity": 0.8, "visible": true}))
            .unwrap();
        let updated = store.patch(1, json!({"opacity": 0.5})).unwrap();
        assert_eq!(updated["values"], json!({"opacity": 0.5, "visible": true}));
        assert_eq!(updated["revision"], 2);
    }

    #[test]
    fn stale_revision_does_not_overwrite_current_values() {
        let dir = TestDir::new();
        let mut store = OverlayDataStore::open(dir.file()).unwrap();
        store.replace(0, json!({"visible": true})).unwrap();
        assert_eq!(
            store.replace(0, json!({"visible": false})),
            Err(StoreError::Conflict {
                current_revision: 1
            })
        );
        assert_eq!(store.snapshot()["values"]["visible"], true);
    }

    #[test]
    fn invalid_root_and_unknown_schema_fail_closed() {
        let dir = TestDir::new();
        fs::create_dir_all(dir.file().parent().unwrap()).unwrap();
        fs::write(&dir.file(), b"[]").unwrap();
        assert!(matches!(
            OverlayDataStore::open(dir.file()),
            Err(StoreError::InvalidData(
                "Overlay Data root must be an object"
            ))
        ));

        fs::write(
            &dir.file(),
            br#"{"schemaVersion":99,"revision":0,"values":{}}"#,
        )
        .unwrap();
        assert!(matches!(
            OverlayDataStore::open(dir.file()),
            Err(StoreError::InvalidData(
                "Overlay Data schema version is unsupported"
            ))
        ));
    }
}
