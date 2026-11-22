# Main Release Gate 05 — 22 November 2026

GLM1 Identity, GLM2 Capture and GLM3 CEF Work Orders have been relayed by the user. Main continued independent release hardening.

## New guards
- Scripts/ansel-stage-transaction.ps1 checks prior ansel-* backup journals for this same Runtime root before any Stage. Incomplete or malformed journals block a new release. Completed or explicitly verified manual restorations do not block. No automatic recovery.
- Scripts/ansel-release-attestation.ps1 now uses schema v2 and hashes five release-tool files: build-ansel.ps1, ansel-stage-transaction.ps1, ansel-release-attestation.ps1, ansel-stage-recovery.ps1, tests/ansel-package-rehearsal.ps1. Dirty worktree tooling edits invalidate proof despite unchanged Git HEAD.
- Scripts/build-ansel.ps1 creates v2 proof and verifies release-tool SHA during read-only verification and authorized staging; 13-case attestation tests run as part of the main build.

## Actual verification on AORUS-DESKTOP
- Stage transaction tests: 11/11 groups PASS (exit 0).
- Attestation tests: 13/13 cases PASS (exit 0).
- Actual 23-item release manifest, 9 changed items: sandbox install, backups, rollback and interrupted-stage recovery PASS; Production hashes unchanged.
- Fresh attestation:
  build_test/AnselStageRehearsal/20261122-041444-cece3875/manifest-attestation.json
  schemaVersion 2, 23 package files, 5 release-tool hashes.
- Independent read-only PlanStage + IncludeHost + VerifyAttestation: PASS RELEASE_ATTESTATION_FRESH_AND_IDENTICAL files=23 changed=9; exit 0.
- A fresh proof is required for any future maintenance release. A hash-bound local attestation is not a signed artifact and is not authorization to deploy.

## Remaining
- CrossIntegrity active Native/Host source drift, no approved Catalog SHA identity pins, and no real-game Overlay or NVENC live acceptance.
- No Production deployment/restart, game injection, screen/audio recording, commit, push or live server changes by Main. Await GLM handoffs for reconciliation.
