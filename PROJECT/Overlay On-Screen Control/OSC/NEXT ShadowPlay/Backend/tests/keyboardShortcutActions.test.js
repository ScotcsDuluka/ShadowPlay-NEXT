'use strict';
const test=require('node:test');
const assert=require('node:assert/strict');
const fs=require('node:fs');
const path=require('node:path');

function escapeRegExp(text){return text.replace(/[.*+?^${}()|[\]\\]/g,'\\$&');}

test('NVIDIA Keyboard shortcuts page keeps its styling scoped to the route',()=>{
 // The compact fixed-size side-button override (184x46) was retired by the
 // 2026-10-28 preferences flex rework; the Back/Reset controls now use native
 // NVIDIA sizing. The protective intent is that styling stays scoped to the
 // keyboard shortcuts route instead of leaking into other preferences pages.
 const css=fs.readFileSync(path.join(__dirname,'../osc/Module/Base/UI/preferences.css'),'utf8');
 const route='body[data-nv-route="preferences-keyboard-shortcuts"]';
 for(const rule of [route+' .preferences-root-panel',
                    route+' .keyboard-shortcuts-item-container',
                    route+' .keyboard-shortcuts-block']){
  assert(css.includes(rule),'missing scoped rule: '+rule);
 }
 assert(new RegExp(escapeRegExp(route)+' \\.keyboard-shortcuts-item-container \\{\\s*flex:\\s*1 1 auto !important')
   .test(css),'item container must fill the route panel without forcing fixed sizes');
 assert(!css.includes(route+' .osc-side-buttons'),
   'no page-wide side-button override may leak native NVIDIA button sizing');
});
