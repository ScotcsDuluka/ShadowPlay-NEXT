'use strict';
const fs = require('fs');
const path = require('path');
const crypto = require('crypto');
const tick = String.fromCharCode(96);

const OVERLAY_ROOT = path.resolve(__dirname, '../../..');
const BUNDLE_DIR = path.join(OVERLAY_ROOT, 'Frontend', 'osc');
const OUTPUT = path.join(OVERLAY_ROOT, 'Loacl-Only', 'COMPONENT-CATALOG.md');

function matchingEnd(text, start, open, close) {
  let depth = 0;
  let quote = '';
  for (let i = start; i < text.length; i++) {
    const c = text[i], n = text[i + 1];
    if (quote) {
      if (c === '\\') { i++; continue; }
      if (c === quote) quote = '';
      continue;
    }
    if (c === '"' || c === "'" || c.charCodeAt(0) === 96) { quote = c; continue; }
    if (c === '/' && n === '/') {
      i += 2;
      while (i < text.length && text[i] !== '\n') i++;
      continue;
    }
    if (c === '/' && n === '*') {
      const end = text.indexOf('*/', i + 2);
      if (end < 0) return -1;
      i = end + 1;
      continue;
    }
    if (c === open) depth++;
    else if (c === close && --depth === 0) return i;
  }
  return -1;
}

function extractObject(text, key, from, to) {
  const re = new RegExp('(?:^|[,;])\\s*' + key + '\\s*:\\s*\\{', 'g');
  re.lastIndex = from || 0;
  const match = re.exec(text.slice(0, to || text.length));
  if (!match) return null;
  const open = text.indexOf('{', match.index + match[0].length - 1);
  const end = matchingEnd(text, open, '{', '}');
  if (open < 0 || end < 0 || end >= (to || text.length)) return null;
  return text.slice(open + 1, end);
}

function extractArray(text, key, from, to) {
  const re = new RegExp('(?:^|[,;])\\s*' + key + '\\s*:\\s*\\[', 'g');
  re.lastIndex = from || 0;
  const match = re.exec(text.slice(0, to || text.length));
  if (!match) return null;
  const open = text.indexOf('[', match.index + match[0].length - 1);
  const end = matchingEnd(text, open, '[', ']');
  if (open < 0 || end < 0 || end >= (to || text.length)) return null;
  return text.slice(open + 1, end);
}

function parseMap(body) {
  if (body === null) return [];
  const entries = [];
  let start = 0, depth = 0, quote = '';
  function add(raw) {
    const m = raw.trim().match(/^(?:(["'])(.*?)\1|([A-Za-z_$][\w$]*))\s*:\s*([\s\S]*)$/);
    if (m) entries.push({name: m[2] || m[3], value: (m[4] || '').trim()});
  }
  for (let i = 0; i < body.length; i++) {
    const c = body[i];
    if (quote) {
      if (c === '\\') { i++; continue; }
      if (c === quote) quote = '';
      continue;
    }
    if (c === '"' || c === "'" || c.charCodeAt(0) === 96) { quote = c; continue; }
    if (c === '{' || c === '[' || c === '(') depth++;
    else if (c === '}' || c === ']' || c === ')') depth--;
    else if (c === ',' && depth === 0) { add(body.slice(start, i)); start = i + 1; }
  }
  add(body.slice(start));
  return entries;
}

function classify(name) {
  if (/^nv-/.test(name)) return 'NVIDIA native';
  if (/^igo-/.test(name)) return 'In-Game Overlay';
  if (/^gfn-/.test(name)) return 'GeForce NOW';
  if (/^app-/.test(name)) return 'Application shell';
  if (/^mat-/.test(name)) return 'Angular Material';
  if (/^cdk-/.test(name)) return 'Angular CDK';
  if (/^(lib-|qrcode|simple-snack-bar)/.test(name)) return 'Libraries / utilities';
  if (/^(ng-|router-outlet)/.test(name)) return 'Angular framework';
  return 'Native HTML / other';
}

function scanFile(file) {
  const source = fs.readFileSync(file, 'utf8');
  const components = [];
  const needle = 'selectors:[' + '[';
  let cursor = 0;
  while ((cursor = source.indexOf(needle, cursor)) >= 0) {
    const selectorOpen = source.indexOf('[', cursor + 'selectors:'.length);
    const selectorEnd = matchingEnd(source, selectorOpen, '[', ']');
    if (selectorEnd < 0) { cursor += needle.length; continue; }

    const selectorText = source.slice(selectorOpen, selectorEnd + 1);
    const innerArray = selectorText.indexOf('[', 1);
    if (innerArray < 0) { cursor = selectorEnd + 1; continue; }
    const firstToken = selectorText.slice(innerArray + 1).match(/^\s*("(?:[^"\\\\]|\\\\.)*"|'(?:[^'\\\\]|\\\\.)*')/);
    let name = null;
    if (firstToken) {
      try { name = firstToken[1][0] === '"' ? JSON.parse(firstToken[1]) : firstToken[1].slice(1, -1); }
      catch (_) { name = null; }
    }
    if (!name || !/^[A-Za-z][A-Za-z0-9_-]*$/.test(name)) { cursor = selectorEnd + 1; continue; }
    const templatePos = source.indexOf('template:', selectorEnd);
    const searchEnd = templatePos < 0 ? Math.min(source.length, selectorEnd + 5000) : templatePos;
    const preTemplate = source.slice(selectorEnd + 1, searchEnd);
    const inputs = parseMap(extractObject(preTemplate, 'inputs'));
    const outputs = parseMap(extractObject(preTemplate, 'outputs'));
    const dependenciesBody = extractArray(preTemplate, 'dependencies');
    const hostVars = (preTemplate.match(/hostVars:(\d+)/) || [])[1] || null;
    const standalone = /standalone:!0/.test(preTemplate);
    const hostBindings = /hostBindings:function/.test(preTemplate);
    const viewQuery = /viewQuery:function/.test(preTemplate);
    components.push({
      name, inputs: inputs.map(x => x.name), outputs: outputs.map(x => x.name),
      standalone, hostBindings, hostVars, viewQuery,
      dependencyCount: dependenciesBody === null ? null : (dependenciesBody.trim() ? dependenciesBody.split(',').length : 0),
      file: path.basename(file), offset: cursor
    });
    cursor = selectorEnd + 1;
  }
  return {source, components, selectorMetadataCount: source.split('selectors:[[').length - 1};
}

function main() {
  const files = fs.readdirSync(BUNDLE_DIR)
    .filter(name => /^(main|[0-9]+)\.[a-f0-9]+\.js$/.test(name))
    .sort((a, b) => a === 'main' ? -1 : b === 'main' ? 1 : a.localeCompare(b))
    .map(name => path.join(BUNDLE_DIR, name));
  if (!files.length) throw new Error('No main/chunk JavaScript bundles found in ' + BUNDLE_DIR);

  const all = [];
  const bundleInfo = [];
  for (const file of files) {
    const result = scanFile(file);
    all.push(...result.components);
    const bytes = Buffer.byteLength(result.source);
    const sha = crypto.createHash('sha256').update(result.source).digest('hex');
    const jsMapRefs = [...result.source.matchAll(/\/\/[#@]\s*sourceMappingURL=([^\s]+)/g)].map(m => m[1]);
    bundleInfo.push({file: path.basename(file), bytes, sha, definitions: result.components.length, selectorMetadataBlocks: result.selectorMetadataCount, jsMapRefs});
  }

  const unique = new Map();
  for (const c of all) {
    if (!unique.has(c.name)) unique.set(c.name, []);
    unique.get(c.name).push(c);
  }
  const names = [...unique.keys()].sort();
  const selectorMetadataCount = bundleInfo.reduce((sum, b) => sum + b.selectorMetadataBlocks, 0);
  const skippedAttributeMetadataCount = selectorMetadataCount - all.length;
  const custom = names.filter(n => /^(nv-|igo-|gfn-|app-)/.test(n));
  const groups = new Map();
  for (const name of names) {
    const key = classify(name);
    if (!groups.has(key)) groups.set(key, []);
    groups.get(key).push(name);
  }

  const lines = [
    '# NEXT Overlay — Component Catalog',
    '',
    '> Generated from the compiled UI bundles in NEXT Overlay/Frontend/osc. This is a static metadata inventory, not recovered Angular source code. No bundle or application source file is modified by this generator.',
    '',
    '- Generated: ' + new Date().toISOString(),
    '- Selector metadata blocks scanned: **' + selectorMetadataCount + '**',
    '- Element/component selector definitions extracted: **' + all.length + '**',
    '- Attribute-only / non-element selector blocks omitted: **' + skippedAttributeMetadataCount + '**',
    '- Unique element selectors: **' + names.length + '**',
    '- Product-specific selector families (nv- / igo- / gfn- / app-): **' + custom.length + '**',
    '- Input/output names are taken from Angular component metadata where present. Missing values mean the compiled metadata did not expose that property in the scanned shape; they do not prove that a component has no internal state or events.',
    '',
    '## Bundle provenance',
    '',
    '| Bundle | Bytes | SHA-256 | Selector metadata | Element selectors | External JS source map |',
    '|---|---:|---|---:|---:|---|'
  ];

  for (const b of bundleInfo) {
    lines.push('| ' + b.file + ' | ' + b.bytes.toLocaleString('en-US') + ' | ' + b.sha + ' | ' + b.selectorMetadataBlocks + ' | ' + b.definitions + ' | ' + (b.jsMapRefs.length ? b.jsMapRefs.join(', ') : 'Not found') + ' |');
  }

  lines.push('', '## Selector families', '', '| Family | Unique names |', '|---|---:|');
  for (const [group, members] of [...groups.entries()].sort((a,b) => a[0].localeCompare(b[0]))) {
    lines.push('| ' + group + ' | ' + members.length + ' |');
  }

  lines.push('', '## Product-specific components', '',
    'The following sections list the application-owned selector families. Each row is one unique selector. Repeated metadata definitions are included in the occurrence count.',
    '');

  for (const groupName of ['NVIDIA native', 'In-Game Overlay', 'GeForce NOW', 'Application shell']) {
    const members = groups.get(groupName) || [];
    lines.push('### ' + groupName, '');
    lines.push('| Selector | Inputs | Outputs | Metadata | Bundle occurrences |');
    lines.push('|---|---|---|---|---:|');
    for (const name of members) {
      const occurrences = unique.get(name);
      const first = occurrences[0];
      const inputText = first.inputs.length ? first.inputs.map(x => tick + x + tick).join(', ') : '—';
      const outputText = first.outputs.length ? first.outputs.map(x => tick + x + tick).join(', ') : '—';
      const flags = [
        first.standalone ? 'standalone' : null,
        first.hostBindings ? 'host bindings' : null,
        first.viewQuery ? 'view query' : null,
        first.dependencyCount === null ? null : 'dependencies: ' + first.dependencyCount
      ].filter(Boolean).join('; ') || '—';
      lines.push('| ' + tick + name + tick + ' | ' + inputText + ' | ' + outputText + ' | ' + flags + ' | ' + occurrences.length + ' |');
    }
    lines.push('');
  }

  for (const groupName of ['Angular Material', 'Angular CDK', 'Angular framework', 'Libraries / utilities', 'Native HTML / other']) {
    const members = groups.get(groupName) || [];
    lines.push('### ' + groupName, '');
    lines.push(members.map(n => '- ' + tick + n + tick).join('\n') || '_None found._', '');
  }

  lines.push('## Interpretation and boundaries', '');
  lines.push('- nv-* contains NVIDIA-owned UI primitives and feature components. Their compiled Inputs/Outputs are useful contracts, but their template, services, injection tokens and lifecycle remain compiled/minified implementation details.');
  lines.push('- igo-* contains In-Game Overlay surfaces and settings modules. These are not interchangeable with gfn-* website components.');
  lines.push('- gfn-* contains GeForce NOW web application surfaces. It is a separate product/UI domain from the in-game overlay.');
  lines.push('- mat-* and cdk-* are Angular Material/CDK implementation primitives. Prefer consuming NVIDIA wrappers (nv-*) where their behavior is part of the intended design.');
  lines.push('- Standard HTML selectors such as button, input, form and canvas may appear in Angular metadata for embedded templates; they are not custom reusable components by themselves.');
  lines.push('- This inventory does not yet establish runtime behavior. Validate focus, keyboard/gamepad navigation, hover, pointer capture, dialog stacking, routing, CEF host commands and backend IPC separately before reusing a component.');
  lines.push('- The bundle is a compiled artifact; absent .map files means original TypeScript/template source cannot be reconstructed exactly from this folder alone. Do not treat decompiled output as vendor source.');
  lines.push('- NVIDIA bundle assets and implementations remain subject to their applicable license/redistribution restrictions. This catalog records names and public-facing metadata only; it does not copy templates or implementation bodies.');
  lines.push(
    '## Composition and interaction findings', '',
    '### In-Game Overlay root and navigation shell', '',
    '- nv-igo is the IGO root composition. Its compiled template mounts nv-osc-notifier, conditionally mounts igo-nv-grid, conditionally mounts the sidebar, mounts nv-osd, and conditionally mounts igo-input-control. Its host also handles keydown. The root host CSS uses absolute full-viewport geometry and pointer-events: none; interactive child surfaces must deliberately restore pointer handling.',
    '- nv-sidebar owns nv-app-bar plus two router outlets: a sidebar content outlet and a named centerPane outlet. Its sidebar content includes nvSpatialNavigationContainer and captureFocusForChild. The host handles mousedown and route animations.',
    '- nv-sidebar native geometry is 512px wide (690px in TV view), with pointer-events: auto and z-index 999. Treat this as shell geometry, not a global sizing rule for every screen.',
    '- nv-center-pane is a router-outlet host. It is a route composition point, not a visual control.',
    '- igo-settings is a navigation surface composed from nv-item-button entries (General, Gameplay, System, Keyboard Shortcuts, Notifications, Highlights, Audio, Video Capture, Storage and Debug).',
    '- igo-notifications uses mat-slide-toggle with ngModelChange and a change handler, plus the NVIDIA notification-row structure. A custom replacement must preserve both model update and the change callback semantics.',
    '',
    '### Reusable control contracts observed', '',
    '- nv-item-button exposes title/icon/subtitle, disabled, tooltip, chevron, tabindex and geometry-related inputs. Its outputs are clicked and secondButtonclicked. It is a native NVIDIA navigation/action control; prefer reusing it over drawing a visually similar button.',
    '- nv-input exposes text, textMaxLength, disabled, readonly, placeholderText and related inputs; it emits textChange, stringChange, focus and blur. Its compiled template uses matInput.',
    '- nv-dropdown exposes selection and display/disabled inputs, emits selectionChanged, and is wired to matMenu plus CDK focus monitoring.',
    '- nv-slider exposes value/range/step/tick/disabled behavior and emits valueChange. Its host binds focus, mouseenter, click and keydown; CSS-only recreation would omit keyboard and focus behavior.',
    '- nv-hig-dialog and nv-hig-three-quarter-sheet expose action outputs for primary/secondary buttons, radio selection and links. nv-hig-dialog also includes focus-trap and spatial-navigation behavior in its compiled template.',
    '- nv-hig-sidebar exposes navigation collections and emits itemClicked. It should be treated as a navigation system rather than a decorative panel.',
    '',
    '### Theme and visual tokens', '',
    '- index.html defines 343 unique CSS custom-property names; the compiled styles stylesheet defines 560. Many are Angular Material/MDC tokens; the application-specific families include primary, accent, warn, secondary, hig, nv, igo, sidebar and geometry.',
    '- Key values in index.html: --accent-500: #76b900; --primary-800: #292929; --primary-900: #191919; --warn-500: #ffb43e.',
    '- HIG/layout values include --hig-sidebar-bg: #191919; --hig-ui-text-primary-color: rgba(255,255,255,.9); --hig-ui-text-secondary-color: rgba(255,255,255,.7); --sidebar-content-bg-color: #191919.',
    '- Overlay notification values include --osc-notifier-bg-color: rgba(0,0,0,.85) and --osc-notifier-text-color: rgba(255,255,255,.9).',
    '- Geometry tokens are --geometry-border-radius-sm: 2px, --geometry-border-radius-md: 4px and --geometry-border-radius-lg: 8px.',
    '- The page loads NVIDIA Sans regular/medium/bold font files and Material Icons. Preserve the font/icon mapping when evaluating visual differences.',
    '',
    '### CEF and backend boundary', '',
    '- NEXT Helper injects config.js, crimson-shim.js and Overlay-Base scripts before the vendor app bundle. The shim routes QUERY_IPC_EXTENSION_MESSAGE through the Helper HTTP bridge to NEXT Backend; other commands fall through to native cefQuery when available.',
    '- Persistent IPC calls receive updates from the NEXT Backend event queue through the NEXT Helper /__crimson/events long-poll route. Do not replace persistent callbacks with one-shot HTTP responses.',
    '- Page open/close intents are delivered through ShareServer.RegisterWindowStateChangeNotifications as overlayToggle/dismiss, with pending intent handling for late listener initialization.',
    '- Frontend/osc is the vendor bundle and remains read-only during UI analysis. These extraction tools inspect compiled assets; they do not patch, rewrite or serve the bundle.',
    '',
    '### Validation status', '',
    '- Completed here: static bundle scan, metadata extraction, root/layout template inspection, CSS token inventory and node --check for the catalog generator.',
    '- Not performed by this extractor: live CEF interaction, input/focus regression, gamepad navigation, Build staging or deployment.',
    ''
  );
  fs.writeFileSync(OUTPUT, lines.join('\n'), 'utf8');
  console.log(JSON.stringify({
    output: OUTPUT,
    scannedBundles: bundleInfo.map(x => ({file:x.file, definitions:x.definitions, bytes:x.bytes, sha256:x.sha})),
    definitions: all.length,
    uniqueSelectors: names.length,
    productSpecific: custom.length,
    groupCounts: Object.fromEntries([...groups.entries()].map(([k,v]) => [k,v.length])),
    reportBytes: fs.statSync(OUTPUT).size
  }, null, 2));
}

if (require.main === module) main();
module.exports = {scanFile, classify};
