# Main / GLM1-2-3 reconciliation — 2026-11-22

## Inputs
User-relayed read-only reports: WO-SPN-IDENTITY-03, WO-SPN-CAPTURE-03, WO-SPN-CEF-03. Findings below distinguish GLM reports from what Main independently checked. Production was not restarted, injected, recorded or staged in this work.

## Independent checks
- Product-owned process count: 0.
- Source-vs-active CrossIntegrity hash audit: 4/11 MATCH, 7 DRIFT (Ansel x64, Hook x64 and x86, Host EXE/DLL x64 and x86). The checked NodeAPI index and three critical shims MATCH.
- Launcher CEF offline UI tests: 19/19 PASS.
- Main updated GameFilter UI to accept disconnected error code from both code and codeText envelopes and added a code-only regression scenario. GameFilterUi test PASS and complete NodeAPI suite 563/563 PASS, exit 0.
- Module Integrity test 14/14 PASS after refreshing exactly one GameFilter asset hash using the repository generator. Source GameFilter JS and its Module Manifest are now intentionally newer than installed Runtime.
- Found release dependency omission: previous Ansel stage package included GameFilter JS but not its pinned SHA Module Manifest. Main added the manifest as a required package member and added a static dependency regression test.
- Fresh complete package: 23 entries / 9 changed: seven Native/Host assets plus GameFilter JS and Module Manifest. Test-owned install, rollback, interrupted manual recovery and unchanged Production SHA all PASS (Exit 0). Fresh attestation: build_test/AnselStageRehearsal/20261122-035306-c0a75bf1/manifest-attestation.json.

## GLM1 identity
- Ontology catalog v1.2.9 has 23 entries, all SHA256 lists empty (0/23 pinned). The current fail-closed auto-attachment gate requires SHA256 identity AND a single supported renderer. Nine entries have a single recognized renderer; no game is currently attachment-approved on catalog evidence.
- GLM1 reported the publisher intentionally permits name-only candidate discovery but has no approved identity pin data. The correct response is verified source provenance and explicit discovery-vs-attach approval, NOT a bypass or forced game injection.

## GLM2 capture
- NodeAPI Record/Enable is desired-state, not proof of a saved video. Worker start and saved evidence have separate real-frame and media acceptance requirements.
- Main checked CaptureControlEnvironment.cs and NvContainer.cs: one Container policy sends NV_CAPTURE_CONTAINER_RECORD_COMMANDS=1 to Worker and NV_CAPTURE_DESIRED_BRIDGE=1 to NodeAPI when enabled and approved. A standalone process default of bridge OFF is not proof of Production bridge OFF. Current worker recordCommandMode remains unavailable while Product Runtime is stopped.
- Selection of a different monitor is deferred until engine rebuild; GLM2 cited a source comment on Desktop Duplication E_INVALIDARG, but Main did not reproduce a fresh GPU failure. Live NVENC/audio and full desktop capture remain unverified.

## GLM3 CEF/visibility
- Power ON intentionally ensures backend readiness; it does not call show. Explicit LAUNCHER_OPEN_OVERLAY calls SendOpenOverlay and POST /show. GLM3 reported the 23:10:37 power toggle ended hidden with no later show. This is consistent with the code and is not alone proof of crash.
- On game focus, desktop ShowWindow is not the in-game hook composition path; Live Game Overlay is still unverified, and CrossIntegrity remains stale.
- GLM3 identified code vs codeText mismatch, now fixed in Source and regression-tested by Main.
- Do not implement automatic show on Power ON until its UX semantics are decided; existing Open Overlay action is available.

## Next scoped work for user-relayed GLM
- GLM1 WO-SPN-IDENTITY-04: private Ontology publisher repo only; prototype explicit attachment-eligibility and verifiable identity provenance metadata with offline tests, without pinning unverified game binaries, publishing, pushing or changing Production.
- GLM2 WO-SPN-CAPTURE-04: Capture-owned Source/Tests only; make pending engine rebuild after display-select unmistakable in the API/UI contract. Analyze DXGI E_INVALIDARG using source/logs and topology metadata only; no live frames, audio, NVENC session or deployment.
- GLM3 WO-SPN-CEF-04: Launcher UI and test proposal only; clarify enabled/presenter-hidden/Open Overlay distinction and log the first explicit user show intent. Preserve native power and show semantics; no auto-show, no Launcher/OSC runtime restart, no Main release-tool changes.

## Safety
All four repositories retain their own Git HEAD and dirty state; Main has not pushed/committed/deployed. A local attestation is a hash-bound rehearsal, NOT permission for actual Stage. Real-game hook and recording acceptance require separately authorized bounded testing.
