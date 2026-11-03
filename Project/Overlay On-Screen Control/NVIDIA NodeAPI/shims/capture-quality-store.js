'use strict';

// capture-quality-store.js — THE single settings store for every OSC
// consumer: Config\capture-osc.json, the same file the NvCapture worker
// reads at recording start. Root quality/resolution/framerate/bitrateBps
// keys are the worker's start contract; each consumer's own sections
// (record, instantReplay, broadcast, microphone, ...) live in the same
// file. load/save always keep the root keys identical to settings.record
// so the page, the preview and the engine can never disagree again.
const fs = require('fs');
const path = require('path');

const LEGACY_SETTINGS_FILE = path.join(__dirname, '..', 'shadowplay-settings.json');

function resolveSettingsFile() {
  if (process.env.NV_SHADOWPLAY_SETTINGS_FILE) return process.env.NV_SHADOWPLAY_SETTINGS_FILE;
  // Build layout: <root>\Overlay On-Screen Control\NVIDIA NodeAPI\shims → <root>\Config
  const shared = path.join(__dirname, '..', '..', '..', 'Config', 'capture-osc.json');
  if (fs.existsSync(path.dirname(shared))) return shared;
  return LEGACY_SETTINGS_FILE;
}

const SETTINGS_FILE = resolveSettingsFile();

function syncRecordView(s) {
  if (s.record && typeof s.record === 'object' && typeof s.record.bitrateBps === 'number') {
    s.quality = s.record.quality;
    s.resolution = s.record.resolution;
    s.framerate = s.record.framerate;
    s.bitrateBps = s.record.bitrateBps;
  } else if (typeof s.bitrateBps === 'number') {
    s.record = Object.assign({}, s.record || {}, {
      quality: s.quality, resolution: s.resolution,
      framerate: s.framerate, bitrateBps: s.bitrateBps
    });
  }
  return s;
}

function readStore() {
  try {
    const stored = JSON.parse(fs.readFileSync(SETTINGS_FILE, 'utf8'));
    if (!stored || typeof stored !== 'object' || Array.isArray(stored)) {
      throw new Error('capture settings store must contain a JSON object');
    }
    return stored;
  } catch (e) {
    if (e.code === 'ENOENT') {
      // One-time migration from the pre-unification per-consumer store.
      try {
        const legacy = JSON.parse(fs.readFileSync(LEGACY_SETTINGS_FILE, 'utf8'));
        if (legacy && typeof legacy === 'object') {
          try { fs.writeFileSync(SETTINGS_FILE, JSON.stringify(legacy, null, 2)); } catch (_e) {}
          return legacy;
        }
      } catch (_e) { /* no legacy store either */ }
      return null;
    }
    throw e;
  }
}

function writeStore(s) {
  syncRecordView(s);
  const temp = SETTINGS_FILE + '.' + process.pid + '.' + Date.now() + '.tmp';
  fs.mkdirSync(path.dirname(SETTINGS_FILE), { recursive: true });
  fs.writeFileSync(temp, JSON.stringify(s, null, 2));
  fs.renameSync(temp, SETTINGS_FILE);
}

// loadSettings(defaults) merges the caller's section defaults over the store;
// each consumer keeps its own schema while sharing one file.
function loadSettings(defaults) {
  const base = defaults || {};
  const stored = readStore() || {};
  const settings = Object.assign({}, base, stored);
  Object.keys(base).forEach(function (key) {
    const d = base[key];
    if (d && typeof d === 'object' && !Array.isArray(d)) {
      settings[key] = Object.assign({}, d, stored[key] || {});
    }
  });
  return syncRecordView(settings);
}

function saveSettings(s) {
  writeStore(s);
}

module.exports = { SETTINGS_FILE, loadSettings, saveSettings, syncRecordView };
