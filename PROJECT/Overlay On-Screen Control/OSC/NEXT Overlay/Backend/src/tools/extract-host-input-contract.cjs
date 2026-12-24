'use strict';
const fs = require('fs');
const path = require('path');

const OVERLAY_ROOT = path.resolve(__dirname, '../../..');
const BUNDLE_DIR = path.join(OVERLAY_ROOT, 'Frontend', 'osc');
const SHIM_FILE = path.join(OVERLAY_ROOT, 'Backend', 'src', 'Base', 'Shims', 'crimson-shim.js');
const OUTPUT_DIR = path.join(OVERLAY_ROOT, 'Loacl-Only');
const JSON_OUT = path.join(OUTPUT_DIR, 'host-input-contract.json');
const MD_OUT = path.join(OUTPUT_DIR, 'HOST-INPUT-CONTRACT.md');
const tick = String.fromCharCode(96);

const INPUT_MARKERS = [
  'nvSpatialNavigationContainer',
  'nvTrapFocus',
  'nvCaptureRestoreFocus',
  'captureFocusForChild',
  'cdkMonitorElementFocus',
  'cdkFocusInitial',
  'cdkFocusRegionStart',
  'cdkFocusRegionEnd',
  'focusEnabled',
  'tabindex',
  'rotaryButtonSub',
  'nvSpatialNavigation'
];

function firstElementSelector(block) {
  const start = block.indexOf('selectors:[');
  if (start < 0) return null;
  const open = block.indexOf('[', start + 'selectors:'.length);
  const inner = block.indexOf('[', open + 1);
  if (inner < 0) return null;
  const s = block.slice(inner + 1);
  const m = s.match(/^\s*("(?:[^"\\]|\\.)*"|'(?:[^'\\]|\\.)*')/);
  if (!m) return null;
  try {
    const val = m[1][0] === '"' ? JSON.parse(m[1]) : m[1].slice(1,-1);
    return /^[A-Za-z][A-Za-z0-9_-]*$/.test(val) ? val : null;
  } catch (_) { return null; }
}

function family(name) {
  if (name.startsWith('nv-')) return 'NVIDIA native';
  if (name.startsWith('igo-')) return 'In-Game Overlay';
  if (name.startsWith('gfn-')) return 'GeForce NOW';
  if (name.startsWith('app-')) return 'Application shell';
  return 'Other';
}

function commandGroup(command) {
  if (command.startsWith('QUERY_GFN_')) return 'GFN streaming / client';
  if (command.startsWith('QUERY_WIN_')) return 'Window / host';
  if (command.startsWith('QUERY_OSC_')) return 'OSC host bridge';
  if (command.startsWith('QUERY_OSR_')) return 'OSR / renderer';
  if (command.startsWith('QUERY_IPC_')) return 'IPC / backend';
  if (command.startsWith('QUERY_HTTP')) return 'HTTP service';
  if (command.startsWith('QUERY_READ_') || command.startsWith('QUERY_WRITE_') ||
      command.startsWith('QUERY_REMOVE_') || command.startsWith('QUERY_CACHE_') ||
      command.startsWith('QUERY_POST_CACHE_')) return 'Config / storage';
  if (command.includes('GAMEPAD') || command.includes('HID') || command.includes('KEYBOARD') ||
      command.includes('KEYPRESS') || command.includes('SYNTHESIZE_CLICK')) return 'Input / HID';
  if (command.startsWith('QUERY_')) return 'General host / runtime';
  return 'Other';
}

function main() {
  const files = fs.readdirSync(BUNDLE_DIR).filter(x => x.endsWith('.js'));
  const commands = new Set();
  const commandCounts = new Map();
  const markerCounts = new Map(INPUT_MARKERS.map(x => [x,0]));
  const componentMarkers = new Map();
  const eventCounts = new Map();
  for (const file of files) {
    const source = fs.readFileSync(path.join(BUNDLE_DIR,file),'utf8');
    for (const m of source.matchAll(/QUERY_[A-Z0-9_]+/g)) {
      commands.add(m[0]);
      commandCounts.set(m[0],(commandCounts.get(m[0])||0)+1);
    }
    for (const [marker] of markerCounts) {
      const count = source.split(marker).length - 1;
      markerCounts.set(marker,markerCounts.get(marker)+count);
    }
    for (const m of source.matchAll(/(?:bIt|mxI)\("([^"]+)"/g)) {
      eventCounts.set(m[1],(eventCounts.get(m[1])||0)+1);
    }

    const positions = [];
    let p = 0;
    while ((p=source.indexOf('selectors:[',p)) >= 0) { positions.push(p); p += 11; }
    for (let i=0;i<positions.length;i++) {
      const start=positions[i], end=positions[i+1]||source.length;
      const block=source.slice(start,end);
      const name=firstElementSelector(block);
      if (!name || !/^(nv-|igo-|gfn-|app-)/.test(name)) continue;
      const used=INPUT_MARKERS.filter(marker=>block.includes(marker));
      if (used.length) componentMarkers.set(name, [...new Set([...(componentMarkers.get(name)||[]),...used])].sort());
    }
  }

  const grouped = {};
  for (const command of [...commands].sort()) {
    const group=commandGroup(command);
    if (!grouped[group]) grouped[group]=[];
    grouped[group].push(command);
  }

  const shim = fs.readFileSync(SHIM_FILE,'utf8');
  const shimRoutes = {
    ipcIntercept:shim.includes("cmd.command === IPC_COMMAND"),
    nativeFallback:shim.includes('if (nativeCefQuery) return nativeCefQuery(opts);'),
    persistentPolling:shim.includes("cfg.push !== 'poll'") && shim.includes("fetch(endpoint + '/events?since='"),
    persistentRegistration:shim.includes('X-Crimson-Persistent'),
    pageAction:shim.includes('pageAction = function (action)')
  };

  const inputCommands = [...commands].filter(x =>
    /GAMEPAD|HID|KEYBOARD|KEYPRESS|SYNTHESIZE_CLICK|WIN_FOCUS|WIN_KB_MESSAGE|SET_CURSOR_INFO|UPDATE_VIRTUAL_GAMEPAD_INPUT/.test(x)
  ).sort();
  const json = {
    generatedAt:new Date().toISOString(),
    sourceBundles:files.sort(),
    commandCount:commands.size,
    commandGroups:grouped,
    commandOccurrences:Object.fromEntries([...commandCounts].sort((a,b)=>a[0].localeCompare(b[0]))),
    inputCommands,
    inputMarkerOccurrences:Object.fromEntries(markerCounts),
    componentsWithInputMarkers:Object.fromEntries([...componentMarkers].sort((a,b)=>a[0].localeCompare(b[0]))),
    angularEventInstructionOccurrences:Object.fromEntries([...eventCounts].sort((a,b)=>a[0].localeCompare(b[0]))),
    shimBoundary:shimRoutes
  };
  fs.writeFileSync(JSON_OUT,JSON.stringify(json,null,2)+'\n','utf8');

  const lines=[
    '# NEXT Overlay — Host and Input Contract',
    '',
    '> Static inventory of host command identifiers and input/focus markers found in compiled JavaScript bundles, cross-checked against the local Crimson shim. Identifiers indicate integration surfaces; they do not prove every path is active in the current runtime.',
    '',
    '- Generated: '+json.generatedAt,
    '- Unique QUERY_* identifiers: **'+commands.size+'**',
    '- Bundle files scanned: **'+files.length+'**',
    '- Components with explicit focus/spatial markers: **'+componentMarkers.size+'**',
    '',
    '## Host command groups',
    '',
    '| Group | Unique command IDs |',
    '|---|---:|'
  ];
  for (const [group,items] of Object.entries(grouped).sort((a,b)=>a[0].localeCompare(b[0]))) lines.push('| '+group+' | '+items.length+' |');
  for (const [group,items] of Object.entries(grouped).sort((a,b)=>a[0].localeCompare(b[0]))) {
    lines.push('', '### '+group, '');
    lines.push(items.map(x=>'- '+tick+x+tick).join('\n'));
  }

  lines.push('', '## Input / HID / focus command subset', '',
    'These are the host-facing identifiers most relevant to pointer, keyboard, gamepad and overlay focus integration.',
    '');
  lines.push(inputCommands.map(x=>'- '+tick+x+tick).join('\n'));

  lines.push('', '## Focus and spatial-navigation markers', '',
    '| Marker | Bundle occurrences |',
    '|---|---:|');
  for (const [marker,count] of Object.entries(json.inputMarkerOccurrences)) lines.push('| '+tick+marker+tick+' | '+count+' |');

  lines.push('', '## Components using explicit input/focus markers', '',
    '| Component | Markers found |',
    '|---|---|');
  for (const [component,markers] of Object.entries(json.componentsWithInputMarkers)) {
    lines.push('| '+tick+component+tick+' | '+markers.map(x=>tick+x+tick).join(', ')+' |');
  }

  lines.push('', '## Angular event instruction names', '',
    'Counts below are static instruction occurrences across bundles, not measured user input events.',
    '',
    '| Event | Instruction occurrences |',
    '|---|---:|');
  for (const [event,count] of Object.entries(json.angularEventInstructionOccurrences).sort((a,b)=>a[0].localeCompare(b[0]))) lines.push('| '+tick+event+tick+' | '+count+' |');

  lines.push('', '## Crimson shim routing boundary', '',
    '- QUERY_IPC_EXTENSION_MESSAGE is intercepted by crimson-shim.js and routed through the NEXT Helper HTTP bridge to NEXT Backend.',
    '- Non-IPC commands are forwarded to the original native cefQuery when CEF provides it. The harness mock is a fallback for tests, not a production host replacement.',
    '- Persistent IPC subscriptions register a callback and receive subsequent events through the NEXT Helper /__crimson/events long-poll route; replacing them with one-shot requests would break state updates.',
    '- Overlay page open/close intent is delivered through the persistent ShareServer window-state listener as overlayToggle/dismiss.',
    '',
    '| Shim capability | Static code evidence |',
    '|---|---|',
    '| IPC interception | '+(shimRoutes.ipcIntercept?'Found':'Not found')+' |',
    '| Native CEF fallback | '+(shimRoutes.nativeFallback?'Found':'Not found')+' |',
    '| Persistent long-poll | '+(shimRoutes.persistentPolling?'Found':'Not found')+' |',
    '| Persistent request registration | '+(shimRoutes.persistentRegistration?'Found':'Not found')+' |',
    '| Page open/close action bridge | '+(shimRoutes.pageAction?'Found':'Not found')+' |',
    '',
    '## Custom UI constraints',
    '',
    '- Preserve focus capture/restoration and spatial navigation when replacing page content inside the existing sidebar shell.',
    '- A full-screen transparent root is not itself an interactive surface. Preserve explicit pointer ownership on child surfaces and verify hit-testing in CEF.',
    '- Pointer, keyboard, gamepad and rotary paths are separate input modes. Do not assume browser DOM focus alone covers gamepad navigation.',
    '- Preserve native window focus and keyboard-message commands when the overlay is shown over a game.',
    '- Do not route native host commands through the adapter unless the command is explicitly part of the IPC extension channel.',
    '- The list of QUERY_* identifiers is descriptive; payload schemas and runtime success still require host-level testing.',
    '',
    '## Validation status',
    '',
    '- Completed: static scan of all JavaScript bundles and shim routing contract.',
    '- Not completed: live CEF key/pointer/gamepad input tests, host command response tests, focus restore after route/dialog, or fullscreen game regression.',
    ''
  );
  fs.writeFileSync(MD_OUT,lines.join('\n'),'utf8');
  console.log(JSON.stringify({
    markdown:MD_OUT,json:JSON_OUT,commandCount:commands.size,
    commandGroups:Object.fromEntries(Object.entries(grouped).map(([k,v])=>[k,v.length])),
    inputMarkerOccurrences:Object.fromEntries(markerCounts),
    componentsWithInputMarkers:componentMarkers.size,
    reportLines:lines.length
  },null,2));
}

if(require.main===module) main();
module.exports={commandGroup,family};
