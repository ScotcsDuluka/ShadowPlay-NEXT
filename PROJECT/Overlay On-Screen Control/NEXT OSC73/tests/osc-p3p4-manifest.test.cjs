'use strict';
// Task 000020 — manifest drift detector for the P3+P4 portable pack.
// Recomputes SHA256 over the real source snapshot + both UNAPPLIED patch
// artifacts and compares with tests/p3p4-pack.manifest.json, so any change
// on MateBook before transfer is caught immediately. Read-only; no patch is
// applied to the real source here (the isolated dry-run lives in
// verify-p3p4-dryrun.ps1).
const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const crypto = require('node:crypto');
const oscDir = path.join(__dirname, '..');
const manifest = JSON.parse(fs.readFileSync(path.join(__dirname, 'p3p4-pack.manifest.json'), 'utf8'));
const sha = f => crypto.createHash('sha256').update(fs.readFileSync(f)).digest('hex').toUpperCase();

test('baseline source snapshot matches the manifest (drift detector)', () => {
  assert.equal(sha(path.join(oscDir, 'src', 'osc_main.cpp')), manifest.baselineSource.sha256,
    'src/osc_main.cpp drifted from the pack baseline — refresh the manifest or stop integration');
});

test('both patch artifacts match the manifest (transfer integrity)', () => {
  for (const artifact of manifest.artifacts) {
    assert.equal(sha(path.join(oscDir, artifact.file)), artifact.sha256, artifact.file);
  }
});

test('manifest preconditions hold on this snapshot (anchor uniqueness)', () => {
  const src = fs.readFileSync(path.join(oscDir, 'src', 'osc_main.cpp'), 'utf8');
  assert.equal((src.match(/        g_ui_open_snapshot\.store\(ns\);/g) || []).length, 1,
    'P3 anchor unique');
  assert.equal((src.match(/static void ParseDisplayRects\(const std::string& req\) \{/g) || []).length, 1,
    'P4 anchor unique');
  assert.equal((src.match(/g_ui_rects\.clear\(\)/g) || []).length, 2,
    'pre-landing clear-site count (3 after P3, 5 after P3+P4 — see POST-LANDING doc)');
});
