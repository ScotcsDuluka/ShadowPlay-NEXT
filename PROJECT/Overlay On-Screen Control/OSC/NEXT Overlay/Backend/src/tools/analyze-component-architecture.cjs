'use strict';
const fs = require('fs');
const path = require('path');
const crypto = require('crypto');
const tick = String.fromCharCode(96);

const OVERLAY_ROOT = path.resolve(__dirname, '../../..');
const BUNDLE_DIR = path.join(OVERLAY_ROOT, 'Frontend', 'osc');
const OUTPUT_DIR = path.join(OVERLAY_ROOT, 'Loacl-Only');
const JSON_OUT = path.join(OUTPUT_DIR, 'component-architecture.json');
const MD_OUT = path.join(OUTPUT_DIR, 'COMPONENT-ARCHITECTURE.md');

function matchingEnd(text, start, open, close) {
  let depth = 0, quote = '';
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

function topLevelItems(body) {
  const result = [];
  let start = 0, depth = 0, quote = '';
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
    else if (c === ',' && depth === 0) {
      result.push(body.slice(start, i).trim());
      start = i + 1;
    }
  }
  const tail = body.slice(start).trim();
  if (tail) result.push(tail);
  return result;
}

function findField(text, key, open, close) {
  const opener = open === '{' ? '\\{' : '\\[';
  const re = new RegExp('(?:^|[,;])\\s*' + key + '\\s*:\\s*' + opener, 'g');
  const match = re.exec(text);
  if (!match) return null;
  const start = text.indexOf(open, match.index + match[0].length - 1);
  const end = matchingEnd(text, start, open, close);
  if (start < 0 || end < 0) return null;
  return text.slice(start + 1, end);
}

function parseMap(body) {
  if (body === null) return [];
  const entries = [];
  for (const item of topLevelItems(body)) {
    const m = item.match(/^(?:(["'])(.*?)\1|([A-Za-z_$][\w$]*))\s*:\s*([\s\S]*)$/);
    if (m) entries.push({name: m[2] || m[3], alias: (m[4] || '').trim()});
  }
  return entries;
}

function readString(token) {
  const t = token.trim();
  try {
    if (t[0] === '"') return JSON.parse(t);
    if (t[0] === "'") return t.slice(1, -1).replace(/\\'/g, "'").replace(/\\\\/g, '\\');
  } catch (_) {}
  return null;
}

function stringsFrom(text) {
  const values = [];
  const re = /"(?:[^"\\]|\\.)*"|'(?:[^'\\]|\\.)*'/g;
  let m;
  while ((m = re.exec(text))) {
    const s = readString(m[0]);
    if (s !== null) values.push(s);
  }
  return values;
}

function family(name) {
  if (name.startsWith('nv-')) return 'NVIDIA native';
  if (name.startsWith('igo-')) return 'In-Game Overlay';
  if (name.startsWith('gfn-')) return 'GeForce NOW';
  if (name.startsWith('app-')) return 'Application shell';
  if (name.startsWith('mat-')) return 'Angular Material';
  if (name.startsWith('cdk-')) return 'Angular CDK';
  if (name.startsWith('ng-') || name === 'router-outlet') return 'Angular framework';
  if (name.startsWith('lib-') || name === 'qrcode' || name === 'simple-snack-bar') return 'Libraries / utilities';
  return 'Native HTML / other';
}

function extractTemplate(metadata) {
  const marker = 'template:function';
  const pos = metadata.indexOf(marker);
  if (pos < 0) return null;
  const paren = metadata.indexOf('(', pos + marker.length);
  const bodyOpen = metadata.indexOf('{', paren);
  if (paren < 0 || bodyOpen < 0) return null;
  const end = matchingEnd(metadata, bodyOpen, '{', '}');
  return end < 0 ? null : metadata.slice(bodyOpen + 1, end);
}

function extractStyleBody(metadata) {
  const pos = metadata.indexOf('styles:', metadata.indexOf('template:function'));
  if (pos < 0) return null;
  const open = metadata.indexOf('[', pos + 7);
  if (open < 0) return null;
  const end = matchingEnd(metadata, open, '[', ']');
  return end < 0 ? null : metadata.slice(open + 1, end);
}

function extractComponentRecords(file) {
  const source = fs.readFileSync(file, 'utf8');
  const components = [];
  const marker = 'selectors:[' + '[';
  const positions = [];
  let p = 0;
  while ((p = source.indexOf(marker, p)) >= 0) { positions.push(p); p += marker.length; }

  for (let i = 0; i < positions.length; i++) {
    const start = positions[i];
    const end = positions[i + 1] || source.length;
    const block = source.slice(start, end);
    const selOpen = source.indexOf('[', start + 'selectors:'.length);
    const selEnd = matchingEnd(source, selOpen, '[', ']');
    if (selEnd < 0 || selEnd >= end) continue;
    const selectorBody = source.slice(selOpen + 1, selEnd);
    const innerArray = selectorBody.indexOf('[');
    if (innerArray < 0) continue;
    const firstToken = selectorBody.slice(innerArray + 1).match(/^\s*("(?:[^"\\\\]|\\\\.)*"|'(?:[^'\\\\]|\\\\.)*')/);
    const name = firstToken ? readString(firstToken[1]) : null;
    if (!name || !/^[A-Za-z][A-Za-z0-9_-]*$/.test(name)) continue;

    const afterSelector = block.slice(selEnd - start);
    const inputs = parseMap(findField(afterSelector, 'inputs', '{', '}'));
    const outputs = parseMap(findField(afterSelector, 'outputs', '{', '}'));
    const deps = findField(afterSelector, 'dependencies', '[', ']');
    const template = extractTemplate(block);
    const styles = extractStyleBody(block);
    const metadataStrings = stringsFrom(block);
    const knownTag = /^(?:nv-|igo-|gfn-|app-|mat-|cdk-)[a-z0-9-]+$/;
    const candidateTags = [...new Set(metadataStrings.filter(v => knownTag.test(v) && v !== name))];
    const events = new Set();
    for (const m of block.matchAll(/(?:bIt|mxI)\("([^"]+)"/g)) events.add(m[1]);
    const hostEvents = new Set();
    const templateEvents = new Set();
    const hostStart = block.indexOf('hostBindings:function');
    const templateStart = block.indexOf('template:function');
    if (hostStart >= 0) {
      const hostEnd = templateStart > hostStart ? templateStart : block.length;
      for (const m of block.slice(hostStart, hostEnd).matchAll(/bIt\("([^"]+)"/g)) hostEvents.add(m[1]);
    }
    if (template !== null) {
      for (const m of template.matchAll(/(?:bIt|mxI)\("([^"]+)"/g)) templateEvents.add(m[1]);
    }
    const cssClasses = new Set(), cssVars = new Set();
    let styleText = '';
    if (styles !== null) {
      for (const item of topLevelItems(styles)) {
        const value = readString(item);
        if (value !== null) styleText += value + '\n';
      }
      for (const m of styleText.matchAll(/\.([A-Za-z_][A-Za-z0-9_-]*)/g)) cssClasses.add(m[1]);
      for (const m of styleText.matchAll(/var\(--([A-Za-z0-9_-]+)/g)) cssVars.add(m[1]);
    }

    components.push({
      selector: name, family: family(name),
      inputs: inputs.map(x => ({name:x.name, alias:readString(x.alias)})),
      outputs: outputs.map(x => ({name:x.name, alias:readString(x.alias)})),
      standalone: /standalone:!0/.test(block),
      hostBindings: /hostBindings:function/.test(block),
      viewQuery: /viewQuery:function/.test(block),
      dependencyCount: deps === null ? null : topLevelItems(deps).length,
      candidateTags, childComponents: [], materialDependencies: [],
      events: [...events].sort(),
      hostEvents: [...hostEvents].sort(),
      templateEvents: [...templateEvents].sort(),
      styleRuleCount: (styleText.match(/\{/g) || []).length,
      styleClasses: [...cssClasses].sort(),
      styleVariables: [...cssVars].sort(),
      hasTemplate: template !== null,
      bundle: path.basename(file)
    });
  }
  return {source, components, selectorMetadataCount:positions.length};
}

function mdCell(values) {
  return values && values.length ? values.map(v => tick + v + tick).join(', ') : '—';
}

function main() {
  const files = fs.readdirSync(BUNDLE_DIR)
    .filter(name => /^(main|[0-9]+)\.[a-f0-9]+\.js$/.test(name))
    .sort((a,b) => a === 'main' ? -1 : b === 'main' ? 1 : a.localeCompare(b))
    .map(name => path.join(BUNDLE_DIR, name));
  if (!files.length) throw new Error('No application bundles found');

  const all = [], provenance = [];
  for (const file of files) {
    const result = extractComponentRecords(file);
    all.push(...result.components);
    provenance.push({
      file:path.basename(file),
      bytes:Buffer.byteLength(result.source),
      sha256:crypto.createHash('sha256').update(result.source).digest('hex'),
      componentDefinitions:result.components.length,
      selectorMetadataBlocks:result.selectorMetadataCount
    });
  }

  const byName = new Map();
  for (const c of all) {
    if (!byName.has(c.selector)) byName.set(c.selector, []);
    byName.get(c.selector).push(c);
  }
  const components = [];
  for (const [selector, occurrences] of byName) {
    const chosen = occurrences[0];
    const merged = Object.assign({}, chosen);
    merged.occurrences = occurrences.length;
    merged.bundles = [...new Set(occurrences.map(x => x.bundle))];
    for (const field of ['inputs','outputs','childComponents','materialDependencies','events','hostEvents','templateEvents','styleClasses','styleVariables']) {
      if (field === 'inputs' || field === 'outputs') {
        merged[field] = [...new Map(occurrences.flatMap(x => x[field]).map(x => [x.name, x])).values()];
      } else {
        merged[field] = [...new Set(occurrences.flatMap(x => x[field]))].sort();
      }
    }
    components.push(merged);
  }
  components.sort((a,b) => a.selector.localeCompare(b.selector));

  const definedSelectors = new Set(components.map(c => c.selector));
  for (const c of components) {
    const candidates = c.candidateTags || [];
    c.childComponents = [...new Set(candidates.filter(v =>
      definedSelectors.has(v) && /^(?:nv-|igo-|gfn-|app-)/.test(v) && v !== c.selector
    ))].sort();
    c.materialDependencies = [...new Set(candidates.filter(v =>
      definedSelectors.has(v) && /^(?:mat-|cdk-)/.test(v)
    ))].sort();
    delete c.candidateTags;
  }

  const productFamilies = new Set(['NVIDIA native','In-Game Overlay','GeForce NOW','Application shell']);
  const product = components.filter(c => productFamilies.has(c.family));
  const selectorMetadataCount = provenance.reduce((sum, item) => sum + item.selectorMetadataBlocks, 0);
  const skippedAttributeMetadataCount = selectorMetadataCount - all.length;
  const reverse = {};
  for (const c of components) for (const child of c.childComponents) {
    if (!reverse[child]) reverse[child] = [];
    reverse[child].push(c.selector);
  }
  for (const key of Object.keys(reverse)) reverse[key].sort();

  const familyStats = {};
  for (const c of components) familyStats[c.family] = (familyStats[c.family] || 0) + 1;
  const json = {
    generatedAt:new Date().toISOString(),
    source:'Compiled Angular bundles in NEXT Overlay/Frontend/osc; static metadata only',
    provenance, selectorMetadataCount, definitionCount:all.length,
    skippedAttributeMetadataCount,
    uniqueSelectorCount:components.length,
    productSpecificCount:product.length,
    familyCounts:familyStats,
    components, referencedBy:reverse
  };
  fs.writeFileSync(JSON_OUT, JSON.stringify(json, null, 2) + '\n', 'utf8');

  const lines = [
    '# NEXT Overlay — Component Architecture',
    '',
    '> Static analysis of compiled Angular component metadata. This report records public-facing component contracts, template composition signals, style hooks and event bindings. It does not reconstruct or reproduce original TypeScript source.',
    '',
    '- Generated: ' + json.generatedAt,
    '- Selector metadata blocks scanned: **' + selectorMetadataCount + '**',
    '- Element/component selector definitions extracted: **' + all.length + '**',
    '- Attribute-only selector metadata blocks omitted from the element catalog: **' + skippedAttributeMetadataCount + '**',
    '- Unique element selectors: **' + components.length + '**',
    '- Application component families: **' + product.length + '**',
    '',
    '## Bundle provenance',
    '',
    '| Bundle | Bytes | SHA-256 | Selector metadata | Element selectors |',
    '|---|---:|---|---:|---:|'
  ];
  for (const b of provenance) lines.push('| ' + tick + b.file + tick + ' | ' + b.bytes.toLocaleString('en-US') + ' | ' + tick + b.sha256 + tick + ' | ' + b.selectorMetadataBlocks + ' | ' + b.componentDefinitions + ' |');

  lines.push('', '## Component family counts', '', '| Family | Components |', '|---|---:|');
  for (const [k,v] of Object.entries(familyStats).sort((a,b)=>a[0].localeCompare(b[0]))) lines.push('| ' + k + ' | ' + v + ' |');

  lines.push('', '## Application component contracts', '',
    'Child references are inferred from component template/constant metadata. They show composition candidates, not necessarily every runtime branch. Event names are compiled Angular event instructions; they are not a guarantee that a given user action is currently enabled.',
    '');
  for (const familyName of ['NVIDIA native','In-Game Overlay','GeForce NOW','Application shell']) {
    const rows = product.filter(c=>c.family===familyName);
    lines.push('### ' + familyName, '',
      '| Component | Inputs | Outputs | Composed children | Material/CDK | Event bindings | Style hooks |',
      '|---|---|---|---|---|---|---|');
    for (const c of rows) {
      const styles = 'classes ' + c.styleClasses.length + '; vars ' + c.styleVariables.length + '; rules ' + c.styleRuleCount;
      lines.push('| ' + tick + c.selector + tick + ' | ' + mdCell(c.inputs.map(x=>x.name)) + ' | ' + mdCell(c.outputs.map(x=>x.name)) + ' | ' + mdCell(c.childComponents) + ' | ' + mdCell(c.materialDependencies) + ' | ' + mdCell(c.events) + ' | ' + styles + ' |');
    }
    lines.push('');
  }

  lines.push('## Reverse composition index', '',
    'This index answers which component templates reference a given component selector.',
    '');
  for (const [child,parents] of Object.entries(reverse).sort((a,b)=>a[0].localeCompare(b[0]))) {
    lines.push('- ' + tick + child + tick + ' <- ' + parents.map(x=>tick+x+tick).join(', '));
  }

  lines.push('', '## High-value reuse candidates', '',
    '| Component | Contract / behavior evidence | Recommendation |',
    '|---|---|---|',
    '| nv-item-button | Navigation/action row; icon, title, subtitle, disabled, tooltip, chevron, focus and geometry inputs; click outputs | Reuse for native menu/settings rows before replacing visually |',
    '| nv-input | Text, length, readonly/disabled and placeholder inputs; text/string/focus/blur outputs | Reuse for form fields; wrap only to standardize labels/validation |',
    '| nv-dropdown | Selection input/output; template references matMenu and CDK focus monitor | Reuse for menus where its selection semantics match |',
    '| nv-slider / nv-hig-slider | Value/range/ticks/step plus focus, pointer and keyboard event handling | Reuse for sliders; do not substitute CSS-only tracks |',
    '| nv-hig-dialog / nv-hig-three-quarter-sheet | Data input and action outputs; focus trap/spatial-navigation markers | Reuse for dialogs and action sheets where contracts match |',
    '| nv-hig-sidebar / nv-sidebar | Navigation collections, router outlets, focus restoration and route transitions | Preserve as navigation shell; customize via inputs/tokens first |',
    '| mat-* | Angular Material implementation primitives used by NVIDIA templates | Use within existing Angular component context; not as a standalone React/Web Component library |',
    '',
    '## Interaction and ownership rules',
    '',
    '- nv-igo is the IGO root overlay composition. Static template evidence shows notifier, grid, sidebar, OSD and input-control regions. Root CSS is full-viewport and pointer-transparent; interactive child regions must explicitly own pointer input.',
    '- nv-sidebar owns the app bar and nested router outlets, including the named centerPane outlet. It uses spatial-navigation/focus capture helpers and a fixed native sidebar width that changes in TV mode.',
    '- Preserve Angular outputs and two-way form updates together. For example, igo-notifications uses both ngModelChange and change; wiring only one may leave model and service state inconsistent.',
    '- Preserve keyboard, pointer, gamepad/spatial-navigation and focus semantics as a unit. Do not infer that a visible control is usable from markup alone.',
    '- Keep GeForce NOW (gfn-*) web components separate from IGO (igo-*) overlay components. They share bundle/build infrastructure but are different UI domains.',
    '- Keep mat-* and cdk-* as dependencies of the Angular UI. They are not a drop-in library for a different framework.',
    '- The bundle has no adjacent .map or TypeScript source in this project folder. Exact original source, source-level names and comments are not recoverable here.',
    '- Static extraction can describe metadata and composition; live CEF tests are still required for actual focus, hit-testing, animation, keyboard routing and host behavior.',
    '',
    '## Next implementation boundary',
    '',
    'Recommended Custom UI architecture is a wrapper/composition layer over native NVIDIA components, not a wholesale replacement of the underlying Angular application:',
    '',
    '1. Theme layer: scoped CSS custom properties and page-level style namespaces; avoid global changes to Material/IGO geometry.',
    '2. Component wrappers: typed adapters around selected nv-* controls that normalize project-specific labels, state and styling while preserving native outputs.',
    '3. Feature composition: project-owned page components composed from native controls, rather than modifying the vendor bundle.',
    '4. Input adapter: explicit mapping for pointer, keyboard, gamepad/spatial navigation and CEF host focus; do not let a visual wrapper swallow native events.',
    '5. State/API adapter: keep IPC, persistent events and host commands outside presentational components; expose explicit loading/available/error state.',
    '',
    '## Validation status',
    '',
    '- Completed: static metadata scan, Inputs/Outputs, child-selector references, Material/CDK references, Angular event instruction names and embedded style-hook summaries.',
    '- Not completed: live CEF UI interaction, exhaustive route tracing, keyboard/gamepad regression, pointer hit-testing, accessibility review, rendering comparison, Build staging or deployment.',
    ''
  );

  fs.writeFileSync(MD_OUT, lines.join('\n'), 'utf8');
  console.log(JSON.stringify({
    markdown:MD_OUT, json:JSON_OUT,
    definitions:all.length, uniqueSelectors:components.length, productSpecific:product.length,
    familyCounts:familyStats,
    compositionEdges:Object.values(reverse).reduce((n,x)=>n+x.length,0),
    componentsWithChildren:components.filter(c=>c.childComponents.length).length,
    componentsWithOutputs:components.filter(c=>c.outputs.length).length,
    componentsWithEvents:components.filter(c=>c.events.length).length,
    componentsWithStyles:components.filter(c=>c.styleClasses.length||c.styleVariables.length).length,
    reportLines:lines.length
  }, null, 2));
}

if (require.main === module) main();
module.exports = {extractComponentRecords, family};
