# P3+P4 post-landing test-update proposal (task 000020) — PROPOSAL ONLY, not applied

Landing P3 and/or P4 changes the pre-landing invariants several existing suites
deliberately pin. Main approves landing FIRST; these edits are made in the SAME
change on AORUS (or by the owner of the landing task), never before.

## 1. `osc-input-rects-contract.test.cjs` (Done\000012)
- "rect invalidation inventory" — `g_ui_rects.clear()` count: 2 → **3** with P3,
  **5** with P3+P4. Retitle to "close-lane clears (2) + P3 open clear + P4 malformed clears".
- the `!visHandler.includes('g_ui_rects')` assertion becomes FALSE after P3 — replace with:
  the WM_OSC_VIS handler contains exactly one `g_ui_rects.clear()` inside the OPEN branch,
  mutex-guarded, immediately after `g_ui_open_snapshot.store(ns);`.

## 2. `osc-stale-rects-p3-fixture.test.cjs` (Done\000015)
- "pre-patch source" test becomes obsolete once P3 is landed (it asserts the absence).
  Replace with landed-state assertions: 3 clear sites; open branch carries the
  mutex-guarded clear + the `P3 (task 000015)` provenance comment.
- "patched source (in-memory fixture)" test: retire (it re-applies a patch that is
  already landed) — keep the file as the historical application proof or convert to a
  landed-state mirror; the anchor `g_ui_open_snapshot.store(ns);` remains unique after landing.

## 3. `osc-malformed-rects-p4-fixture.test.cjs` (Done\000017)
- "pre-patch source" (asserts the two bare `return;` guards + 2 clears) becomes obsolete
  after P4 — replace with: both malformed branches carry the clear block + distinct
  `malformed (no key)/(no array)` logs; combined clear sites 5 (with P3) / 4 (P4 alone).
- "post-P4 source (in-memory)" + "P3+P4 composable" tests: retire after both land.

## 4. `osc-parse-display-rects-matrix.test.cjs` (Done\000017)
- The drift anchor list includes the two bare `return;` guard lines — after P4 update the
  anchor sequence to the new control flow (`if (p == std::string::npos) { ... }` block
  headers), keeping the per-entry guards (`x <= -1e8 ...`, `w = 1; h = 1;`, swap) unchanged.
- The port's pre-P4 fail-open cases ("key present but no array keeps the previous set")
  flip to cleared-to-policy — mirror the patched control flow exactly as
  `osc-malformed-rects-p4-fixture.test.cjs` section 5 already does.

## 5. Release check plan (order matters)
1. AORUS: validate source SHA vs `p3p4-pack.manifest.json` (STOP on mismatch — report to Main).
2. Run `tests/verify-p3p4-dryrun.ps1` (must PASS before anything touches real src).
3. Apply P3 → make §1+§2 updates → run full OSC suites (expect 35 → adjusted counts green).
4. Apply P4 → make §3+§4 updates → re-run suites.
5. Compile NVIDIA OSC.vcxproj x64 Release (CEF_ROOT=cef-sdk\cef73) — 0 errors, 0 new warnings.
6. Bounded live acceptance per Done\000015 §4 / Done\000017 §4 (privacy-cleared TEST scene,
   explicit user approval — gated, never assumed).
7. Commit via Main's own git flow only.
