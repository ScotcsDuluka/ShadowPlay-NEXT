'use strict';

// capture-quality-store.js — THE single settings store for every OSC
// consumer: shadowplay-settings.json in the user's roaming data folder. Root
// quality/resolution/framerate/bitrateBps keys are the start contract of the
// capture worker; each consumer's own sections (record, instantReplay,
// broadcast, microphone, ...) live in the same file. load/save always keep the
// root keys identical to settings.record so the page, the preview and the
// engine can never disagree again.
const fs = require('fs');
const path = require('path');
const dataPaths = require('./data-paths');

// The copy beside the shims is the pre-2026-12-21 location; it is read once,
// to carry a tree that still has its settings over to the data folder.
const LEGACY_SETTINGS_FILE = path.join(__dirname, '..', 'shadowplay-settings.json');

function resolveSettingsFile() {
  if (process.env.NV_SHADOWPLAY_SETTINGS_FILE) return process.env.NV_SHADOWPLAY_SETTINGS_FILE;
  return dataPaths.roamingFile('shadowplay-settings.json');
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
      // One-time migration from the store beside the shims.
      try {
        const legacy = JSON.parse(fs.readFileSync(LEGACY_SETTINGS_FILE, 'utf8'));
        if (legacy && typeof legacy === 'object') {
          try {
            fs.mkdirSync(path.dirname(SETTINGS_FILE), { recursive: true });
            fs.writeFileSync(SETTINGS_FILE, JSON.stringify(legacy, null, 2));
          } catch (_e) {}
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
