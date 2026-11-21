'use strict';
const test=require('node:test'),assert=require('node:assert/strict'),fs=require('node:fs'),path=require('node:path');
const css=fs.readFileSync(path.join(__dirname,'../osc/Module/MainMenu/NVIDIA/main-menu-live.css'),'utf8');

test('Customize editor presents a solid NVIDIA panel rather than a transparent desktop',()=>{
 // The solid-band backdrop ([nv-main-menu-live-editor]::before, #101617,
 // --nv-top-preview-height) was never shipped; the editor owns its own solid
 // surface instead. The full band redesign stays on the customize backlog.
 assert.match(css,/\.nv-live-editor\{[^}]*background:#24292c/,'editor panel carries the solid NVIDIA surface');
 assert.match(css,/\.nv-live-editor\{[^}]*border-top:4px solid #76b900/,'NVIDIA green top border marks the editor');
 assert.doesNotMatch(css,/\[nv-main-menu-live-editor\]::before/,'no unshipped backdrop pseudo-element may be asserted as live');
});

test('the editor never hijacks pointer input from native controls',()=>{
 assert.match(css,/\.nv-live-drag-ghost\{[^}]*pointer-events:none/,'only the drag ghost is pointer-transparent');
 assert.doesNotMatch(css,/html body \.nv-live-editor[^{}]*pointer-events\s*:\s*none/,'the editor panel keeps native hit-testing');
});
