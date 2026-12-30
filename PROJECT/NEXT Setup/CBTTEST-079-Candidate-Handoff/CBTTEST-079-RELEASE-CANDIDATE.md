# ShadowPlay NEXT 4.10.1001.1 CBTTEST — candidate 079

**Private candidate, packaging verified, NOT a production release.** 078 remains unchanged and must not be used as the 079 release source. The current candidate has no live signed entitlement or actual authorized Product recording acceptance. No Google Drive upload, V2 publication, account grant, service activation, or canonical source mutation was performed by this reroll.

## Files for the owner

Actual output folder: `V:\ShadowPlay-NEXT-Package-Validation\CBTTEST-Reroll-Pipeline-079\final-079\output`.

| File | Exact bytes | SHA-256 |
|---|---:|---|
| NEXT Package Launcher 4.10.1001.1 Global.7z | 158530881 | A3879218917984FAD9293C22C8AEBCD141A86710476CD25A2C4B4A5A98DE7E7C |
| NEXT Package Build 4.10.1001.1 CBTTEST.7z | 68460884 | 5FBB915758B1522E7D19825567E57D92E7C85EDD816051D536D36F6E6A787A79 |
| NEXT Package Full 4.10.1001.1 CBTTEST.7z | 226992365 | 4CA5EF2A5949C8AF926BB047DC0FE13889052B8DCD05EAEAA30D6B4E7EF399C3 |
| NEXT Launcher Setup.exe | 2613248 | 57D47D23498012FA09CB27C9423B5291120A08E8BE6CC525184B32F0BA75D7FF |
| NEXT Package Setup.exe | 2650624 | BD9B9EF02A1703EC3C5438B36588D309307EDF3090A91A3DD427A2D45FAC7CC7 |
| NEXT Setup EXEs and V2.zip | 4742236 | 81C2F0E88BC49F799016C3F77A645D7E56326F81893338DA52C0D2E509FC1A7D |
| V2.json | 4418 | 5108831CDA51AFBA0B62B7DFC1FE2EEC45D1F820AF18136FC0AAC1DF495109A2 |
| SHA256SUMS.txt | 688 | B2A305D9C8B4355F55696DE6CBD7A2856B6A61A29E29FE561E61E606C703F461 |
| cbttest-release-manifest.json | 128 | 468608C029797FAAB1E867102E946D96A9897E419F7B540F025A2DFDA0118E08 |
## Verified package boundary

- Exact 078 predecessor 443 Global + 719 Build payload files, 139 Runtime files, original SHA inventory and Full nested 7z pinned bytes authenticated before any work.
- Nine explicitly authorized replacements, 3 Global / 6 Build: Container, Container User, repinned Provisioner; NEXT Capture controller, hardened Manual and Worker aliases, read-only CLI, Product Backend/Helper. Every replacement measured twice; all other files remained byte-identical, no added/deleted payload paths. Both CEF Runtime variants retained and runtime fingerprint unchanged: `2e08350c58a9bbb2786a656c7bd3636ee4e502168bec04db9d5b14efa697a62a`.
- 7-Zip integrity test passed each new 7z. Full Offline contains exact current Launcher and Build archives; Package Setup tested real nested SHA/size pins. Both final single-file Setup EXEs passed embedded release-profile verification.
- Actual Rust Release combined-clean transaction passed in **109.92 seconds**, 443 Global + 719 Build, 1,162 payload files; every SHA verified, separate GLOBAL/CBTTEST receipts, actual staged Provisioner --verify-package accepted. No live SCM or service mutation. Final `plan.json` states `REROLL_VALIDATED_PRIVATE_CANDIDATE`, `release_allowed=false`.
- Product core candidate test handoff reported Controller 42/42, signed lease + worker admission 6/6, gateway and worker permit tests; executable denial checks, no recording or output created. Provisioner pin validation and tampering tests 6/6. Product Settings agent final Backend 4/4, Helper 4/4, native Product settings fixture 3/3 and transformed JS syntax pass. These are isolated verification, not actual Product recording acceptance.
- Same-channel updater candidate 38 unit/regression tests; already-installed Product replacement remains fail-closed without verified runtime quiescence/interlock. Do not treat this as a tested live in-place upgrade of an already installed Build.

## V2 and release authorization

`V2.json` has correct new SHA/size and all five online download URLs intentionally empty. When the owner is ready to upload, use the files from the exact 079 folder above. Fill matching direct download descriptors independently:

- `launcher.update.download_url` — Global 7z.
- `launcher.installer.download_url` — Launcher Setup EXE if distributing online.
- `channels.cbt_test.update.download_url` — Build-only CBTTEST 7z.
- `channels.cbt_test.full_package.download_url` — Full Offline 7z.
- `channels.cbt_test.installer.download_url` — CBTTEST Package Setup EXE (needed by Launcher-triggered update).

There is no account entitlement from possessing a public/offline archive. Signed release lease manifest proposal `cbttest-release-manifest.json` pins the exact new Build SHA, not 078. Server signing remains separately controlled; authorized Product runtime lease / recording acceptance must pass before actual release. Full Offline setup expects its exact filename beside the Package Setup EXE, or the installer-supported explicit full-package argument. V2 file formatting is compact JSON; editor format command is safe for readability, but the recorded file SHA applies to the exact delivered bytes only.

## Evidence paths

- Reproducible pipeline: `V:\ShadowPlay-NEXT-Package-Validation\CBTTEST-Reroll-Pipeline-079\Reroll-CBTTEST079.ps1`.
- Exact 9 replacement mapping and SHA values: `V:\ShadowPlay-NEXT-Package-Validation\CBTTEST-Reroll-Pipeline-079\verified-changes-079.json`.
- Final transaction proof and logs: `..\plan.json`, `..\logs\rust-pair.log`, `..\logs\pack-*.log.test`; separate verified install lab `..\Final-Combined-Lab`.
- No prior archive overwritten; no upload or release performed.
