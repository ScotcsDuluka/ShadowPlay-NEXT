//! RC107 crash lab. Runs exclusively via explicit ignored libtest names on V:.
//! Each kill uses the parent's Child::kill, while a real installer/recovery
//! subprocess is blocked at the requested hook. No test payload is executed.
use super::*;
use crate::{
    digest_file,
    dynamic_catalog::{self as catalog, Feed, Verified},
    dynamic_plan::{Binding, Channel, Grant, Intent, Role, Version},
};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD as B64, Engine};
use std::{
    cell::Cell,
    env,
    io::{BufRead, BufReader},
    os::windows::fs::MetadataExt,
    process::{Command, Stdio},
    time::Duration,
};

const LAB: &str = r"V:\ShadowPlay-NEXT-Package-Validation\ASTRA-Global-r112-20270101";
// Test-only immutable public pins. No discovery of credentials or feed locations.
const KEY: &str = match option_env!("ASTRA_LAB_XY") {Some(v)=>v,None=>""};
const PIN: &str = match option_env!("ASTRA_MATRIX_SHA") {Some(v)=>v,None=>""};
const SETUP: &str = match option_env!("ASTRA_LAB_SETUP") {Some(v)=>v,None=>""};
fn size()->u64 {option_env!("ASTRA_LAB_SIZE").expect("test EXE size").parse().unwrap()}
const CHILD: &str = "identity_transaction::recovery_tests::recovery_worker";
const PENDING: &str = ".next-activation-pending";

thread_local! {
    static ARMED: Cell<bool> = const { Cell::new(false) };
    static HOLD: std::cell::RefCell<Option<fs::File>> = const { std::cell::RefCell::new(None) };
}

thread_local! { static P0_PENDING: Cell<bool> = const { Cell::new(false) }; }
pub(super) fn p0_fail_after_commit() { P0_PENDING.set(true); }
thread_local! { static R111_EXIT: Cell<bool> = const { Cell::new(false) }; }
pub(super) fn r111_crash_after_commit(){ R111_EXIT.set(true); }

pub(super) fn fault(point: &str) -> R<()> {
    if point=="after-commit" && R111_EXIT.replace(false) {
        println!("R111 TEST child exit at durable COMMITTED, no stack unwinding");
        io::stdout().flush()?;
        std::process::exit(73);
    }
    if point == "after-commit" && P0_PENDING.replace(false) {
        return Err(fail("P0 simulated interruption after durable COMMITTED"));
    }
    if !ARMED.get() {
        return Ok(());
    }
    println!("POINT {point}");
    if env::var("ASTRA_KILL").as_deref() == Ok(point) {
        println!("KILL {point}");
        io::stdout().flush()?;
        std::thread::sleep(Duration::from_secs(60));
        panic!("parent did not kill child");
    }
    if point == "after-commit" && env::var("ASTRA_ERROR").as_deref() == Ok("hold-lock") {
        let lock = env::current_dir()?.join(LOCK);
        let handle = OpenOptions::new().read(true).share_mode(3).open(lock)?;
        HOLD.set(Some(handle));
        println!("INJECT hold-lock");
    }
    if env::var("ASTRA_ERROR").as_deref() == Ok(point) {
        println!("INJECT {point}");
        return Err(match point {
            "before-activation" => fail("fixture provisioning failure"),
            "before-cleanup" => io::Error::from_raw_os_error(32).into(),
            _ => io::Error::from_raw_os_error(112).into(), // ERROR_DISK_FULL
        });
    }
    Ok(())
}

fn input() -> PathBuf {
    Path::new(LAB).join("TEST/R111-HOLD/matrix")
}

fn catalog(grant: Option<&Grant>) -> R<Verified> {
    let dir = input();
    let source = dir.join("dynamic_catalog.json");
    let feed = dir.join("V2.json");
    no_links(&source)?;
    no_links(&feed)?;
    let catalog = fs::read(source)?;
    assert_eq!(catalog::sha(&catalog), PIN);
    assert_ne!(KEY, catalog::KEY);
    let f = Feed::parse(&fs::read(feed)?, SETUP, size(), grant)?;
    assert!(
        f.verify(&catalog).is_err(),
        "fixture must not use production signer"
    );
    f.verify_with(&catalog, KEY)
}

fn select(root: &Path, build: bool) -> R<dynamic::Selection> {
    let grant = build.then(|| Grant {
        intent: Intent {
            channel: Channel::CbtTest,
            version: Version::parse("4.10.1001.2").unwrap(),
            catalog_sha256: PIN.into(),
        },
        binding: Binding {
            account: "offline-fixture".into(),
            session: 1,
        },
        expires: 120,
        setup_sha256: SETUP.into(),
    });
    let proof:dynamic::BuildSignBinding=serde_json::from_slice(&fs::read(input().join("binding.json"))?)?;
    catalog(grant.as_ref())?.matrix_selection(root, grant.as_ref(), KEY,build.then_some(&proof))
}

fn install(root: &Path, kind: &str, reject: bool) -> R<()> {
    use Role::*;
    let mut selection = select(root, kind != "fresh")?;
    match kind {
        "fresh" => {
            assert_eq!(selection.roles(), [Launcher, Runtime]);
            assert_eq!(selection.channel(), "GLOBAL");
        }
        // Exercise the full and runtime-only physical paths with existing
        // signed fixture bytes. This override is absent from release builds.
        "full" => selection.fixture_roles(vec![Launcher, Runtime, Build]),
        "replace" => selection.fixture_roles(vec![Runtime, Build]),
        "runtime" => selection.fixture_roles(vec![Runtime]),
        "launcher" => selection.fixture_roles(vec![Launcher]),
        "selective" => assert_eq!(selection.roles(), [Build]),
        _ => panic!("unknown case"),
    }
    selection.preflight(&input())?.commit(
        || Ok(()),
        |_| {
            if reject {
                println!("REJECT postcheck");
                Err(fail("fixture postcheck rejected"))
            } else {
                Ok(())
            }
        },
    )?;
    Ok(())
}

fn verify(root: &Path, has_build: bool) -> R<String> {
    let c = catalog(None)?;
    let expected = if has_build {
        &c.descriptors[&Channel::CbtTest]
    } else {
        &c.global
    };
    let cipher = bounded(&root.join(w::BUILD_FILE), 65536)?;
    let env = w::unseal(&cipher)?;
    assert_eq!(env.schema, if has_build {2} else {1});
    assert_eq!(env.root, w::final_root_identity(root)?);
    assert_eq!(env.descriptor_b64, B64.encode(&expected.raw));
    assert_eq!(env.signature_b64, B64.encode(&expected.sig));
    assert_eq!(env.install_id.len(), 32);
    let signed = Signed {
        raw: &expected.raw,
        sig: &expected.sig,
    };
    let desc = checked(root, &signed, KEY, true, false, false)?;
    assert_eq!(desc.package_sha256, expected.desc.package_sha256);
    assert_eq!(root.join(BUILD).try_exists()?, has_build);
    assert!(root.join(w::GLOBAL_PROOF).is_file());
    Ok(catalog::sha(&cipher))
}

#[test]
#[ignore = "worker for rc107_crash_matrix only"]
fn recovery_worker() -> R<()> {
    let dir = PathBuf::from(env::var_os("ASTRA_CASE").ok_or("no case")?);
    let lab = Path::new(LAB);
    let matrix = dir.parent().ok_or("no matrix")?;
    assert_eq!(matrix.parent(), Some(lab));
    for (path, prefix) in [(matrix, ".next-crashes-"), (dir.as_path(), ".next-case-")] {
        let name = path.file_name().unwrap().to_str().unwrap();
        assert!(name.starts_with(prefix));
        assert!(name
            .bytes()
            .all(|b| b.is_ascii_digit() || b == b'-' || b == b'.' || b.is_ascii_lowercase()));
    }
    no_links(&dir)?;
    assert!(dir.canonicalize()?.starts_with(lab.canonicalize()?));
    let root = dir.join("Image");
    let kind = env::var("ASTRA_KIND")?;
    let op = env::var("ASTRA_OP")?;
    println!("\nWORKER {} {kind} {op}", std::process::id());
    let recover = op == "recover";
    if !recover {
        assert!(fs::read_dir(&dir)?.next().is_none());
        if kind != "fresh" {
            install(&root, "fresh", false)?;
            let build = matches!(kind.as_str(), "replace" | "runtime" | "launcher");
            if build {
                install(&root, "selective", false)?;
            }
            println!("OLD {}", verify(&root, build)?);
        }
    }
    ARMED.set(true);
    let result = if recover {
        recovery::fixture_recover(&root, KEY)
    } else {
        install(&root, &kind, op == "reject")
    };
    match result {
        Ok(()) => println!("RESULT ok"),
        Err(e) => println!("RESULT err {e}"),
    }
    Ok(())
}

#[derive(Default)]
struct Run {
    points: Vec<String>,
    old: Option<String>,
    err: Option<String>,
}

fn launch(dir: &Path, kind: &str, op: &str, kill: &str, inject: &str) -> R<Run> {
    let mut process = Command::new(env::current_exe()?)
        .current_dir(dir)
        .args([
            "--exact",
            CHILD,
            "--ignored",
            "--nocapture",
            "--test-threads=1",
        ])
        .env("ASTRA_CASE", dir)
        .env("ASTRA_KIND", kind)
        .env("ASTRA_OP", op)
        .env("ASTRA_KILL", kill)
        .env("ASTRA_ERROR", inject)
        .stdout(Stdio::piped())
        .spawn()?;
    let mut run = Run::default();
    let mut killed = false;
    let mut finished = false;
    let mut injected = false;
    let mut transcript = String::new();
    for s in BufReader::new(process.stdout.take().unwrap()).lines() {
        let s = s?;
        transcript.push_str(&s);
        transcript.push('\n');
        if let Some(point) = s.strip_prefix("KILL ") {
            process.kill()?;
            killed = true;
            assert_eq!(point, kill);
        } else if let Some(point) = s.strip_prefix("INJECT ") {
            assert_eq!(point, inject);
            injected = true;
        } else if let Some(point) = s.strip_prefix("POINT ") {
            run.points.push(point.to_owned());
        } else if let Some(hash) = s.strip_prefix("OLD ") {
            run.old = Some(hash.into());
        } else if let Some(result) = s.strip_prefix("RESULT ") {
            finished = true;
            if let Some(err) = result.strip_prefix("err ") {
                run.err = Some(err.to_owned());
            } else {
                assert_eq!(result, "ok");
            }
        }
    }
    let status = process.wait()?;
    println!(
        "CHILD {} {} {kind}/{op} kill={kill} intercept={inject} {status} old={} err={} points={}",
        process.id(),
        dir.file_name().unwrap().to_string_lossy(),
        run.old.as_deref().unwrap_or("-"),
        run.err.as_deref().unwrap_or("-"),
        run.points.join(",")
    );
    if killed != !kill.is_empty()
        || status.success() == killed
        || finished == killed
        || injected != !inject.is_empty()
    {
        return Err(fail(&format!(
            "child did not complete expected protocol: {transcript}"
        )));
    }
    Ok(run)
}

pub(super) fn fresh_for_evidence(root: &Path) -> R<&'static str> {
    assert!(root.starts_with(LAB));
    assert!(root
        .parent()
        .unwrap()
        .canonicalize()?
        .starts_with(Path::new(LAB).canonicalize()?));
    no_links(root)?;
    install(root, "fresh", false)?;
    Ok(KEY)
}

fn assert_image(dir: &Path, kind: &str, run: &Run, committed: bool) -> R<()> {
    let root = dir.join("Image");
    let identity = root.join(w::BUILD_FILE);
    let wanted = if committed {
        Some(digest_file(&identity)?)
    } else {
        run.old.clone()
    };
    if committed {
        assert_ne!(
            wanted, run.old,
            "old cipher published at committed boundary"
        );
    }
    for pass in 0..2 {
        let cold = launch(dir, kind, "recover", "", "")?;
        if let Some(error) = cold.err {
            return Err(fail(&format!("unexpected recovery blocker {error}")));
        }
        assert!(
            !cold.points.iter().any(|point| if committed {
                point.contains("rollback-") || point.ends_with("-restore")
            } else {
                point.ends_with("-activation")
            }),
            "wrong registration branch"
        );
        if pass == 1 {
            assert!(
                !cold.points.iter().any(|p| p.contains("rollback-")
                    || p == "before-activation"
                    || p == "before-cleanup"),
                "repeat recovery attempted a mutation"
            );
        }
        if let Some(hash) = &wanted {
            let build = if committed {
                kind != "fresh"
            } else {
                matches!(kind, "replace" | "runtime" | "launcher")
            };
            assert_eq!(&verify(&root, build)?, hash, "identity changed on relaunch");
        } else {
            assert!(!root.try_exists()?, "unexpected fresh image");
        }
        assert!(!dir.join(LOCK).try_exists()?);
        assert!(!dir.join(PENDING).try_exists()?);
    }
    println!(
        "EVIDENCE {} committed={committed} sha256={}",
        dir.display(),
        wanted.as_deref().unwrap_or("absent")
    );
    Ok(())
}

// Keep even the deepest synthetic image under the Windows legacy path limit.
fn fixture_dir(parent: &Path, kind: &str) -> R<PathBuf> {
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    for _ in 0..128 {
        let id = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let dir = parent.join(format!(".next-{kind}-{:x}-{id:x}", std::process::id()));
        match fs::create_dir(&dir) {
            Ok(()) => return Ok(dir),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e.into()),
        }
    }
    Err(fail("could not reserve fixture directory"))
}

struct Cases {
    dir: PathBuf,
    failed: usize,
    count: usize,
}

impl Cases {
    fn new() -> R<Self> {
        no_links(Path::new(LAB))?;
        let dir = fixture_dir(Path::new(LAB), "crashes")?;
        println!("\nLAB {} pin={PIN}", dir.display());
        Ok(Self {
            dir,
            failed: 0,
            count: 0,
        })
    }

    fn case(&mut self, name: &str, body: impl FnOnce(&Path) -> R<()>) -> R<()> {
        let dir = fixture_dir(&self.dir, "case")?;
        self.count += 1;
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| body(&dir)));
        match result {
            Ok(Ok(())) => println!("MATRIX\tPASS\t{name}\t{}", dir.display()),
            other => {
                self.failed += 1;
                println!("MATRIX\tFAIL\t{name}\t{}\t{other:?}", dir.display());
            }
        }
        Ok(())
    }

    fn finish(self) {
        println!(
            "TOTAL {} failures={} root={}",
            self.count,
            self.failed,
            self.dir.display()
        );
        assert!(self.count > 0);
        assert_eq!(self.failed, 0);
    }
}

fn boundaries(kind: &str) -> R<()> {
    let mut suite = Cases::new()?;
    let mut forward = Vec::new();
    let mut reverse = Vec::new();
    for (op, points) in [("install", &mut forward), ("reject", &mut reverse)] {
        suite.case(&format!("{kind}/{op}/baseline"), |dir| {
            let run = launch(dir, kind, op, "", "")?;
            assert_eq!(run.err.is_some(), op == "reject", "{:?}", run.err);
            assert_image(dir, kind, &run, op == "install")?;
            *points = run.points;
            Ok(())
        })?;
    }
    let commit = forward
        .iter()
        .position(|p| p == "after-commit")
        .ok_or("missing commit hook")?;
    assert!(reverse.iter().any(|p| p.starts_with("after-rollback-")));
    for (op, points) in [("install", &forward), ("reject", &reverse)] {
        let mut seen = BTreeSet::new();
        for (index, point) in points.iter().enumerate() {
            if !seen.insert(point)
                || (op == "reject"
                    && forward.contains(point)
                    && !point.ends_with("-cleanup")
                    && !point.ends_with("-done"))
            {
                continue;
            }
            let committed = op == "install" && index >= commit;
            suite.case(&format!("{kind}/{op}/kill/{point}"), |dir| {
                let run = launch(dir, kind, op, point, "")?;
                assert_image(dir, kind, &run, committed)
            })?;
        }
    }
    suite.finish();
    Ok(())
}

#[test]
#[ignore = "V: process-kill suite, pre-signed synthetic fixture"]
fn rc107_launcher() -> R<()> {boundaries("launcher")}
#[test]
#[ignore = "V: process-kill suite, pre-signed synthetic fixture"]
fn rc107_full() -> R<()> {
    boundaries("full")
}
#[test]
#[ignore = "V: process-kill suite, pre-signed synthetic fixture"]
fn rc107_fresh() -> R<()> {
    boundaries("fresh")
}
#[test]
#[ignore = "V: process-kill suite, pre-signed synthetic fixture"]
fn rc107_selective() -> R<()> {
    boundaries("selective")
}
#[test]
#[ignore = "V: process-kill suite, pre-signed synthetic fixture"]
fn rc107_replacement() -> R<()> {
    boundaries("replace")
}
#[test]
#[ignore = "V: process-kill suite, pre-signed synthetic fixture"]
fn rc107_runtime() -> R<()> {
    boundaries("runtime")
}

// Capture all names and bytes without traversing any reparse point.
fn fingerprint(dir: &Path) -> R<Vec<(PathBuf, String)>> {
    fn walk(result: &mut Vec<(PathBuf, String)>, at: &Path) -> R<()> {
        for entry in fs::read_dir(at)? {
            let p = entry?.path();
            let meta = fs::symlink_metadata(&p)?;
            let sha = if meta.file_attributes() & 0x400 != 0 {
                format!("reparse:{}", fs::read_link(&p)?.display())
            } else if meta.is_dir() {
                walk(result, &p)?;
                "dir".into()
            } else {
                digest_file(&p)?
            };
            result.push((p, sha));
        }
        Ok(())
    }
    let mut result = Vec::new();
    walk(&mut result, dir)?;
    result.sort();
    Ok(result)
}

fn current_tx(dir: &Path) -> R<PathBuf> {
    // Baseline installs retain earlier journals. The one containing the
    // predecessor is selected via backup content, never enumeration order.
    let mut tx = vec![];
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if path.join("previous-image").join(w::BUILD_FILE).is_file() {
            tx.push(path);
        }
    }
    assert_eq!(tx.len(), 1, "{tx:?}");
    Ok(tx.pop().unwrap())
}

fn corrupt(path: &Path) -> R<()> {
    let mut data = fs::read(path)?;
    let i = data.len() / 2;
    data[i] ^= 1;
    fs::write(path, data)?;
    Ok(())
}

fn junction(dir: &Path) -> R<()> {
    let dest = dir.join("Image/Runtime");
    let source = dir.join("old-runtime");
    fs::rename(&dest, &source)?;
    let result = Command::new(r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe")
        .current_dir(dir)
        .env("ASTRA_LINK", &dest)
        .env("ASTRA_TARGET", &source)
        .args(["-NoProfile", "-NonInteractive", "-Command",
            "$ErrorActionPreference='Stop'; New-Item -ItemType Junction -Path $env:ASTRA_LINK -Target $env:ASTRA_TARGET | Out-Null"])
        .status()?;
    assert!(result.success() && fs::symlink_metadata(&dest)?.file_attributes() & 0x400 != 0);
    Ok(())
}

fn refuse_damage(dir: &Path, kind: &str, point: &str, item: &str) -> R<()> {
    launch(dir, kind, "install", point, "")?;
    let tx = current_tx(dir)?;
    let journal = tx.join("journal");
    let root = dir.join("Image");
    let lock = dir.join(LOCK);
    let payload = root.join("Launcher.exe");
    let alias = dir.join("second-name");
    let phase = tx.join(if point == "before-commit" {
        "PREPARED"
    } else {
        "COMMITTED"
    });
    match item {
        "ambiguous-phase" => fs::copy(
            &phase,
            tx.join(if point == "before-commit" {
                "COMMITTED"
            } else {
                "PREPARED"
            }),
        )
        .map(|_| ())?,
        "phase-tamper" => corrupt(&phase)?,
        "phase-missing" => fs::rename(&phase, dir.join("withheld"))?,
        "pointer-tamper" => corrupt(&dir.join(PENDING))?,
        "pointer-missing" => fs::rename(dir.join(PENDING), dir.join("withheld"))?,
        "journal-missing" => fs::rename(&journal, dir.join("withheld"))?,
        "journal-tamper" => corrupt(&journal)?,
        "journal-hardlink" => fs::hard_link(journal, alias)?,
        "image-hardlink" => fs::hard_link(payload, alias)?,
        "lock-hardlink" => fs::hard_link(&lock, alias)?,
        "foreign" => fs::write(root.join("unknown.txt"), b"preserve this")?,
        "target-sha" => corrupt(&payload)?,
        "target-proof" => corrupt(&root.join(w::GLOBAL_PROOF))?,
        "predecessor-sha" => corrupt(&tx.join("previous-image").join(BASE))?,
        "owner" => corrupt(&root.join(OWNER))?,
        "same-version-wrong-cipher" => fs::copy(
            tx.join("previous-image").join(w::BUILD_FILE),
            root.join(w::BUILD_FILE),
        )
        .map(|_| ())?,
        "reparse" => junction(dir)?,
        _ => panic!("unknown damage"),
    }
    let before = fingerprint(dir)?;
    for _ in 0..2 {
        let cold = launch(dir, kind, "recover", "", "")?;
        assert!(cold.err.is_some(), "damage not blocked: {item}");
        assert!(lock.is_file(), "unvalidated lock was lost");
        assert_eq!(
            before,
            fingerprint(dir)?,
            "blocked recovery mutated bytes or topology"
        );
    }
    Ok(())
}

#[test]
#[ignore = "V: tamper matrix, pre-signed synthetic fixture"]
fn rc107_damage() -> R<()> {
    let mut suite = Cases::new()?;
    for kind in ["full", "selective"] {
        for point in ["before-commit", "after-commit"] {
            for item in [
                "ambiguous-phase",
                "phase-tamper",
                "phase-missing",
                "pointer-tamper",
                "pointer-missing",
                "journal-missing",
                "journal-tamper",
                "journal-hardlink",
                "image-hardlink",
                "lock-hardlink",
                "foreign",
                "target-sha",
                "target-proof",
                "same-version-wrong-cipher",
                "owner",
                "reparse",
            ] {
                suite.case(&format!("{kind}/{point}/{item}"), |dir| {
                    refuse_damage(dir, kind, point, item)
                })?;
            }
        }
        suite.case(&format!("{kind}/before-commit/predecessor-sha"), |dir| {
            refuse_damage(dir, kind, "before-commit", "predecessor-sha")
        })?;
    }
    suite.finish();
    Ok(())
}

#[test]
#[ignore = "V: I10-I12 retry matrix, pre-signed synthetic fixture"]
fn rc107_retry() -> R<()> {
    let mut suite = Cases::new()?;
    for kind in ["full", "selective"] {
        for (point, committed) in [("before-commit", false), ("after-commit", true)] {
            suite.case(&format!("{kind}/{point}/busy-lock"), |dir| {
                let run = launch(dir, kind, "install", point, "")?;
                let held = OpenOptions::new()
                    .read(true)
                    .share_mode(0)
                    .open(dir.join(LOCK))?;
                let blocked = launch(dir, kind, "recover", "", "")?;
                assert!(blocked.err.is_some());
                drop(held);
                assert_image(dir, kind, &run, committed)
            })?;
        }
        suite.case(
            &format!("{kind}/activation-pointer-missing-after-cleanup"),
            |dir| {
                launch(dir, kind, "install", "after-cleanup", "")?;
                fs::rename(dir.join(PENDING), dir.join("withheld"))?;
                let before = fingerprint(dir)?;
                for _ in 0..2 {
                    assert!(launch(dir, kind, "recover", "", "")?.err.is_some());
                    assert_eq!(before, fingerprint(dir)?);
                }
                Ok(())
            },
        )?;
        suite.case(&format!("{kind}/rollback-sharing-violation"), |dir| {
            let run = launch(dir, kind, "install", "before-commit", "")?;
            // Real Windows open handle: reads allowed, deletion/rename denied.
            let held = OpenOptions::new()
                .read(true)
                .share_mode(1)
                .open(dir.join("Image").join(w::BUILD_FILE))?;
            let failed = launch(dir, kind, "recover", "", "")?;
            assert!(failed.err.is_some());
            assert!(failed
                .points
                .iter()
                .any(|p| p.starts_with("before-rollback-")));
            assert!(dir.join(LOCK).is_file());
            drop(held);
            assert_image(dir, kind, &run, false)
        })?;
        suite.case(&format!("{kind}/two-recovery-kills"), |dir| {
            let run = launch(dir, kind, "install", "before-commit", "")?;
            let i = run
                .points
                .iter()
                .rev()
                .find_map(|p| p.strip_prefix("after-promote-"))
                .ok_or("no promotion hook")?;
            launch(dir, kind, "recover", &format!("before-rollback-{i}"), "")?;
            launch(dir, kind, "recover", &format!("after-rollback-{i}"), "")?;
            assert_image(dir, kind, &run, false)
        })?;
        suite.case(&format!("{kind}/committed-activation-kills"), |dir| {
            let run = launch(dir, kind, "install", "after-commit", "")?;
            launch(dir, kind, "recover", "before-activation", "")?;
            launch(dir, kind, "recover", "after-activation", "")?;
            assert_image(dir, kind, &run, true)
        })?;
        for (point, committed) in [
            ("before-flush-journal", false),
            ("before-flush-phase", false),
            ("before-flush-pending", false),
            ("before-flush-lock", false),
            ("before-flush-commit", false),
            ("before-flush-done", true),
            ("hold-lock", true),
            ("before-cleanup", true),
            ("before-activation", true),
        ] {
            suite.case(&format!("{kind}/error/{point}"), |dir| {
                let run = launch(dir, kind, "install", "", point)?;
                assert!(run.err.is_some());
                if matches!(point, "hold-lock" | "before-cleanup") {
                    assert!(dir.join(LOCK).is_file());
                    assert!(
                        run.err.as_deref().unwrap_or("").contains("Image committed"),
                        "cleanup must report committed classification"
                    );
                }
                if point == "before-activation" {
                    assert!(dir.join(PENDING).is_file());
                    let again = launch(dir, kind, "recover", "", point)?;
                    assert!(again.err.is_some());
                    assert!(dir.join(PENDING).is_file());
                }
                assert_image(dir, kind, &run, committed)
            })?;
        }
    }
    suite.finish();
    Ok(())
}

// The fresh path has no predecessor. A cleanup failure must still retain
// ownership of activation, and must never report a rolled-back or ready image.
#[test]
#[ignore="R111 lab, fresh post-commit cleanup and activation faults"]
fn rc107_fresh_late_failures()->R<()> {
    let mut suite=Cases::new()?;
    for point in ["hold-lock","before-cleanup","before-activation"] {
        suite.case(&format!("fresh/error/{point}"),|dir|{
            let failed=launch(dir,"fresh","install","",point)?;
            let message=failed.err.as_deref().ok_or("missing failure classification")?;
            assert!(dir.join(PENDING).is_file());
            if point=="before-activation" {
                // settle propagates the provisioning cause. Only a failure
                // inside forward is wrapped with "Activation pending".
                assert_eq!(message,"fixture provisioning failure");
                assert!(failed.points.iter().any(|p|p=="after-commit"));
                assert!(!failed.points.iter().any(|p|p=="after-activation"||p=="before-done"||p.contains("restore")));
                let token=fs::read(dir.join(PENDING))?;
                let body:Value=serde_json::from_slice(&token)?;
                let tx=dir.join(body["transaction"].as_str().ok_or("missing transaction")?);
                assert_eq!(tx.parent(),Some(dir));
                assert_eq!(fs::read(tx.join("retired.lock"))?,token);
                assert!(tx.join("COMMITTED").is_file()&&!tx.join("DONE").exists());
                assert!(recovery::clean(dir).is_err());
                let cipher=fs::read(dir.join("Image").join(w::BUILD_FILE))?;
                let retry=launch(dir,"fresh","recover","",point)?;
                assert!(retry.err.is_some() && dir.join(PENDING).is_file());
                assert_eq!(fs::read(dir.join(PENDING))?,token);
                assert!(tx.join("COMMITTED").is_file()&&!tx.join("DONE").exists());
                assert_eq!(cipher,fs::read(dir.join("Image").join(w::BUILD_FILE))?);
            } else {
                assert!(dir.join(LOCK).is_file());
                assert!(message.contains("Image committed"),"{message}");
                assert!(!failed.points.iter().any(|p|p.contains("restore")||p.contains("activation")));
            }
            assert_image(dir,"fresh",&failed,true)
        })?;
    }
    suite.finish();
    Ok(())
}
