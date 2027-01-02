//! A verified catalog, authenticated installation and in-memory redemption
//! determine every role. No URL, target, version or channel from the WebView.
use super::*;
use crate::{
    dynamic_catalog::{sha, Detached, Package, Verified, VerifiedDescriptor, KEY},
    dynamic_plan as plan,
    split_release::{self as split, is_runtime},
};
use plan::{Action, Artifact, BuildArtifact, Channel, Grant, Role, Version};
use serde_json::json;
use sha2::{Sha256,Digest}; use base64::{engine::general_purpose::URL_SAFE_NO_PAD as B64,Engine};
use std::collections::BTreeMap;

// A transient Windows scanner/share lock may outlive the move attempt. Retry
// only those failures, never replace an existing destination or follow links.
pub(super) fn rename_transaction(from: &Path, to: &Path) -> R<()> {
    for attempt in 0..=12 {
        no_links(from)?;
        no_links(to)?;
        if to.try_exists()? { return Err(fail("transaction destination occupied")); }
        use std::os::windows::ffi::OsStrExt;
        let wide = |path: &Path| path.as_os_str().encode_wide().chain(Some(0)).collect::<Vec<u16>>();
        let (a,b) = (wide(from), wide(to));
        // MoveFileExW without REPLACE_EXISTING is atomic no-replace.
        let moved = unsafe { windows_sys::Win32::Storage::FileSystem::MoveFileExW(a.as_ptr(), b.as_ptr(), 8) };
        let moved = if moved != 0 { Ok(()) } else { Err(io::Error::last_os_error()) };
        match moved {
            Ok(()) => return Ok(()),
            Err(e) if attempt < 12 && matches!(e.raw_os_error(), Some(5 | 32 | 33)) => {
                if !from.try_exists()? || to.try_exists()? { return Err(e.into()); }
                std::thread::sleep(std::time::Duration::from_millis(200));
            }
            Err(e) => return Err(e.into()),
        }
    }
    unreachable!()
}
/// Display only. No route, grant, archive SHA or identity is derived from this file.
fn runtime_display(runtime: &Package) -> R<Vec<u8>> {
    if runtime.role != "runtime" || runtime.channel != "GLOBAL" {
        return Err(fail("Runtime display requires the Global Runtime role"));
    }
    Ok(serde_json::to_vec(&json!({
        "schema":1, "role":"runtime", "distribution":"Global", "channel":"Stable",
        "installedVersion":runtime.version, "manifestSha256":runtime.manifest_sha256,
        "authorizesInstallation":false
    }))?)
}

fn global_receipt(id: &str, launch: &str, mut entries: Vec<Entry>) -> R<serde_json::Value> {
    entries.sort_by(|a, b| a.path.cmp(&b.path));
    if id == split::RC100_ID {
        // RC100 signs the publisher's original array order. Compare every
        // file first, including spelling, length and content digest.
        let receipt: serde_json::Value =
            serde_json::from_slice(include_bytes!("../assets/split097/base-receipt.json"))?;
        let manifest = &receipt["manifest"];
        let mut expected: Vec<Entry> = serde_json::from_value(manifest["entries"].clone())?;
        expected.sort_by(|a, b| a.path.cmp(&b.path));
        if receipt["archive_sha256"] != id
            || manifest["release"] != launch
            || sha(&serde_json::to_vec(manifest)?) != split::RC100_MANIFEST
            || expected.len() != entries.len()
            || expected
                .iter()
                .zip(&entries)
                .any(|(a, b)| a.path != b.path || a.size != b.size || a.sha256 != b.sha256)
        {
            return Err(fail("Payload differs from signed RC100 Global inventory"));
        }
        return Ok(receipt);
    }
    Ok(json!({"schema":1, "channel":"GLOBAL", "archive_sha256":id,
        "manifest":{"schema_version":1, "product":"ShadowPlay NEXT",
        "release":launch, "entries":entries}}))
}

impl VerifiedDescriptor {
    fn as_signed(&self) -> Signed<'_> {
        Signed {
            raw: &self.raw,
            sig: &self.sig,
        }
    }
}
struct Prior {
    signed: VerifiedDescriptor,
    cipher: Vec<u8>,
    base: Vec<Entry>,
    build: Vec<Entry>,
    installed: plan::Installed,
}
/// Probe the installed role without contacting a channel or relying on an
/// unauthenticated folder name. Refuse damaged/foreign partial installations.
/// Direct Setup opens the protected maintenance UI only. The uninstaller
/// independently verifies service authority and requires explicit confirmation.
pub fn open_verified_uninstaller(root:&Path)->R<()>{
    if !verified_presence(root)?.0{return Err(fail("Uninstall requires a verified Launcher"))}
    crate::maintenance::launch_verified_ui(root)
}
pub fn verified_presence(root:&Path)->R<(bool,bool)>{
    Ok(match verified_target(root)? {None=>(false,false),Some((ch,_))=>(true,ch!="GLOBAL")})
}
pub fn verified_target(root:&Path)->R<Option<(String,String)>>{
    if !exists(root)? || fs::read_dir(root)?.next().is_none(){return Ok(None)}
    w::production_root(root)?;w::protected(root,false)?;w::protected(root.parent().ok_or("missing parent")?,false)?;w::protected(&root.join(w::BUILD_FILE),true)?;
    let cipher=bounded(&root.join(w::BUILD_FILE),65536)?;let env=w::unseal(&cipher)?;
    if !matches!(env.schema,1|2)||env.root.to_lowercase()!=w::final_root_identity(root)?.to_lowercase()||env.install_id.len()!=32||!env.install_id.bytes().all(|x|x.is_ascii_digit()||matches!(x,b'a'..=b'f')){return Err(fail("unrecognized sealed installation"))}
    let signed=Detached{descriptor_b64:env.descriptor_b64,signature_b64:env.signature_b64}.verify(KEY)?;
    let (base,build)=receipts(root)?;
    let (desc,entries)=d::verify_dynamic(&signed.raw,&signed.sig,KEY,&base,build.as_ref())?;
    if desc.schema==2 { check_v2_receipts(root)?; }
    verify_global_proof(root,&base,KEY,true)?;
    exact_inventory(root,&entries,build.is_some(),true,true,false)?;
    let base_entries:Vec<Entry>=serde_json::from_value(base["manifest"]["entries"].clone())?;
    split::check_layout(&base_entries,&entries[base_entries.len()..],&desc.runtime_sha256)?;
    if !root.join("Launcher.exe").is_file(){return Err(fail("verified Launcher missing"))}
    Ok(Some((desc.channel,desc.version)))
}
fn check_v2_receipts(root:&Path)->R<()>{
    if !root.join(w::GLOBAL_PROOF).try_exists()? {return Err(fail("Missing v2 Global proof"))}
    for name in [BASE,BUILD] {
        let bytes=bounded(&root.join(name),MAX)?;
        let receipt:Value=serde_json::from_slice(&bytes)?;
        let expected=if name==BASE {4} else {5};
        if receipt.as_object().is_none_or(|v|v.len()!=expected) || serde_json::to_vec(&receipt)?!=bytes {
            return Err(fail("Non-canonical Build Sign receipt"));
        }
    }
    Ok(())
}
fn previous(root: &Path, c: &Verified, key: &str, protect: bool) -> R<Option<Prior>> {
    if !exists(root)? || fs::read_dir(root)?.next().is_none() {
        return Ok(None);
    }
    if protect {
        w::production_root(root)?;
        w::protected(root, false)?;
        w::protected(root.parent().ok_or("missing parent")?, false)?;
        w::protected(&root.join(w::BUILD_FILE), true)?
    }
    let cipher = bounded(&root.join(w::BUILD_FILE), 65536)?;
    let env = w::unseal(&cipher)?;
    if !matches!(env.schema, 1 | 2)
        || env.root.to_lowercase() != w::final_root_identity(root)?.to_lowercase()
        || env.install_id.len() != 32
        || !env
            .install_id
            .bytes()
            .all(|x| x.is_ascii_digit() || matches!(x, b'a'..=b'f'))
    {
        return Err(fail("unrecognized sealed installation"));
    }
    let signed = Detached {
        descriptor_b64: env.descriptor_b64,
        signature_b64: env.signature_b64,
    }
    .verify(key)?;
    let (b, m) = receipts(root)?;
    let (desc, entries) = d::verify_dynamic(&signed.raw, &signed.sig, key, &b, m.as_ref())?;
    if desc.schema==2 { check_v2_receipts(root)?; }
    exact_inventory(root, &entries, m.is_some(), true, protect, false)?;verify_global_proof(root,&b,key,protect)?;
    let base: Vec<Entry> = serde_json::from_value(b["manifest"]["entries"].clone())?;
    let build = entries[base.len()..].to_vec();
    split::check_layout(&base, &build, &desc.runtime_sha256)?;
    let id = b["archive_sha256"]
        .as_str()
        .ok_or("missing base identity")?;
    let mh = sha(&serde_json::to_vec(&b["manifest"])?);
    let (launcher, runtime) =
        if id == c.global.desc.package_sha256 && mh == c.global.desc.manifest_sha256 {
            (c.catalog.launcher.clone(), c.catalog.runtime.clone())
        } else if id == split::RC100_ID && mh == split::RC100_MANIFEST {
            split::rc100_roles()?
        } else {
            let x = c
                .body
                .previous_bases
                .iter()
                .find(|x| x.package_sha256 == id && x.manifest_sha256 == mh)
                .ok_or(
                    "Unknown signed base. Preserve installation until this predecessor is listed.",
                )?;
            (x.launcher.artifact()?, x.runtime.artifact()?)
        };
    if Version::parse(
        b["manifest"]["release"]
            .as_str()
            .ok_or("missing base version")?,
    )? != launcher.version
    {
        return Err(fail("signed base version differs"));
    }
    let old = if let Some(m) = m {
        let channel = Channel::parse(&desc.channel)?;
        // v1 receipts attest content hash + version, not historical compressed
        // length. The planner compares installed Builds solely by hash/version.
        let size = c
            .catalog
            .builds
            .get(&channel)
            .filter(|x| x.artifact.sha256 == desc.package_sha256)
            .map_or(0, |x| x.artifact.size);
        Some(BuildArtifact {
            channel,
            artifact: Artifact {
                sha256: desc.package_sha256,
                version: Version::parse(&desc.version)?,
                size,
            },
            required_launcher: Version::parse(
                m["manifest"]["required_base_version"]
                    .as_str()
                    .ok_or("missing base requirement")?,
            )?,
            runtime_sha256: runtime.sha256.clone(),
        })
    } else {
        None
    };
    Ok(Some(Prior {
        signed,
        cipher,
        base,
        build,
        installed: plan::Installed {
            launcher: Some(launcher),
            runtime: Some(runtime),
            build: old,
        },
    }))
}

/// Supplied only by the authenticated one-use setup_redeem reply. The parent
/// grant already identifies the Build label, version, catalog and outer EXE.
#[derive(Clone, Debug, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields, rename_all="camelCase")]
pub struct BuildSignBinding {
    pub channel: String,
    pub package_sha256: String,
    pub descriptor_sha256: String,
}
impl BuildSignBinding {
    pub fn valid(&self) -> bool {
        matches!(self.channel.as_str(), "PROD" | "TEST")
            && [&self.package_sha256, &self.descriptor_sha256].iter().all(|h|
                h.len()==64 && h.bytes().all(|c|c.is_ascii_digit() || matches!(c,b'a'..=b'f')))
    }
}
fn distribution(v:&VerifiedDescriptor) -> R<String> {
    let d:Value=serde_json::from_slice(&v.raw)?;
    Ok(d["channel"].as_str().ok_or("Missing distribution")?.to_owned())
}

pub struct Selection {
    root: PathBuf,
    prior: Option<Prior>,
    catalog: Verified,
    channel: Option<Channel>,
    roles: Vec<Role>,
    key: String,
    protect: bool,
}
impl Verified {
    pub fn select(self, root: &Path, grant: Option<&Grant>, now: u64) -> R<Selection> {
        self.select_with(root, grant, now, KEY, true)
    }
    pub fn select_bound(self, root:&Path, grant:Option<&Grant>, now:u64,
        binding:Option<&BuildSignBinding>) -> R<Selection> {
        self.select_with_binding(root,grant,now,KEY,true,binding)
    }
    // Historical public Stable route retained for old fixture coverage only.
    #[cfg(test)]
    fn select_stable_with(self,root:&Path,stable_allowed:bool,key:&str,protect:bool)->R<Selection>{
        let prior=previous(root,&self,key,protect)?;
        if !stable_allowed{return Err(fail("Public Stable is unavailable. Choose Global or return to Launcher."))}
        let empty=plan::Installed::default();
        let local=prior.as_ref().map_or(&empty,|p|&p.installed);
        let roles=plan::plan_public_stable(local,&self.catalog,prior.is_none())?;
        if roles.is_empty() && prior.as_ref().is_none_or(|p|self.descriptors.get(&Channel::Stable).is_none_or(|t|p.signed.desc!=t.desc)){
            return Err(fail("Stable descriptor mismatch"))
        }
        let channel=Some(Channel::Stable);
        Ok(Selection{root:root.to_owned(),prior,catalog:self,channel,roles,key:key.to_owned(),protect})
    }
    pub(super) fn select_with(
        self,
        root: &Path,
        grant: Option<&Grant>,
        now: u64,
        key: &str,
        protect: bool,
    ) -> R<Selection> {
        self.select_with_binding(root,grant,now,key,protect,None)
    }
    #[cfg(test)]
    pub(super) fn matrix_selection(self,root:&Path,grant:Option<&Grant>,key:&str,binding:Option<&BuildSignBinding>)->R<Selection>{
        self.select_with_binding(root,grant,1,key,false,binding)
    }
    fn select_with_binding(self, root:&Path, grant:Option<&Grant>, now:u64,
        key:&str, protect:bool, binding:Option<&BuildSignBinding>) -> R<Selection> {
        let prior = previous(root, &self, key, protect)?;
        let channel = grant.and_then(|g| if g.intent.channel==Channel::Global {
            prior.as_ref()?.installed.build.as_ref().map(|b|b.channel)
        } else { Some(g.intent.channel) });
        let target = match channel {
            Some(c)=> self.descriptors.get(&c).ok_or("Missing signed Build")?,
            None=> &self.global,
        };
        if target.desc.schema == 2 {
            let proof=binding.ok_or("Build Sign v2 requires a bound Container grant")?;
            let g=grant.ok_or("Missing grant")?;
            if !proof.valid() || proof.channel!=distribution(target)?
                || proof.package_sha256!=target.desc.package_sha256
                || proof.descriptor_sha256!=sha(&target.raw)
                || g.intent.channel!=Channel::parse(&target.desc.channel)?
                || g.binding.session==0 || g.binding.account.is_empty() {
                return Err(fail("Build Sign v2 grant mismatch"));
            }
        } else if protect && target.desc.kind=="build" && target.desc.channel!="CBTTEST" {
            return Err(fail("New Build installations require Build Sign v2"));
        } else if binding.is_some(){
            return Err(fail("Unexpected Build Sign binding for legacy identity"));
        }
        if let Some(old)=prior.as_ref().filter(|p|p.signed.desc.schema==2) {
            if target.desc.schema!=2 || distribution(&old.signed)?!=distribution(target)? {
                return Err(fail("Build Sign downgrade or distribution change refused"));
            }
        }
        let empty = plan::Installed::default();
        let local = prior.as_ref().map_or(&empty, |x| &x.installed);
        let roles = match plan::plan(local, &self.catalog, grant, &self.digest, now)? {
            Action::Current => {
                let old = prior.as_ref().ok_or("Missing installed identity")?;
                let target = match grant {
                    None if local.build.is_none()=>&self.global,
                    Some(g) if g.intent.channel==Channel::Global=>match &local.build {Some(b)=>self.descriptors.get(&b.channel).ok_or("Existing Build descriptor unavailable")?,None=>&self.global},
                    Some(g)=>self.descriptors.get(&g.intent.channel).ok_or("Unknown update channel")?,
                    None=>return Err(fail("Missing Build update authorization")),
                };
                if old.signed.desc != target.desc {
                    return Err(fail(
                        "Current Build has a different signed receipt. Review release metadata.",
                    ));
                }
                vec![]
            }
            Action::ReturnToLauncher => {
                return Err(fail("Open Launcher and select a Build first."))
            }
            Action::InstallGlobal(r) | Action::Update(r) => r,
        };

        if let (Some(g), Some(old)) = (grant, &local.build) {
            if g.intent.channel!=Channel::Global && old.artifact.version > g.intent.version {
                return Err(fail("Build downgrade refused across channels"));
            }
        }
        Ok(Selection {
            root: root.to_owned(),
            prior,
            catalog: self,
            channel,
            roles,
            key: key.to_owned(),
            protect,
        })
    }
}
impl Selection {
    #[cfg(test)]
    pub(super) fn fixture_roles(&mut self, roles: Vec<Role>){ assert!(!self.protect); self.roles=roles; }
    pub fn roles(&self) -> &[Role] {
        &self.roles
    }
    pub fn fresh(&self) -> bool {
        self.prior.is_none()
    }
    pub fn digest(&self) -> &str {
        &self.catalog.digest
    }
    pub fn channel(&self) -> &str {
        &self.target().desc.channel
    }
    pub fn global_version(&self)->&str { &self.catalog.global.desc.version }
    pub fn prior_global_version(&self)->Option<String>{self.prior.as_ref().and_then(|p|p.installed.launcher.as_ref()).map(|a|{let [w,x,y,z]=a.version.0;format!("{w}.{x}.{y}.{z}")})}
    pub fn version(&self) -> &str {
        &self.target().desc.version
    }
    fn target(&self) -> &VerifiedDescriptor {
        self.channel
            .map_or(&self.catalog.global, |ch| &self.catalog.descriptors[&ch])
    }
    fn package(&self, r: Role) -> &Package {
        let b = &self.catalog.body;
        match r {
            Role::Launcher => &b.launcher,
            Role::Runtime => &b.runtime,
            Role::Build => {
                &b.builds
                    .iter()
                    .find(|p| p.package.channel == self.channel())
                    .expect("validated channel")
                    .package
            }
        }
    }
    pub fn packages(&self) -> impl Iterator<Item = &Package> {
        self.roles.iter().map(|&r| self.package(r))
    }
    pub fn obtain(
        &self,
        dir: &Path,
        mut fetch: impl FnMut(&Package, &Path, u64, u64) -> R<()>,
        mut progress: impl FnMut(u64, u64),
    ) -> R<()> {
        no_links(dir)?;
        let total = self.packages().map(|p| p.size_bytes).sum::<u64>();
        let mut done = 0;
        for p in self.packages() {
            let f = p.path(dir);
            no_links(&f)?;
            if f.try_exists()? && !matches_pin(&f, p)? {
                return Err(fail("Unexpected cached archive. Preserve it and review the cache before retrying."));
            }
            if !f.try_exists()? {
                fetch(p, &f, done, total)?;
                if !matches_pin(&f, p)? {
                    return Err(fail("download verification failed"));
                }
            }
            done += p.size_bytes;
            progress(done, total);
        }
        Ok(())
    }

    fn recheck(&self) -> R<()> {
        if let Some(old) = &self.prior {
            if bounded(&self.root.join(w::BUILD_FILE), 65536)? != old.cipher {
                return Err(fail("sealed predecessor changed"));
            }
            checked(
                &self.root,
                &old.signed.as_signed(),
                &self.key,
                true,
                self.protect,
                false,
            )?;
        } else if exists(&self.root)? && fs::read_dir(&self.root)?.next().is_some() {
            return Err(fail("install target changed"));
        }
        Ok(())
    }
    pub fn preflight(&self, dir: &Path) -> R<Prepared<'_>> {
        if self.roles.is_empty() {
            return Err(fail("Already current"));
        }
        self.recheck()?;
        let mut map = BTreeMap::new();
        let fp = &self.catalog.body.runtime_fingerprint;
        for &role in &self.roles {
            let p = self.package(role);
            map.insert(role, split::dynamic_role(&p.path(dir), p, fp, None)?);
        }
        if let Some(old) = &self.prior {
            for role in [Role::Launcher, Role::Runtime] {
                map.entry(role).or_insert_with(|| {
                    old.base
                        .iter()
                        .filter(|x| is_runtime(&x.path) == (role == Role::Runtime))
                        .cloned()
                        .collect()
                });
            }
            if self.channel.is_some() {
                map.entry(Role::Build).or_insert_with(|| old.build.clone());
            }
        }
        let mut base_entries = map[&Role::Launcher].clone();
        base_entries.extend_from_slice(&map[&Role::Runtime]);
        let product = map.get(&Role::Build).map_or(&[][..], Vec::as_slice);
        split::check_layout(&base_entries, product, fp)?;
        let global = &self.catalog.global;
        let id = &global.desc.package_sha256;
        let launch = &self.catalog.body.launcher.version;
        let base = global_receipt(id, launch, base_entries)?;
        d::verify_descriptor(&global.raw, &global.sig, &self.key, &base, None)?;
        // required_launcher in the archive is a minimum. The sealed receipt
        // instead records the exact Launcher selected by the Global descriptor.
        let build=self.channel.map(|_|{
 let p=self.package(Role::Build);
 json!({"schema":1,"channel":p.channel,"archive_sha256":p.sha256,"base_archive_sha256":id,
 "manifest":{"schema_version":1,"package_kind":"shadowplay","product":"ShadowPlay NEXT","channel":p.channel,"release":p.version,
 "required_base_version":launch,"runtime_fingerprint":fp,"entries":product}})
 });
        let target = self.target();
        d::verify_dynamic(&target.raw, &target.sig, &self.key, &base, build.as_ref())?;
        Ok(Prepared {
            selection: self,
            dir: dir.to_owned(),
            base: serde_json::to_vec(&base)?,
            build: build.map(|v| serde_json::to_vec(&v)).transpose()?,
            map,
        })
    }
}
fn matches_pin(f: &Path, p: &Package) -> R<bool> {
    no_links(f)?;
    let meta = fs::metadata(f)?;
    if !meta.is_file() {
        return Err(fail("invalid retry cache file"));
    }
    Ok(meta.len() == p.size_bytes && crate::digest_file(f)? == p.sha256)
}
pub struct Prepared<'a> {
    selection: &'a Selection,
    dir: PathBuf,
    base: Vec<u8>,
    build: Option<Vec<u8>>,
    map: BTreeMap<Role, Vec<Entry>>,
}
fn write(path: &Path, data: &[u8]) -> R<()> {
    no_links(path)?;
    let mut f = OpenOptions::new()
        .create_new(true)
        .write(true)
        .share_mode(0)
        .open(path)?;
    f.write_all(data)?;
    f.sync_all()?;
    drop(f);
    if bounded(path, MAX)? != data {
        return Err(fail("receipt readback mismatch"));
    }
    Ok(())
}
impl Prepared<'_> {
    fn stage(&self, stage: &Path, full: bool) -> R<()> {
        let s = self.selection;
        let c = &s.catalog;
        no_links(stage)?;
        fs::create_dir(stage)?;
        for (&r, entries) in &self.map {
            if s.roles.contains(&r) {
                let p = s.package(r);
                split::dynamic_role(
                    &p.path(&self.dir),
                    p,
                    &c.body.runtime_fingerprint,
                    Some(stage),
                )?;
            } else if full {
                // Never link a rollback image into its successor.
                for e in entries {
                    let rel = norm(&e.path)?;
                    let dst = stage.join(&rel);
                    let src = s.root.join(&rel);
                    no_links(&src)?;
                    no_links(&dst)?;
                    fs::create_dir_all(dst.parent().ok_or("file parent missing")?)?;
                    let mut from = OpenOptions::new().read(true).share_mode(1).open(src)?;
                    let mut to = OpenOptions::new()
                        .write(true)
                        .create_new(true)
                        .share_mode(0)
                        .open(dst)?;
                    if io::copy(&mut from, &mut to)? != e.size {
                        return Err(fail("local file size changed"));
                    }
                    to.sync_all()?;
                }
            } else {
                continue;
            }
            for e in entries {
                if !file_matches(stage, e)? {
                    return Err(fail("staging readback failed"));
                }
            }
        }
        if full {
            write(&stage.join(OWNER), OWNER_BYTES)?;
        }
        let g=&c.global;
        let proof=serde_json::to_vec(&json!({"schema":1,"descriptor_b64":B64.encode(&g.raw),"signature_b64":B64.encode(&g.sig)}))?;
        if s.protect{w::write_protected_named(stage,&s.root,w::GLOBAL_PROOF,&proof)?}
        else{#[cfg(test)]w::write_fixture_named(stage,w::GLOBAL_PROOF,&proof)?;#[cfg(not(test))]return Err(fail("test staging disabled"));}
        write(&stage.join(BASE), &self.base)?;
        // Catalog signature, role pins, receipt and actual bytes have been verified.
        // This record is excluded from release manifests and never read by selection.
        write(&stage.join(DISPLAY), &runtime_display(&c.body.runtime)?)?;
        if let Some(bytes) = &self.build {
            write(&stage.join(BUILD), bytes)?;
        }
        Ok(())
    }
    /// Only fixture builds can commit without durable Windows registration.
    #[cfg(test)]
    pub fn commit(
        &self, idle: impl FnMut() -> R<()>, verify: impl FnOnce(&Path) -> R<()>,
    ) -> R<PathBuf> {
        if self.selection.protect { return Err(fail("Fixture cannot modify protected installation")); }
        self.commit_registered(&mut recovery::Fixture(idle), verify)
    }

    pub fn commit_registered(
        &self, registration:&mut impl recovery::Registration,
        verify:impl FnOnce(&Path)->R<()>,
    )->R<PathBuf>{
        self.commit_inner(registration,None,verify)
    }
    // Only the specialized live registration adapter may supply the verified
    // original pending snapshot. Never bypass normal recovery automatically
    // based on a path, file existence, version string or error text.
    pub fn commit_replacement_registered(
        &self, registration:&mut impl recovery::Registration,
        proof:&recovery::PendingCommittedProof,
        verify:impl FnOnce(&Path)->R<()>,
    )->R<PathBuf>{
        self.commit_inner(registration,Some(proof),verify)
    }
    fn commit_inner(
        &self, registration:&mut impl recovery::Registration,
        replacement:Option<&recovery::PendingCommittedProof>,
        verify:impl FnOnce(&Path)->R<()>,
    )->R<PathBuf>{
        let s=self.selection;
        let root=&s.root;
        let parent=root.parent().ok_or("missing install parent")?;
        no_links(root)?;
        if s.protect {
            w::production_root(root)?;
            w::protected(parent,false)?;
            w::protected(parent.parent().ok_or("missing Program Files")?,false)?;
        }
        if replacement.is_none(){recovery::clean(parent)?;}
        s.recheck()?;
        let existed=exists(root)?;
        let full=s.roles.contains(&Role::Launcher);
        let runtime=s.roles.contains(&Role::Runtime);
        let build=s.roles.contains(&Role::Build);
        if s.fresh() && (!full || !runtime || build || s.channel.is_some()) {
            return Err(fail("Fresh installation requires Global Launcher and Runtime only"));
        }
        let prior=s.prior.as_ref().map(|p| evidence::Evidence::capture(
            root,root,&p.signed.as_signed(),&p.cipher,&s.key,s.protect,false,
        )).transpose()?;
        let tx=crate::unique(parent,"rc107")?;
        if s.protect {w::protected(&tx,false)?}
        let stage=tx.join("image");
        self.stage(&stage,full)?;
        if !full {
            let backup=tx.join("previous-image");
            fs::create_dir(&backup)?;
            if build && s.prior.as_ref().is_some_and(|p|!p.build.is_empty()) {
                fs::create_dir(backup.join("NEXT Container"))?;
            }
        }
        let new=s.target();
        let bytes=match new.desc.schema {
            1=>w::encode_for_root(root,&new.raw,&new.sig)?.1,
            2=>{
                if self.build.is_none() || new.desc.kind!="build" {
                    return Err(fail("Build Sign requires a verified Build receipt"));
                }
                #[cfg(not(test))]
                { w::build_sign_writer::prepare_v2(root,&new.raw,&new.sig)? }
                #[cfg(test)]
                { w::build_sign_writer::encode(root,&new.raw,&new.sig,&s.key)? }
            },
            _=>return Err(fail("Unknown identity schema")),
        };
        if s.protect {
            w::write_protected(&stage,root,&bytes)?;
        } else {
            #[cfg(test)] w::write_fixture(&stage,&bytes)?;
            #[cfg(not(test))] return Err(fail("Unprotected staging disabled"));
        }
        let target=evidence::Evidence::capture(
            &stage,root,&new.as_signed(),&bytes,&s.key,s.protect,true,
        )?;
        s.recheck()?;
        let journal=recovery::Journal {
            schema:107,root:w::final_root_identity(root)?,transaction:recovery::name(&tx)?,
            existed,full,runtime,build,prior,target,
            snapshot:match replacement{Some(proof)=>registration.replacement_snapshot(root,proof)?,None=>registration.snapshot(root,s.fresh())?},
        };
        match replacement {
            Some(proof)=>recovery::install_replacement(root,tx,&s.key,s.protect,journal,proof,registration,verify),
            None=>recovery::install(root,tx,&s.key,s.protect,journal,registration,verify),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        dynamic_catalog::{Feed, Pin, VERSION},
        dynamic_fixtures::make,
        unique,
    };
    use plan::{Binding, Intent, Role::*};
    const L: &str = "4.10.1001.2";
    const R1: &str = "4.10.1001.1";
    const N: &str = "4.10.1001.3";
    const B: &str = "4.10.1001.4";
    const NEW: &str = "4.10.1001.5";
    fn select(
        dir: &Path,
        key: &str,
        setup: &Pin,
        v2: &[u8],
        catalog: &[u8],
        build: Option<&str>,
    ) -> R<Selection> {
        let g = build.map(|v| Grant {
            expires: 120,
            binding: Binding {
                account: "fixture".into(),
                session: 1,
            },
            intent: Intent {
                version: Version::parse(v).unwrap(),
                channel: Channel::CbtTest,
                catalog_sha256: sha(catalog),
            },
            setup_sha256: setup.sha256.clone(),
        });
        Feed::parse(v2, &setup.sha256, setup.size_bytes, g.as_ref())?
            .verify_with(catalog, key)?
            .select_with(dir, g.as_ref(), 1, key, false)
    }
    fn setup() -> Pin {
        Pin {
            version: VERSION.into(),
            sha256: sha(b"fixture"),
            size_bytes: 7,
        }
    }
    fn commit(s: &Selection, dir: &Path) -> R<PathBuf> {
        s.preflight(dir)?.commit(|| Ok(()), |_| Ok(()))
    }
    #[test]
    fn partition_rename_never_replaces_destination() {
        let dir = crate::unique(&std::env::temp_dir(), "rc105-rename").unwrap();
        let from = dir.join("from");
        let to = dir.join("to");
        fs::write(&from, b"new").unwrap();
        fs::write(&to, b"prior").unwrap();
        assert!(rename_transaction(&from, &to).is_err());
        assert_eq!(fs::read(&from).unwrap(), b"new");
        assert_eq!(fs::read(&to).unwrap(), b"prior");
        fs::remove_file(&to).unwrap();
        rename_transaction(&from, &to).unwrap();
        assert!(!from.exists());
        assert_eq!(fs::read(&to).unwrap(), b"new");
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn rc100_order_restored_only_after_all_443_entries_match() {
        let receipt: Value =
            serde_json::from_slice(include_bytes!("../assets/split097/base-receipt.json")).unwrap();
        let profile: Value = serde_json::from_slice(split::EMBEDDED_PROFILE).unwrap();
        let fp = profile["runtime_fingerprint"].as_str().unwrap();
        let mut entries: Vec<Entry> =
            serde_json::from_value(receipt["manifest"]["entries"].clone()).unwrap();
        assert_eq!(entries.len(), 443);
        entries.sort_by(|a, b| a.path.cmp(&b.path));
        split::check_layout(&entries, &[], fp).unwrap();
        assert_ne!(json!(entries), receipt["manifest"]["entries"]);
        let assemble = |v| global_receipt(split::RC100_ID, R1, v);
        let assembled = assemble(entries.clone()).unwrap();
        assert_eq!(assembled, receipt);
        assert_eq!(
            sha(&serde_json::to_vec(&assembled["manifest"]).unwrap()),
            split::RC100_MANIFEST
        );
        for field in ["path", "size", "hash", "missing", "extra"] {
            let mut changed = entries.clone();
            match field {
                "path" => changed[0].path.push('x'),
                "size" => changed[0].size += 1,
                "hash" => changed[0].sha256 = "0".repeat(64),
                "missing" => {
                    changed.pop();
                }
                _ => changed.push(entries[0].clone()),
            }
            assert!(assemble(changed).is_err(), "{field}");
        }
    }

    #[test]
        fn direct_global_upgrade_without_build_ticket() {
        d::fixture_with_signer(|key,sign|{
            let lab=unique(&std::env::temp_dir(),"direct-global-e2e").unwrap();
            let root=lab.join("Product");let setup=setup();
            let first=unique(&lab,"first").unwrap();let(v1,c1,b1)=make(&first,sign,L,R1,B,vec![],setup.clone());
            commit(&select(&root,key,&setup,&v1,&c1,None).unwrap(),&first).unwrap();
            let newer=unique(&lab,"newer").unwrap();let(v2,c2,_)=make(&newer,sign,N,R1,B,vec![b1],setup.clone());
            let s=select(&root,key,&setup,&v2,&c2,None).unwrap();assert_eq!(s.roles(),[Launcher]);assert_eq!(s.channel(),"GLOBAL");
            commit(&s,&newer).unwrap();assert!(!root.join(BUILD).exists());
            assert!(select(&root,key,&setup,&v2,&c2,None).unwrap().roles().is_empty());
            commit(&select(&root,key,&setup,&v2,&c2,Some(B)).unwrap(),&newer).unwrap();
            assert!(select(&root,key,&setup,&v2,&c2,None).is_err());
        });
    }
    #[test]
fn global_ticket_updates_runtime_without_build_then_preserves_existing_build() {
        d::fixture_with_signer(|key, sign| {
            let lab=unique(&std::env::temp_dir(),"global-ticket-e2e").unwrap();
            let root=lab.join("Product"); let setup=setup();
            let choose=|v:&[u8],c:&[u8],version:&str| -> R<Selection> {
                let g=Grant{expires:120,binding:Binding{account:"fixture".into(),session:1},intent:Intent{channel:Channel::Global,version:Version::parse(version).unwrap(),catalog_sha256:sha(c)},setup_sha256:setup.sha256.clone()};
                Feed::parse(v,&setup.sha256,setup.size_bytes,Some(&g))?.verify_with(c,key)?.select_with(&root,Some(&g),1,key,false)
            };
            let first=unique(&lab,"first").unwrap();let(v1,c1,b1)=make(&first,sign,L,R1,B,vec![],setup.clone());
            assert!(choose(&v1,&c1,L).is_err());
            commit(&select(&root,key,&setup,&v1,&c1,None).unwrap(),&first).unwrap();
            let second=unique(&lab,"second").unwrap();let(v2,c2,b2)=make(&second,sign,L,N,B,vec![b1],setup.clone());
            let s=choose(&v2,&c2,L).unwrap();assert_eq!(s.roles(),[Runtime]);
            assert!(choose(&v2,&c2,N).is_err());
            commit(&s,&second).unwrap();assert!(!root.join(BUILD).exists());assert!(choose(&v2,&c2,L).unwrap().roles().is_empty());
            commit(&select(&root,key,&setup,&v2,&c2,Some(B)).unwrap(),&second).unwrap();
            let old=receipts(&root).unwrap().1.unwrap()["archive_sha256"].clone();
            let third=unique(&lab,"third").unwrap();let(v3,c3,_)=crate::dynamic_fixtures::make_with_minimum(&third,sign,N,N,B,vec![b2],setup.clone(),"CBTTEST","cbt_test",L);
            let s=choose(&v3,&c3,N).unwrap();assert_eq!(s.roles(),[Launcher]);
            fs::remove_file(s.package(Build).path(&third)).unwrap();
            fs::remove_file(s.package(Runtime).path(&third)).unwrap();
            commit(&s,&third).unwrap();assert_eq!(receipts(&root).unwrap().1.unwrap()["archive_sha256"],old);
            assert!(choose(&v3,&c3,N).unwrap().roles().is_empty());
        });
    }

    #[test]
    fn runtime_then_launcher_only_reuse_build_and_normalize_minimum() {
        d::fixture_with_signer(|key, sign| {
            let lab = unique(&std::env::temp_dir(), "dynamic-reuse").unwrap();
            let root = lab.join("Product");
            let setup = setup();
            let first = unique(&lab, "first").unwrap();
            let (v1, c1, b1) = make(&first, sign, L, R1, B, vec![], setup.clone());
            let choose = |v: &[u8], c: &[u8], build| select(&root, key, &setup, v, c, build);
            commit(&choose(&v1, &c1, None).unwrap(), &first).unwrap();
            commit(&choose(&v1, &c1, Some(B)).unwrap(), &first).unwrap();
            let build_hash = receipts(&root).unwrap().1.unwrap()["archive_sha256"].clone();
            let second = unique(&lab, "second").unwrap();
            let (v2, c2, b2) = make(&second, sign, L, N, B, vec![b1], setup.clone());
            let selection = choose(&v2, &c2, Some(B)).unwrap();
            assert_eq!(selection.roles(), [Runtime]);
            fs::remove_file(selection.package(Build).path(&second)).unwrap();
            fs::remove_file(selection.package(Launcher).path(&second)).unwrap();
            commit(&selection, &second).unwrap();

            let third = unique(&lab, "third").unwrap();
            let (v3, c3, _) = crate::dynamic_fixtures::make_with_minimum(
                &third,
                sign,
                N,
                N,
                B,
                vec![b2],
                setup.clone(),
                "CBTTEST",
                "cbt_test",
                L,
            );
            let selection = choose(&v3, &c3, Some(B)).unwrap();
            assert_eq!(selection.roles(), [Launcher]);
            assert_eq!(
                selection.package(Build).required_launcher.as_deref(),
                Some(L)
            );
            fs::remove_file(selection.package(Build).path(&third)).unwrap();
            fs::remove_file(selection.package(Runtime).path(&third)).unwrap();
            commit(&selection, &third).unwrap();
            let receipt = receipts(&root).unwrap().1.unwrap();
            assert_eq!(receipt["archive_sha256"], build_hash);
            assert_eq!(receipt["manifest"]["required_base_version"], N);
            assert!(choose(&v3, &c3, Some(B)).unwrap().roles().is_empty());
        });
    }

    #[test]
    fn signed_e2e_fresh_build_only_two_three_current_rollback_and_tamper() {
        d::fixture_with_signer(|key, sign| {
            let lab = unique(&std::env::temp_dir(), "dynamic-e2e").unwrap();
            let root = lab.join("Product");
            let first = unique(&lab, "initial").unwrap();
            let setup = setup();
            let (v, c, initial) = make(&first, sign, L, R1, L, vec![], setup.clone());
            let choose = |wanted| select(&root, key, &setup, &v, &c, wanted);
            assert!(choose(Some(L)).is_err());
            let s = choose(None).unwrap();
            assert_eq!(s.roles(), [Launcher, Runtime]);
            assert_eq!(s.channel(), "GLOBAL");
            commit(&s, &first).unwrap();
            assert!(!root.join(BUILD).exists());
            assert!(!root.join("NEXT Capture").exists());
            let public=choose(None).unwrap();
            assert_eq!(public.channel(),"GLOBAL");
            assert!(public.roles().is_empty());
            let s = choose(Some(L)).unwrap();
            assert_eq!(s.roles(), [Build]);
            let previous = fs::read(root.join(w::BUILD_FILE)).unwrap();
            let i = s.preflight(&first).unwrap();
            assert!(i
                .commit(|| Ok(()), |_| Err(fail("fixture postcheck failure")))
                .is_err());
            assert_eq!(fs::read(root.join(w::BUILD_FILE)).unwrap(), previous);
            assert!(!root.join(BUILD).exists());
            assert!(!root.join("NEXT Capture").exists());
            commit(&s, &first).unwrap();
            let s = choose(Some(L)).unwrap();
            assert!(s.roles().is_empty());
            s.obtain(
                &first,
                |_, _, _, _| panic!("no update must not download"),
                |_, _| {},
            )
            .unwrap();
            assert!(s.preflight(&first).is_err());
            let second = unique(&lab, "second").unwrap();
            let (v2, c2, base2) = make(&second, sign, L, N, B, vec![initial], setup.clone());
            let s = select(&root, key, &setup, &v2, &c2, Some(B)).unwrap();
            assert_eq!(s.roles(), [Runtime, Build]);
            let previous = fs::read(root.join(w::BUILD_FILE)).unwrap();
            assert!(s
                .preflight(&second)
                .unwrap()
                .commit(|| Ok(()), |_| Err(fail("inject selective failure")))
                .is_err());
            assert_eq!(fs::read(root.join(w::BUILD_FILE)).unwrap(), previous);
            commit(&s, &second).unwrap();
            assert!(select(&root, key, &setup, &v2, &c2, Some(B))
                .unwrap()
                .roles()
                .is_empty());
            let third = unique(&lab, "third").unwrap();
            let (v3, c3, _) = make(&third, sign, B, B, NEW, vec![base2.clone()], setup.clone());
            let s = select(&root, key, &setup, &v3, &c3, Some(NEW)).unwrap();
            assert_eq!(s.roles(), [Launcher, Runtime, Build]);
            let previous = fs::read(root.join(w::BUILD_FILE)).unwrap();
            assert!(s
                .preflight(&third)
                .unwrap()
                .commit(|| Ok(()), |_| Err(fail("inject full failure")))
                .is_err());
            assert_eq!(fs::read(root.join(w::BUILD_FILE)).unwrap(), previous);
            let bad = unique(&lab, "downgrade").unwrap();
            let (vb, cb, _) = make(&bad, sign, L, R1, NEW, vec![base2], setup.clone());
            assert!(select(&root, key, &setup, &vb, &cb, Some(NEW)).is_err());
            let tx = commit(&s, &third).unwrap();
            assert_eq!(
                fs::read(tx.join("previous-image").join(w::BUILD_FILE)).unwrap(),
                previous
            );
            assert!(select(&root, key, &setup, &v3, &c3, Some(NEW))
                .unwrap()
                .roles()
                .is_empty());
            fs::write(root.join("Launcher.exe"), b"untrusted").unwrap();
            assert!(select(&root, key, &setup, &v3, &c3, Some(NEW)).is_err());
        });
    }
    #[test]
    fn interrupted_download_keeps_verified_roles_and_rechecks_cached_content() {
        d::fixture_with_signer(|key, sign| {
            let lab = unique(&std::env::temp_dir(), "dynamic-retry").unwrap();
            let cache = unique(&lab, "cache").unwrap();
            let root = lab.join("Product");
            let setup = setup();
            let (v, c, _) = make(&lab, sign, L, R1, L, vec![], setup.clone());
            let s = select(&root, key, &setup, &v, &c, None).unwrap();
            let mut calls = Vec::new();
            assert!(s
                .obtain(
                    &cache,
                    |p, dest, _, _| {
                        calls.push(p.role.clone());
                        if p.role == "runtime" {
                            return Err(fail("fixture interruption"));
                        }
                        fs::copy(p.path(&lab), dest)?;
                        Ok(())
                    },
                    |_, _| {}
                )
                .is_err());
            assert_eq!(calls, ["launcher", "runtime"]);
            calls.clear();
            s.obtain(
                &cache,
                |p, dest, _, _| {
                    calls.push(p.role.clone());
                    fs::copy(p.path(&lab), dest)?;
                    Ok(())
                },
                |_, _| {},
            )
            .unwrap();
            assert_eq!(calls, ["runtime"]);
            calls.clear();
            let launcher = s.package(Launcher).path(&cache);
            let mut data = fs::read(&launcher).unwrap();
            data[12] ^= 1;
            fs::write(&launcher, &data).unwrap();
            assert!(s.preflight(&cache).is_err());
            // Existing corrupt files must be preserved. Only an explicit
            // resolution by the cache owner permits another download.
            let err=s.obtain(&cache,|_,_,_,_| panic!("cache overwrite"),|_,_|{}).unwrap_err();
            assert!(err.to_string().contains("Unexpected cached archive"));
            assert_eq!(fs::read(&launcher).unwrap(),data);
            fs::rename(&launcher,cache.join("held-for-review")).unwrap();
            assert!(!root.exists());
            s.obtain(
                &cache,
                |p, dest, _, _| {
                    calls.push(p.role.clone());
                    fs::copy(p.path(&lab), dest)?;
                    Ok(())
                },
                |_, _| {},
            )
            .unwrap();
            assert_eq!(calls, ["launcher"]);
            s.preflight(&cache).unwrap();
            assert!(!root.exists());
        });
    }

    #[test]
    fn public_stable_fresh_cannot_commit_without_container(){
        d::fixture_with_signer(|key,sign|{
            let lab=unique(&std::env::temp_dir(),"stable-public").unwrap();
            let root=lab.join("Product");
            let setup=setup();
            let(v,c,_)=crate::dynamic_fixtures::make_for(&lab,sign,L,R1,L,vec![],setup.clone(),"STABLE","stable");
            let select=||{
                let f=Feed::parse(&v,&setup.sha256,setup.size_bytes,None).unwrap();
                let verified=f.verify_with(&c,key).unwrap();
                f.ensure_public_stable(&verified).unwrap();
                verified.select_stable_with(&root,true,key,false).unwrap()
            };
            let first=select();
            assert_eq!(first.roles(),[Launcher,Runtime,Build]);
            assert!(commit(&first,&lab).is_err());
            assert!(!root.exists());
            fs::remove_dir_all(lab).unwrap();
        })
    }

    #[test]
    fn only_ticketed_channel_can_switch_across_all_five_tags() {
        d::fixture_with_signer(|key, sign| {
            let lab = unique(&std::env::temp_dir(), "five-channel").unwrap();
            let root = lab.join("Product");
            let setup = setup();
            for (i, (name, field)) in [
                ("CBTTEST", "cbt_test"),
                ("CBT1", "cbt1"),
                ("STABLE", "stable"),
                ("BETA", "beta"),
                ("OBT", "obt"),
            ]
            .into_iter()
            .enumerate()
            {
                let dir = unique(&lab, "channel").unwrap();
                let (v, c, _) = crate::dynamic_fixtures::make_for(
                    &dir,
                    sign,
                    L,
                    R1,
                    L,
                    vec![],
                    setup.clone(),
                    name,
                    field,
                );
                let select = |g: Option<&Grant>| {
                    Feed::parse(&v, &setup.sha256, setup.size_bytes, g)?
                        .verify_with(&c, key)?
                        .select_with(&root, g, 1, key, false)
                };
                if i == 0 {
                    commit(&select(None).unwrap(), &dir).unwrap();
                }
                if i==0 {
                    let public=select(None).unwrap();
                    assert_eq!(public.channel(),"GLOBAL");
                    assert!(public.roles().is_empty());
                }else{assert!(select(None).is_err())}
                let mut grant = Grant {
                    binding: Binding {
                        account: "test".into(),
                        session: 1,
                    },
                    expires: 120,
                    setup_sha256: setup.sha256.clone(),
                    intent: Intent {
                        channel: if i == 0 {
                            Channel::Cbt1
                        } else {
                            Channel::CbtTest
                        },
                        version: Version::parse(L).unwrap(),
                        catalog_sha256: sha(&c),
                    },
                };
                assert!(select(Some(&grant)).is_err());
                grant.intent.channel = Channel::parse(name).unwrap();
                let s = select(Some(&grant)).unwrap();
                assert_eq!(s.channel(), name);
                assert_eq!(s.roles(), [Build]);
                commit(&s, &dir).unwrap();
                assert_eq!(receipts(&root).unwrap().1.unwrap()["channel"], name);
                assert!(select(Some(&grant)).unwrap().roles().is_empty());
            }
        });
    }
}

#[cfg(test)]
#[path="p0_tests.rs"]
mod p0_tests;

#[cfg(test)]
#[path="r111_tests.rs"]
mod r111_tests;
