'use strict';
const test=require('node:test'),assert=require('node:assert/strict'),fs=require('node:fs'),path=require('node:path');
const css=fs.readFileSync(path.join(__dirname,'../osc/Module/MainMenu/NVIDIA/main-menu-live.css'),'utf8');
test('Customize keeps the NVIDIA top bar visible; motion hides it only for the topAnimation entrance',()=>{
 // The dedicated nv-live-layout-editing top-bar override was retired with the
 // 2026-11-03 motion gating: during preparing, hiding is owned solely by the
 // gated rule, so Customize never hides the bar and native clicks stay intact.
 const motion=fs.readFileSync(path.join(__dirname,'../osc/Module/Overlay/Motion/osc-motion.css'),'utf8');
 const hides=motion.match(/nv-motion-preparing[^{}]*nv-osc-top-bar[^{}]*\{opacity:0!important\}/g)||[];
 assert.equal(hides.length,1,'exactly one preparing-phase top-bar hiding rule');
 assert.match(hides[0],/\.nv-motion-topAnimation/,'top-bar hiding is gated to the topAnimation mode');
 const js=fs.readFileSync(path.join(__dirname,'../osc/Module/MainMenu/NVIDIA/main-menu-live.js'),'utf8');
 assert.match(js,/function editingMotion\(enabled\)\{var doc=\$document&&\$document\[0\],classes=doc&&doc\.documentElement&&doc\.documentElement\.classList;if\(classes\)classes\[enabled\?'add':'remove'\]\('nv-live-layout-editing'\);/);
 assert.doesNotMatch(js,/nv-motion-topAnimation/,'the live editor never forces the topAnimation mode');
});
test('Top bar belongs to NVIDIA and the editor panel keeps a fixed stacking slot',()=>{
 assert.match(css,/\.nv-live-editor\{[^}]*z-index:\s*70/,'editor panel keeps its stacking slot below the native band');
 assert.match(css,/\.nv-live-editor\{[^}]*background:#24292c/,'editor panel is a solid NVIDIA surface, not a transparent overlay');
});
