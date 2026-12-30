# NEXT Setup — consolidated CBTTEST delivery

Updated 2026-12-30 (ICT). Owner decisions from live discussion.

## Required deliverables (do not publish until verified)
- [x] NEXT Launcher Setup.exe — Global Launcher, shared account Container and Runtime only. Preserve existing Setup UI and one-file launch. No automatic CBT build installation.
- [x] NEXT Package Setup.exe — pins channel/release, base version and SHA-256/size independently; clean setup installs Launcher + chosen Package Build. Online obtains exact URLs from V2 after pins match. Offline full archive optional.
- [x] Package Launcher 7z — Launcher.exe, NEXT Launcher, Runtime CEF73/CEF128, core Container/User, Provisioner and startup script; GLOBAL.
- [x] Package Build CBTTEST 7z — exclusively Build modules (Capture, Graphics, Overlay, Adapter, Load Broker, SPHelper). No Launcher or Runtime duplicate.
- [x] Full Offline Package CBTTEST 7z — contains precisely the two above archives and index manifest; both constituent hashes remain pinned and validated. Offline installation is NOT offline entitlement.
- [x] V2 JSON: distinct launcher.update, channels.<channel>.update, channels.<channel>.full_package; per-channel version, SHA-256, size, installer metadata. Owner will upload three archives to Drive then insert direct URLs. Do not modify public feed or upload without direction.
- [x] Final delivery: exact locations, actual bytes/hash, tests and outstanding blockers; distinguish validation artifacts from release.

## Authorization
- CBT1 keeps application/approval workflow. CBTTEST invitation only: admin creates single-use link, atomically binds one Duluka Account to one invitation; other accounts, replay, revocation fail closed.
- Server stores acknowledgement only when account holder presses OK on actual Launcher congratulations card; no auto ACK on display or sign-in. Closing without OK means show again on next launch. Account + grant generation isolate acknowledgment across devices.
- All distributed Builds must require User entitlement irrespective of install method (online, offline, manual). Launcher preflight checks explicit channel access; actual NEXT Container service must also validate a signed, short-lived, nonce-bound server lease for installed Package Build before allowing Backend, Overlay, Capture or their control API. Global Launcher/Account remains accessible. Unknown/unconfigured channels deny. Developer fixtures are not production authority. No account bearer token to renderer/privileged process, no forced termination of active recording.
- Server signing is disabled in live configuration until owner explicitly deploys and provides verified release manifests/key provisioning. No public Drive file is a permission; merely possessing files never unlocks Build.

## Validated checkpoints, not release
- Global scoped install: 475 files in isolated transaction, verified Provisioner, no capture or overlay; rejected unauthorized legacy channel migration.
- v072 split old full image proof: 139 runtime + 1057 product, exact 1196-file reconstruction. Superseded by independent Launcher/Build partition.
- v075 Build-only validation: 719 files, 63,307,564 bytes, SHA256 5EC4D4B3CB9B9D3738724100CD58E484EFBD7DD40AD3129002E1B6944ABD394E; runtime fingerprint 2e08350c58a9bbb2786a656c7bd3636ee4e502168bec04db9d5b14efa697a62a. Product engine acceptance still separate; never promote test artifacts to real release by relabeling.
- CBT backend/website source merged narrowly and verified (15 files; 22 store tests, 29 HTTP/signed lease tests). CBTTEST public grant endpoints are GET /v1/cbttest/me, POST /v1/cbttest/redeem, POST /v1/cbttest/notification-shown, POST /v1/cbttest/build-lease. No deployment or actual DB changes.
- Desktop entitlement: Account 38/38, owner 12/12, UI/native tests, narrow source SHA merge. Native notification card 13 browser cases; legacy account flow baseline and candidate both hit pre-existing browser login fixture timeout.
- Component stage Release verified 719 Build files + 475 reused Global base files, including 139 Runtime files, no service or actual install changes. Combined clean transaction fixture work underway.
- Container runtime signed lease gate and CBT1 independent lease support are underway. Product release must fail closed for missing/untrusted pin, wrong Build, expired/replayed proof or revoked entitlement.

## Boundaries
Keep A: canonical sources, V: package validation, C: Build-DEV. Do not overwrite concurrent Astra Capture work, do not commit/push, restart live service, deploy backend/website, edit live V2 or modify existing Product/DEV without owner request. Do not use user session credentials for tests. Verify every final package with actual Rust reader, SHA inventory and Provisioner.

## 03:20 ICT integration checkpoint
- Container service/User production-default Release built with pinned CBTTEST P-256 public key, CBT1 separate pin unset, all unsupported channels denied. 5/5 gate + 39/39 Account tests passed. SHA: Container C9A9747BADFF8C823FBB6DA957AC61D72D0BDA8C6004D3157823434BC81F9EF5; User A0297FE438964479C7D5A08C5FECA785238956EF41A362A5183B24F325666FC7.
- Launcher pinned-Channel Setup selection Release DLL SHA 223E93A25D175C35C236E4F6C5A20D1E194CAA5EAF152085F91CC3583E09779C. Exact descriptor channel Global/CBTTEST/CBT1, size/hash/version and fresh entitlement checked; no generic fallback for CBT.
- Actual clean combined validation on original archived pair: 475 Global +719 Build, 1194 payload files, separate GLOBAL/CBTTEST receipts + owner, journal VERIFIED, Provisioner exit 0. First-build-into-Global 16 fixture regressions passed, no shared/runtime replacement; actual lab underway.
- Component source integrated into isolated Setup candidate, both clean and first-install paths; online pinned V2 resolves only correct version/digest/size URL, offline full wrapper verifies both nested archives. Actual preliminary package Setup direct EXE 7.46 MB verified full wrapper with SHA; final SFX build pending final base SHA.
- Canonical server CBT1/CBTTEST lease endpoints 45/45 HTTP, 10/10 migration tests, source SHA verified. Separate server keys and manifests; missing key is deny. Candidate CBTTEST signing key stored in private ACL-protected local server area not in repo or packages, no activation. 
- Final base inventory 443 files, 545,910,214 bytes; new Provisioner compiled and exact package check passed. Final compression to V:\ShadowPlay-NEXT-Package-Validation\CBTTEST-Consolidated-078 underway.
- Product recording remains a known separate Astra limitation (installed_manual is still exact DEV-only); package artifacts are installation/authorization release candidates, NOT certified recording-ready. Existing old product marker at this PC must not be silently overwritten. Initial CBTTEST install into verified GLOBAL base is supported; same-channel updates of an already installed Build are fail-closed pending safe quiesce/rollback.
- V2 exact template saved at V2-Package-Template.json; latest copy delivered in chat; populate real finalized checksums/sizes after compression. Owner uploads 3 archives himself. Launcher automatic update additionally needs the channel-pinned Setup Package EXE URL in installer.download_url; archives alone are not executable Setup.

## 03:27 ICT delivered files
All three 7z archives built and 7-Zip test passed, final exact Rust pair transaction additionally running in isolated V: lab. Both single-file Setup executable profiles and actual Full Offline nested SHA verification passed. Setup regression 29/29 (10 unit +16 component+3 image transaction). Two Setup executables, JSON and SHA256SUMS delivered as ZIP attachment; 3 large archives delivered as private verified Library links (chat attachment limit 20 MiB).

| File | Bytes | SHA-256 |
|---|---:|---|
| NEXT Package Launcher 4.10.1001.1 Global.7z | 159156909 | 8449D696892B188E15589F269E8E173DBEDF130AB3545EAFA8707E6441CABC51 |
| NEXT Package Build 4.10.1001.1 CBTTEST.7z | 63307564 | 5EC4D4B3CB9B9D3738724100CD58E484EFBD7DD40AD3129002E1B6944ABD394E |
| NEXT Package Full 4.10.1001.1 CBTTEST.7z | 222465075 | 789AA4004E6CB1D7316F09B3AB23245809C67C6F85935DABE17D90C3EAEA4C64 |
| NEXT Launcher Setup.exe | 2612736 | 791E305A31C93E3F24CFE3FE5FE9DF970B8D85D16831107864023B6A2E389DD8 |
| NEXT Package Setup.exe | 2650112 | 937E803A81F0EC31B2B9ADDA50A7625F61AAC60C2F340343079AFFA92DD2DE78 |

Output folder: V:\ShadowPlay-NEXT-Package-Validation\CBTTEST-Consolidated-078. V2.json has real SHA and sizes, empty URLs awaiting owner upload. For offline installer place Full Package with exact filename beside NEXT Package Setup.exe. Setup Launcher uses the immutable pinned Launcher archive version/hash resolved from V2. Setup Package uses immutable Launcher and CBTTEST archive pins; if a verified Global Launcher base already exists, only the Build archive is downloaded/staged and Runtime is reused; combined clean or offline install verifies both archives before promoting. Existing nonempty prior Build is not silently replaced. The source and build script \`tools/Build-Channel-Setups.ps1\` have been copied into canonical A: checkout with verified SHA; no commit or push.

## Final acceptance — 03:29 ICT
- Exact final archive pair Release test PASSED (115.54s): 443 Global payload + 719 CBTTEST payload files; every SHA verified, 139 Runtime files, separate GLOBAL and CBTTEST receipts, transaction VERIFIED; actual staged Provisioner verification accepted. No service startup/mutation, production install or account session test.
- Earlier actual in-place component test PASSED (71.21s): 719 files moved into verified Global lab without downloading/copying Runtime, all 477 existing base files held read-only and unchanged, separate Build receipt published last. This validated the first Global→CBTTEST install path; subsequent already-installed Build update is fail-closed pending quiesce/migration.
- All 5 finalized artifacts delivered privately: three 7z via owner-only Library links (chat attachment per-file limit), two Setup EXEs and exact V2.json/SHA256SUMS.txt via ZIP and separate attachments. Real local output: V:\ShadowPlay-NEXT-Package-Validation\CBTTEST-Consolidated-078.
- Source persisted A: with baseline-hash/backup checks. AgentHub handoff same document; no commits, pushes or deployment. User will upload archives to Drive and edit V2. Keep live feed off pending source deployment, CBTTEST lease signer activation, and actual Product Capture acceptance. Public Drive files are not login rights.
- Exact service/lease and invite/ACK behavior passed isolated fixture, not live server. CBT1 signer separate/unconfigured in this CBTTEST release; other unknown channels deny by default.
