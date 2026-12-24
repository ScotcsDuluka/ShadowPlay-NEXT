'use strict';
const fs = require('fs');
const path = require('path');
const crypto = require('crypto');

const OVERLAY_ROOT = path.resolve(__dirname, '../../..');
const OSC = path.join(OVERLAY_ROOT, 'Frontend', 'osc');
const OUTPUT_DIR = path.join(OVERLAY_ROOT, 'Loacl-Only');
const JSON_OUT = path.join(OUTPUT_DIR, 'theme-tokens.json');
const MD_OUT = path.join(OUTPUT_DIR, 'THEME-TOKENS.md');

function classify(name) {
  if (/^(mat|mdc)-/.test(name)) return 'Angular Material / MDC';
  if (/^(primary|accent|warn|secondary)-/.test(name)) return 'Core palette';
  if (name.startsWith('hig-')) return 'NVIDIA HIG';
  if (name.startsWith('nv-')) return 'NVIDIA controls';
  if (name.startsWith('osc-')) return 'Overlay / notifier';
  if (/^(sidebar|geometry|rwd)-/.test(name)) return 'Layout / geometry';
  if (/^(gallery|folderbrowser|gassist|filter|main-menu|preview|game|photo|hud|lt-|rt-)/.test(name)) return 'Feature surface';
  if (name.startsWith('font-')) return 'Typography';
  return 'Other';
}

function scan(file) {
  const source = fs.readFileSync(file, 'utf8');
  const values = new Map();
  const re = /--([A-Za-z0-9_-]+)\s*:\s*([^;}]+)/g;
  let m;
  while ((m = re.exec(source))) {
    const name = m[1];
    const value = m[2].trim();
    if (!values.has(name)) values.set(name, new Set());
    values.get(name).add(value);
  }
  return {
    file:path.basename(file),
    bytes:Buffer.byteLength(source),
    sha256:crypto.createHash('sha256').update(source).digest('hex'),
    values
  };
}

function main() {
  const indexPath = path.join(OSC, 'index.html');
  const styleName = fs.readdirSync(OSC).find(x => /^styles\.[a-f0-9]+\.css$/.test(x));
  if (!fs.existsSync(indexPath) || !styleName) throw new Error('index.html or styles bundle missing');
  const scans = [scan(indexPath), scan(path.join(OSC, styleName))];
  const all = new Map();
  for (const result of scans) {
    for (const [name, vals] of result.values) {
      if (!all.has(name)) all.set(name, {name, family:classify(name), declarations:{}});
      all.get(name).declarations[result.file] = [...vals];
    }
  }
  const tokens = [...all.values()].sort((a,b)=>a.family.localeCompare(b.family)||a.name.localeCompare(b.name));
  const familyCounts = {};
  for (const t of tokens) familyCounts[t.family] = (familyCounts[t.family]||0)+1;
  const indexOnly = scans[0].values.size;
  const styleOnly = scans[1].values.size;
  const json = {
    generatedAt:new Date().toISOString(),
    sourceFiles:scans.map(x=>({file:x.file,bytes:x.bytes,sha256:x.sha256,uniqueTokens:x.values.size})),
    uniqueTokenCount:tokens.length,
    indexTokenCount:indexOnly,
    stylesheetTokenCount:styleOnly,
    familyCounts,
    tokens
  };
  fs.writeFileSync(JSON_OUT, JSON.stringify(json,null,2)+'\n','utf8');

  const tick = String.fromCharCode(96);
  const lines = [
    '# NEXT Overlay — Theme Token Inventory',
    '',
    '> Generated from the inline theme variables in osc/index.html and the compiled stylesheet. This is a token map, not a guarantee that every token is safe to override globally.',
    '',
    '- Generated: ' + json.generatedAt,
    '- Unique token names across both files: **' + tokens.length + '**',
    '- Tokens in index.html: **' + indexOnly + '**',
    '- Tokens in compiled stylesheet: **' + styleOnly + '**',
    '',
    '## Source files',
    '',
    '| File | Bytes | SHA-256 | Unique tokens |',
    '|---|---:|---|---:|'
  ];
  for (const s of scans) lines.push('| ' + tick + s.file + tick + ' | ' + s.bytes.toLocaleString('en-US') + ' | ' + tick + s.sha256 + tick + ' | ' + s.values.size + ' |');

  lines.push('', '## Token families', '', '| Family | Unique tokens |', '|---|---:|');
  for (const [k,v] of Object.entries(familyCounts).sort((a,b)=>a[0].localeCompare(b[0]))) lines.push('| ' + k + ' | ' + v + ' |');

  lines.push('', '## Token values', '',
    'When a token is declared in both files, both values are shown. CSS cascade and selector scope determine the effective value at runtime.',
    '');
  for (const familyName of Object.keys(familyCounts).sort()) {
    lines.push('### ' + familyName, '', '| Token | index.html | Compiled stylesheet |', '|---|---|---|');
    for (const token of tokens.filter(t=>t.family===familyName)) {
      const indexValue = token.declarations['index.html'] || [];
      const styleValue = token.declarations[styleName] || [];
      lines.push('| ' + tick + token.name + tick + ' | ' + (indexValue.join(' / ') || '—') + ' | ' + (styleValue.join(' / ') || '—') + ' |');
    }
    lines.push('');
  }

  lines.push('## Safe customization guidance', '',
    '- Prefer a dedicated wrapper/root class for a custom theme and override only the token subset used by the target component family.',
    '- Core palette tokens (primary/accent/warn/secondary) are broad semantic inputs. Changing them may affect many Angular Material and NVIDIA controls at once.',
    '- NVIDIA HIG tokens (hig-*) and layout/geometry tokens (sidebar-*, geometry-*, rwd-*) can change spacing, hit areas and navigation layout; change only after visual and input regression checks.',
    '- mat-* and mdc-* tokens are implementation-level Angular Material/MDC tokens. Prefer component-scoped NVIDIA tokens where available.',
    '- Avoid global rules for mat-*, cdk-* or .nv-* when a wrapper-level custom property can achieve the same visual change.',
    '- Preserve focus/hover/disabled states and contrast; a theme is incomplete if it changes only the default state.',
    '- This inventory does not inspect computed styles in a live CEF instance. Runtime precedence, theme switching and dynamic host classes remain unverified.',
    ''
  );

  fs.writeFileSync(MD_OUT, lines.join('\n'), 'utf8');
  console.log(JSON.stringify({
    markdown:MD_OUT,json:JSON_OUT,
    uniqueTokenCount:tokens.length,indexTokenCount:indexOnly,stylesheetTokenCount:styleOnly,
    familyCounts,reportLines:lines.length
  },null,2));
}

if (require.main === module) main();
module.exports = {scan,classify};
