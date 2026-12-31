'use strict';
const test=require('node:test');
const assert=require('node:assert/strict');
const fs=require('node:fs'),path=require('node:path'),vm=require('node:vm');
const root=path.resolve(__dirname,'../../..');
const manifest=require('../Module/NativeUI/native-overlay-edits.json');let bundle=fs.readFileSync(path.join(root,'Frontend/osc',manifest.vendorFile),'utf8');for(const edit of manifest.edits){assert.equal(bundle.split(edit.anchor).length,2,edit.label);bundle=bundle.replace(edit.anchor,()=>edit.replacement)}
const map=require('../Module/NativeUI/native-screenshot-mode.cjs').copy;
function boot(){
 const start='{path:"screenshot-mode",component:', a=bundle.indexOf(start)+start.length;
 const b=bundle.indexOf(',data:{level:2}},{path:"debug"',a); assert.ok(a>=start.length&&b>a);
 const calls=[]; const nav=[];
 class Base{constructor(){this.route={parent:{}};this.navigationService={navigate:(...a)=>nav.push(a)}}bar(v){this.title=v}ngOnInit(){}}
 const sandbox={r:Base,i:{VBU:x=>x,Vt3:0},f:{jby:{settings:'settings'}},l:{},ra:{},m:{},Be:{},window:{cefQuery:q=>{calls.push(q)}}};
 const Page=vm.runInNewContext(bundle.slice(a,b),sandbox);
 const page=new Page();page.ngOnInit();
 return {page,calls,nav,respond:(x)=>calls.at(-1).onSuccess(JSON.stringify(x))};
}
test('native settings order follows Files/Storage before section divider',()=>{
 const start=bundle.indexOf('selectors:[["igo-settings"]]'),p=bundle.slice(start,start+7000);
 const a=p.indexOf('(11,E,1,1,"nv-item-button",11)'), b=p.indexOf('i.j41(19,"nv-item-button",26)'), d=p.indexOf('i.DNE(12,g,1,0,"nv-divider",7)');
 assert.ok(a>=0&&b>a&&d>b);assert.match(p,/titleString","Screenshot Mode"/);
});
test('uses original native nv-dropdown and no write when provider unavailable',()=>{
 const {page,calls,respond}=boot();assert.equal(page.busy,true);assert.equal(page.title,'Screenshot Mode');
 assert.equal(JSON.parse(calls[0].request).method,'GetScreenshotSettings');respond({configKnown:false});assert.equal(page.modeKnown,false);page.nextModeChanged(1);assert.equal(calls.length,1);assert.match(page.detail,/unavailable/);
});
test('settings change only via authoritative revision and response',()=>{
 const {page,calls,respond}=boot();respond({configKnown:true,mode:'native',revision:8});assert.equal(page.modeIndex,0);page.nextModeChanged(1);
 assert.deepEqual(JSON.parse(calls[1].request).payload,{mode:'windows',expectedRevision:8});assert.equal(page.modeIndex,0);assert.equal(page.busy,true);
 respond({configKnown:true,mode:'windows',revision:9});assert.equal(page.modeIndex,1);assert.equal(page.modeRevision,9);
 page.nextModeChanged(8);page.nextModeChanged(1);assert.equal(calls.length,2);
});
test('failed write re-reads, never fabricated selected mode',()=>{
 const {page,calls,respond}=boot();respond({configKnown:true,mode:'native',revision:1});page.nextModeChanged(1);calls[1].onFailure();assert.equal(calls.length,3);assert.equal(JSON.parse(calls[2].request).method,'GetScreenshotSettings');
 respond({configKnown:true,mode:'native',revision:1});assert.equal(page.modeIndex,0);
});
test('32 supported languages have explicit nonempty clipboard hint',()=>{
 const locales='ar_SA bg_BG cs_CZ da_DK de_DE el_GR en_GB en_US es_ES es_MX fi_FI fr_FR hr_HR hu_HU it_IT ja_JP ko_KR nb_NO nl_NL pl_PL pt_BR pt_PT ro_RO ru_RU sk_SK sl_SI sv_SE th_TH tr_TR uk_UA zh_CN zh_TW'.split(' ');
 assert.deepEqual(Object.keys(map).sort(),locales.sort());for(const k of locales){assert.match(map[k],/Ctrl\+V|Strg\+V/);assert.ok(map[k].length>12)}
});
test('native notifier clipboard subtitle is explicit proof only, original Gallery thumbnail kept',()=>{
 assert.match(bundle,/this\.notifierService\.show\(U\.Ed\.ScreenshotSaved,"",A\.captureSaved\.clipboardCopied===!0\?"NEXT_SCREENSHOT_CLIPBOARD_COPIED":"","",\$\)/);
 assert.match(bundle,/this\.nextScreenshotCard=ae\.selection===10&&ae\.arg2==="NEXT_SCREENSHOT_CLIPBOARD_COPIED"&&!!ae\.thumb/);
 assert.match(bundle,/Ct\.notifierIconPath/);assert.match(bundle,/Ct\.nextGpuCard\|\|Ct\.nextScreenshotCard/);
});

test('failure warnings use native warning icon and 32 explicit language strings',()=>{
 const failure=require('../Module/NativeUI/native-screenshot-mode.cjs').failure;
 assert.deepEqual(Object.keys(failure).sort(),Object.keys(map).sort());
 for(const v of Object.values(failure)){assert.equal(v.length,2);assert.ok(v.every(x=>x.length>5&&x.replace(/\?/g,'').length>5))}
 assert.match(bundle,/"id":113,"icon":"warning","iconColor":"icon-warning"/);
 assert.match(bundle,/ae.nextScreenshotFailure==="monitor_disconnected"\?1:0/);
});
