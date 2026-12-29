'use strict';
const {test}=require('node:test'),assert=require('node:assert/strict'),fs=require('node:fs'),path=require('node:path'),vm=require('node:vm');
const manifest=require('../Module/NativeUI/native-overlay-edits.json');
const source=manifest.edits.find(e=>e.label==='NEXT shortcuts shared native cache and coalesced snapshot').replacement;
const methods=source.slice(0,source.indexOf('getAllHotkeys(){'));
const names={OpenIGO:'OpenIGO',DVRSave:'DVRSave'};
function setup(){
 let fetches=0,settle;
 const window={fetch:async (url,opts)=>{fetches++;assert.equal(url,'/__crimson/ShareServer/GetHotkeyShortcuts');assert.deepEqual(JSON.parse(opts.body).hotkeys,Object.values(names));return await new Promise(resolve=>settle=resolve)}};
 const Service=vm.runInNewContext('(class {constructor(){this.hotkeyList={};this.systemInfoService={getDeviceOSType:()=>({subscribe:({next})=>next("Windows")})}}'+methods+'})',{E:names,window});
 return {service:new Service(),count:()=>fetches,respond:values=>settle({ok:true,json:async()=>({shortcuts:values})})};
}
test('Settings warms only one read, page shares in-flight work, and later Settings refresh replaces confirmed cache',async()=>{
 const f=setup();const a=f.service.nextWarmShortcuts(),b=f.service.nextRefreshShortcuts();assert.equal(a,b);assert.equal(f.count(),1);assert.equal(f.service.nextShortcutDeviceOS,'Windows');f.respond({OpenIGO:[18,90],DVRSave:[18,120]});assert.equal(await a,true);assert.deepEqual(Array.from(f.service.hotkeyList.OpenIGO),[18,90]);const refresh=f.service.nextWarmShortcuts();assert.equal(f.count(),2);assert.deepEqual(Array.from(f.service.hotkeyList.OpenIGO),[18,90]);f.respond({OpenIGO:[17,88],DVRSave:[18,120]});assert.equal(await refresh,true);assert.deepEqual(Array.from(f.service.hotkeyList.OpenIGO),[17,88]);
});
test('invalid or racing snapshots never replace the confirmed values',async()=>{
 const f=setup();f.service.hotkeyList.OpenIGO=[18,90];const first=f.service.nextRefreshShortcuts();f.respond({OpenIGO:[17,88]});assert.equal(await first,false);assert.deepEqual(Array.from(f.service.hotkeyList.OpenIGO),[18,90]);const next=f.service.nextRefreshShortcuts();f.service.nextShortcutRevision=1;f.service.hotkeyList.OpenIGO=[18,88];f.respond({OpenIGO:[18,90],DVRSave:[18,120]});assert.equal(await next,false);assert.deepEqual(Array.from(f.service.hotkeyList.OpenIGO),[18,88]);
});
test('actual Settings lifecycle warms, Shortcuts consumes cache and preserves native capture lease',()=>{
 assert.match(manifest.edits.find(e=>e.label==='NEXT warm keyboard shortcuts when entering Settings').replacement,/ngOnInit.*nextWarmShortcuts/);
 assert.match(manifest.edits.find(e=>e.label==='NEXT shortcut page renders cache and follows in-flight refresh').replacement,/nextApplyShortcutCache.*nextShortcutRead/);
 assert.match(manifest.edits.find(e=>e.label==='NEXT skip async shortcut refresh for destroyed page').replacement,/blockAllHotkeys\(!1\)/);
});
test('shortcut page renders before capture acknowledgement and refuses writes while pending',()=>{
 const init=manifest.edits.find(e=>e.label==='NEXT shortcuts first frame independent of capture lease').replacement;
 let ack,base=0,activated=0;
 class Base{ngOnInit(){base++}}
 const Page=vm.runInNewContext('(class extends Base{'+init+'})',{Base,P:{Q:()=>()=>{}}});
 const page=new Page();page.featureSupportService={isGFEMode:()=>true};page.hotkeyService={nextShortcutDeviceOS:'Windows',blockAllHotkeys:()=>({pipe(){return this},subscribe(fn){ack=fn}})};page.init=()=>{activated++};page.ngOnInit();
 assert.equal(base,1);assert.equal(activated,1);assert.equal(page.renderTemplate,true);assert.equal(page.nextLeaseReady,false);ack(false);assert.equal(page.nextLeaseReady,false);ack(true);assert.equal(page.nextLeaseReady,true);
 assert.match(manifest.edits.find(e=>e.label==='NEXT shortcuts visible editor inert pending actual lease').replacement,/inert.*nextLeaseReady/);
 assert.match(manifest.edits.find(e=>e.label==='NEXT shortcut edit blocked before lease acknowledgement').replacement,/if\(!this.nextLeaseReady\|\|!Te.length\)/);
});
