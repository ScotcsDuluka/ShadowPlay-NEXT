'use strict';
// data-paths.js — the one place that knows where ShadowPlay NEXT keeps runtime
// data. Same three roots and the same folder rule as the container (NEXT
// Container core/paths.rs), the Launcher (launcher_util.cpp) and the OSC host
// (OscDataPaths.h):
//   shared  %ProgramData%\<folder>   read by the container service too
//   roaming %APPDATA%\<folder>       user settings
//   local   %LOCALAPPDATA%\<folder>  logs, caches, machine-local state
// The folder is "ShadowPlay NEXT DEV" for a development tree such as
// Build-DEV, "ShadowPlay NEXT TEST" for a ...-TEST tree and plain
// "ShadowPlay NEXT" for the Product layouts (the installed "ShadowPlay NEXT"
// and the Build-Product folder "4.10.1002.1 [CBT1]"), so a DEV tree never
// touches Product data.
// SHADOWPLAY_NEXT_DATA=<dir> replaces the three system roots with
// <dir>\ProgramData, <dir>\Roaming and <dir>\Local (tests and sandboxes); a
// relative value is ignored, as the container refuses to start on one.

const os = require('os');
const path = require('path');

// The app root is four folders above this file:
// <root>\Overlay On-Screen Control\OSC\Backend\shims
const APP_ROOT = path.resolve(__dirname, '..', '..', '..', '..');

// Product layouts use the plain folder, so a promoted DEV snapshot needs no
// rebuild. Every other tree is a development tree and never touches Product data.
function isProductTree(name) {
  if (name.toLowerCase() === 'shadowplay next') return true;
  const space = name.indexOf(' ');
  if (space < 0) return false;
  const version = name.slice(0, space);
  const tag = name.slice(space + 1);
  const parts = version.split('.');
  const fourNumbers = parts.length === 4 && parts.every(p => /^\d+$/.test(p));
  return fourNumbers && tag.length > 2 && tag[0] === '[' && tag[tag.length - 1] === ']';
}

function dataFolderForTree(root) {
  const parts = String(root).split(/[\\/]/).filter(Boolean);
  const name = parts.length ? parts[parts.length - 1] : '';
  if (isProductTree(name)) return 'ShadowPlay NEXT';
  return 'ShadowPlay NEXT ' + (name.slice(-5) === '-TEST' ? 'TEST' : 'DEV');
}

// Drive-rooted or UNC, like the native parts; "relative\path" and "\root" are not.
function isDriveOrUnc(value) {
  return (value.length > 1 && value[1] === ':') || value.slice(0, 2) === '\\\\';
}

function dataRoots(options) {
  const o = options || {};
  const env = o.env || process.env;
  const folder = dataFolderForTree(o.appRoot || APP_ROOT);
  const override = env.SHADOWPLAY_NEXT_DATA;
  const sandbox = typeof override === 'string' && isDriveOrUnc(override) ? override : null;
  const home = os.homedir();
  const base = (kind, sandboxName, fallback) => sandbox ? path.join(sandbox, sandboxName) : (env[kind] || fallback);
  return {
    folder: folder,
    shared: path.join(base('ProgramData', 'ProgramData', 'C:\\ProgramData'), folder),
    roaming: path.join(base('APPDATA', 'Roaming', path.join(home, 'AppData', 'Roaming')), folder),
    local: path.join(base('LOCALAPPDATA', 'Local', path.join(home, 'AppData', 'Local')), folder),
  };
}

const roots = dataRoots();

module.exports = {
  appRoot: APP_ROOT,
  folder: roots.folder,
  sharedDir: roots.shared,
  roamingDir: roots.roaming,
  localDir: roots.local,
  sharedFile: name => path.join(roots.shared, name),
  roamingFile: name => path.join(roots.roaming, name),
  localFile: name => path.join(roots.local, name),
  // For the tests: the rule and the resolver against an explicit tree and environment.
  isProductTree,
  dataFolderForTree,
  dataRoots,
};
