# Same-channel updater 079 — isolated candidate, launch interlock not shipped

## Filesystem transaction

This work is in V:\ShadowPlay-NEXT-Package-Validation\Same-Channel-Updater-079\Rust Installer.
Only component_package.rs and tests/component_package.rs are changed from the
078 source copy. The 078 delivered artifacts remain immutable. The actual
078 final lab Build receipt SHA-256 is
9DA27E91BCDE21AC7B0BD82C77CECDCAA2E0E017EEFEE5E5547899679EBEF632
for CBTTEST 4.10.1001.1 archive
5EC4D4B3CB9B9D3738724100CD58E484EFBD7DD40AD3129002E1B6944ABD394E.
A successor Setup must pin the exact predecessor receipt/hash/version in its
trusted profile; never take the predecessor from mutable installed metadata.

The update_existing_build_checked function requires: trusted distinct previous
and new archive identity, same channel, monotonic numeric version (explicitly
pinned same-version hotfix allowed), old receipt digest, compatible Global
base/version/runtime, complete old image/layout/file hashes, active exclusive
runtime interlock, and staged new complete image. It moves only the five Build
directories and the Build SPHelper file. Global core, Runtime, Launcher,
owner marker, Global receipt, and data outside the install root stay unchanged.
An unknown file under a managed partition blocks instead of getting erased.

Commit order: stage/verify new image; precheck; reverify old image; withdraw
old Build receipt to backup; move old Build to backup; promote staged Build;
verify installed image; postcheck; reverify all; write durable receipt-ready
journal; publish new receipt last. Rollback moves only recorded paths,
verifies full old image then restores old receipt. If interlock is lost or
rollback cannot verify, retain lock/journal/backup and no receipt (unless
already committed after fully verified). Automatic crash recovery is NOT
implemented; explicit verified recovery is necessary. Success retains old
backup and journal outside root.

## Required runtime interlock before surfacing update in pinned_online.rs

Do not enable the existing-Build branch just because the SCM service is
stopped. Current 078 has a Local\Duluka.ShadowPlay.Next.CaptureTransition.v1
mutex in NEXT Container/core/install.rs::capture_transition_lease used by
capture_owner.rs startup/idle retirement and Provisioner transition, but
Local namespace is session-specific, it does not cover all Launcher, SCM,
worker or direct entry points, and it does not hold for each runtime lifetime.
Receipt absence will lock ServiceGate::refresh but an existing timebound lease
can remain valid between polls. It cannot prove the required interlock.

Proposed shared Windows interlock uses a stable protected file (at company
Program Files parent, outside replaceable image root), with ACL/owner verified
and no reparse/hardlink alias; admin/LocalSystem create and control, LocalService
and user Product processes read only. Keep a separate protected durable
maintenance intent marker; runtime startup checks marker, opens shared read
handle (share-read only, no writes/delete) then rechecks marker while holding
handle. Each process holds a lease handle for its entire lifespan; elevated
Setup opens existing interlock file exclusively (read/write share NONE)
after all runtime handles released, holds through verification/transaction/
rollback, verifies same-object identity each callback. Windows file sharing
excludes other sessions and avoids Local mutex cross-session hole and user
named-object squatting. Marker blocks launch/new challenge/new Start
throughout quiesce before exclusive lock availability; both checks are
necessary (no racy marker-alone scheme).

Integration surface, required in a coordinated successor Global/Build release
before accepting it as an update predecessor:
1. Launcher.Cef/src/bootstrap.cpp::wWinMain before resolving/loading Product
   Launcher DLL, and launcher_main.cpp::NvLauncherCefMain, retain shared
   startup/process-lifetime lease; launcher_supervisor.cpp::StartBaseChain,
   StartEngineOverlayChain / async and StartIfMissing gate launch/respawn.
   launcher_setup_update.h::Begin should validate update plan then ask
   authenticated maintenance broker, avoid auto-exit until broker quiesces.
   launcher_supervisor.cpp::InstallerExit currently closes owned family;
   coordinate normal exit and never blindly kill an active Capture.
2. NEXT Container/core/service.rs::service_main before ServiceRuntime::start;
   runtime.rs::run / run_user and user_chain.rs::run before watchers/workers.
   ServiceGate::refresh/request/allowed and Permit::allowed must fail closed
   under maintenance before accepting new build challenge/proofs; old lease
   invalidation must not kill an active recording. Worker startup scheduler
   user_startup.ps1 and Provisioner core/install.rs start/stop/migration
   paths must also respect marker and exclusive updater lane.
3. NEXT Container/core/capture_owner.rs::spawn_if_authorized / watch and
   capture_gateway.rs mutating command admission; Capture controller/engine
   entry points directly executable from managed Product build must take
   same root-bound shared handle. Existing authenticated idle-stop:
   request_idle_exit checks Status=Ok, recordingState=Idle, activeJob null,
   then calls ShutdownIdle with runtimeId + expectedRevision. Preserve
   this identity/revision handshake (no broad process kill). While any job
   active or status unknown, refuse update before movement. Wait bounded
   for controller and owned children to really exit and for backend/user
   chain to stop cooperatively; require exact pinned Product path, PID and
   process creation time/identity, no other root or DEV process modifications.
4. An elevated named-pipe maintenance request limited to the verified
   installer/owner lane should stop new work, drain/idle-retire only known
   Product, stop exactly owned SCM service if required (verify LocalService,
   registered binary/own process PID, SCM state), and confirm old task and
   Product processes exited. If unknown/active/nonresponsive, remove the
   pre-mutation intent marker safely and refuse. Acquire exclusive file
   handle before transaction, revalidate actual ownership state and all ACL
   boundaries. Hold marker and lock through publish/rollback; leave them
   durable for crash recovery, no blind restart or clearing.
5. Add explicit lock protocol version to a trusted receipt/profile and
   require predecessor that implements all guard entry points. Existing
   078 lacks required interlock; pinned_online::target() still rejects
   existing Build. Do not enable upgrade for 078 or legacy image by merely
   adding the new updater code; migrate separately under verified safe
   quiescence or install a coordinated successor after owner approval.

Acceptance required: multi-session Launch vs updater race; scheduler/SCM
auto-start blocked; pre-existing active/unknown recording denies; idle
ShutdownIdle exact runtime/revision then child exit; only Product processes
quiesce, untouched DEV/other root; old receipt absent => no new lease;
tamper/no overwrite/live lock; controlled crash at each journal intent;
manual recovery verified; actual protected Windows Product install tests
with designated account, no private recording. No server/release changes
were performed by this work.


## Final validation (30 Dec ICT)
Executed cargo test --locked --offline -- --test-threads=2 in isolated V: source, with Cargo home, target and TEMP all on V:. Final exit 0, 38 passed, 0 failed, 11 ignored (live/actual cases deliberately not invoked). Component suite 20 passed, including four new same-channel tests; clean and first Build paths, locked Global files, rollback, no overwrite, trusted pin, wrong channel, downgrade, modified payload/Runtime, foreign data, active/unknown quiescence refusal and transient lost-interlock recovery retained. Source changed exactly two files (SHA-256 below):
Rust Installer\src\component_package.rs 07509276A3A9B33365E06E727C5A1008AAFE6CA734CCE97A4BDBACBCF9DBA8C9
Rust Installer\tests\component_package.rs 67A577E9B7F1EC4B1059FB4C20BCDB3929D89260D44F8779BE1E952DFB8F6AFB
One pre-existing bootstrap unused-import warning; no compile errors. Production pinned_online.rs, canonical source, 078 artifacts, SCM/services, Capture, user data, V2 and server unchanged.
