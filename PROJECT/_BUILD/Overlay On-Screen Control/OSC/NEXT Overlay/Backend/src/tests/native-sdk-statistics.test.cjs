'use strict';
const {test}=require('node:test');
const assert=require('node:assert/strict');
const fs=require('node:fs'),path=require('node:path'),vm=require('node:vm');
const source=fs.readFileSync(path.join(__dirname,'../Module/NativeUI/dev-playground.js'),'utf8');
function load(saved=new Map(),document){
    const calls=[],rules=[];
    if(document===undefined)document={createElement:()=>({}),head:{appendChild:s=>rules.push(s)}};
    const ctx={__CRIMSON_CONFIG__:{nativeUiPlayground:true},setTimeout,clearTimeout,
        document,
        localStorage:{getItem:k=>saved.get(k),setItem:(k,v)=>saved.set(k,v)},
        fetch:async(url,options)=>{
            calls.push({url,...options});
            return {ok:true,json:async()=>({sent:true,pawnio:'absent'})};
        }};
    ctx.window=ctx;
    vm.runInNewContext(source,ctx);
    return {ui:ctx.__nextStatsUi,calls,rules};
}
test('playground tolerates incomplete document mocks',()=>{
    const {ui}=load(new Map(),{});
    assert.doesNotThrow(()=>ui.setFont(1));
});
test('Statistics keeps real zeroes and clears missing or unsupported rows',()=>{
    const {ui}=load(),service={};
    const row={metricId:'cpuPower',value:0};
    ui.visibility(row);assert.equal(row.visible,true);
    assert.equal(ui.changed(service,[row],0),true);
    assert.equal(ui.changed(service,[row],0),false);
    for(const value of [undefined,null,'N/A',-1,NaN]){
        row.value=value;ui.visibility(row);assert.equal(row.visible,false);
    }
    assert.equal(ui.changed(service,[row],0),true);
    row.metricId='mouseLatency';row.value=7;ui.visibility(row);assert.equal(row.visible,false);
});
test('native Custom selection, HUD font and interval persist',async()=>{
    const saved=new Map(),{ui,rules,calls}=load(saved);
    ui.setFont(1);assert.match(rules.at(-1).textContent,/ROGFontsv1\.6-Regular\.ttf/);
    ui.save([{metricId:'gpuTemp',isCustomSelected:true},{metricId:'gpuClock',isCustomSelected:false}]);
    for(let i=0;i<4;i++)await ui.setInterval(i);
    await ui.setInterval(4);
    assert.deepEqual(calls.map(c=>c.body),['250','500','1000','1500']);
    assert.ok(calls.every(c=>c.url==='/__crimson/sdk-interval'&&c.mode==='same-origin'));
    const next=load(saved).ui,data={};next.load(data);
    assert.equal(next.font,1);assert.equal(next.rate,3);
    assert.equal(data.activeMetricSetId,9999);assert.deepEqual([...data.customMetrics],['gpuTemp']);
});
test('Statistics leaves provider management to the native Settings route',()=>{
    const {ui,calls}=load();assert.equal(ui.check,undefined);assert.equal(ui.togglePlugin,undefined);
    assert.equal(calls.some(call=>call.url.includes("plugin")),false);
    const manifest=require('../Module/NativeUI/native-overlay-edits.json');
    const perf=manifest.additionalBundles.flatMap(b=>b.edits).find(e=>e.label==='SDK igo-performance');
    assert.doesNotMatch(perf.replacement,/PawnIO|togglePlugin|__nextStatsUi\.plugin/);
    assert.match(perf.replacement,/Update interval/);
});

test('old RAM selection migrates to GB display with all other preferences preserved',()=>{
    const {ui}=load(new Map([['next.stats.selected',JSON.stringify(['ramUsedMiB','cpuClock'])]])),data={};ui.load(data);
    assert.deepEqual([...data.customMetrics],['cpuClock','ramUsedGiB']);
    const ram=ui.descriptors({CPU:1,GPU:2}).find(x=>x.metricId==='ramUsedGiB');
    assert.equal(ram.unit,'GB');
});
test('ROG font baseline and cross-axis centering are scoped to HUD and retain native sizing',()=>{
    const {ui,rules}=load();ui.setFont(1);const css=rules.at(-1).textContent;
    assert.match(css,/size-adjust:149%;ascent-override:67\.1%;descent-override:22\.1%;line-gap-override:0%/);
    assert.match(css,/nv-performance-overlay \[fxlayout="row"\]\[fxlayoutalign="start end"\]/);
    assert.match(css,/nv-performance-overlay \.metric-info/);
    assert.match(css,/align-items:center!important/);
    assert.match(css,/nv-performance-overlay :is\(\.metric-name,\.metric-value,\.metric-unit\)\{align-self:center!important\}/);
    assert.doesNotMatch(css,/igo-performance|igo-settings/);
    ui.setFont(2);assert.doesNotMatch(rules.at(-1).textContent,/align-items:center|align-self:center/);
    ui.setFont(0);assert.equal(rules.at(-1).textContent,'');
});test('installed CBT exposes real SDK UI but forwards capture and settings to native bridge',()=>{
    const forwarded=[];
    const ctx={__CRIMSON_CONFIG__:{nativeUiPreview:true,nativeUiPlayground:false,nativeSdkStatistics:true},setTimeout,clearTimeout,
        cefQuery:o=>{forwarded.push(JSON.parse(o.request));return 42;},cefQueryCancel:()=>{},
        localStorage:{getItem:()=>null,setItem:()=>{}}};
    ctx.window=ctx;vm.runInNewContext(source,ctx);
    assert.ok(ctx.__nextStatsUi);assert.equal(ctx.__nextPlayground,undefined);
    for(const [module,method] of [['ShareServer','EnableRecord'],['ShareServer','CaptureScreenshot'],['Gallery','SetSettings'],['NvKVStorage','Write']]){
        assert.equal(ctx.cefQuery({request:JSON.stringify({command:'QUERY_IPC_EXTENSION_MESSAGE',module,method,payload:{enable:true}})}),42);
    }
    assert.equal(forwarded.length,4);
});

test('all new measured numeric sensor rows are selectable and hide unsupported readings',()=>{
    const {ui}=load(),types={CPU:1,GPU:2},desc=ui.descriptors(types);
    for(const id of ['cpuBaseClock','cpuEffectiveMHz','cpuCores','cpuThreads','cpuSockets','cpuL2KiB','cpuL3KiB','ramTotalGiB','ramAvailableGiB','vramTotalMiB','sharedUsedMiB','sharedTotalMiB']){
        const row=desc.find(r=>r.metricId===id);assert.ok(row,id);assert.ok(ui.ids.includes(id),id);
        row.value=undefined;ui.visibility(row);assert.equal(row.visible,false,id);
        row.value=0;ui.visibility(row);assert.equal(row.visible,true,id);
    }
});