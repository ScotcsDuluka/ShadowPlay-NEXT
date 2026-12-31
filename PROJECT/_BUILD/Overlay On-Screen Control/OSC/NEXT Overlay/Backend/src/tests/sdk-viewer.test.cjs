'use strict';
const {test}=require('node:test');
const assert=require('node:assert/strict');
const fs=require('node:fs'),vm=require('node:vm'),path=require('node:path');
const src=fs.readFileSync(path.join(__dirname,'../Module/NativeUI/dev-playground.js'),'utf8');
function setup(fetch,extra={}){
    const ctx={fetch,AbortController,setTimeout,clearTimeout,__CRIMSON_CONFIG__:{nativeUiPlayground:true},...extra};
    ctx.window=ctx;
    vm.runInNewContext(src,ctx);
    const request=(method,payload)=>JSON.stringify({command:'QUERY_IPC_EXTENSION_MESSAGE',module:'NvPerfMon',method,payload});
    const call=(method,payload)=>new Promise((ok,bad)=>ctx.cefQuery({
        request:request(method,payload),onSuccess:s=>ok(JSON.parse(s)),onFailure:bad
    }));
    const subscribe=cb=>ctx.cefQuery({persistent:true,request:request('RegisterPerfStatsNotifications'),onSuccess:s=>cb(JSON.parse(s))});
    return {call,subscribe,cancel:id=>ctx.cefQueryCancel(id)};
}
const live={available:true,simulated:false,cpuUtil:8.5,ramUsedMiB:1024,fps:121,frameTime:8.26,
    gpus:[{index:0,name:'One'},{index:1,name:'Two'}],gpusPerfStats:[{gpuIndex:0,gpuUtil:0},{gpuIndex:1,gpuTemp:48}]};
const wait=ms=>new Promise(resolve=>setTimeout(resolve,ms));
test('native GPU inventory and statistics use the same-origin Viewer with two GPUs',async t=>{
    let calls=0;
    const ui=setup(async(url,options)=>{
        assert.equal(url,'/__crimson/sdk-stats');assert.equal(options.method,'POST');
        assert.equal(options.mode,'same-origin');calls++;
        return {ok:true,json:async()=>live};
    });
    assert.deepEqual((await ui.call('GetGpuInfo')).gpus,live.gpus);
    const events=[];
    const id=ui.subscribe(s=>events.push(s));t.after(()=>ui.cancel(id));
    await ui.call('EnablePerfStatsNotification',{isEnable:true,intervalMS:1});
    await wait(30);assert.deepEqual(events,[{...live,ramUsedGiB:1}]);assert.equal(calls,2);
    ui.cancel(id);await wait(540);assert.equal(calls,2);
});
async function until(predicate,timeout=2500){
    const limit=Date.now()+timeout;
    while(!predicate()){
        assert.ok(Date.now()<limit,'Timed out waiting for perf test event');
        await wait(15);
    }
}
test('one unavailable Viewer poll does not clear HUD; valid recovery has fresh values',async t=>{
    let calls=0;
    const ui=setup(async()=>{const n=++calls;return {ok:n!==2,json:async()=>n===1?live:{...live,fps:132}};});
    const events=[];
    const id=ui.subscribe(s=>events.push(s));t.after(()=>ui.cancel(id));
    await ui.call('EnablePerfStatsNotification',{isEnable:true});
    await until(()=>calls>=2);await wait(45);
    assert.deepEqual(events,[{...live,ramUsedGiB:1}]);
    await until(()=>events.length>=2);
    assert.equal(events[1].fps,132);
    assert.ok(events.every(s=>s.available));
});
test('sustained unavailable Viewer clears real values once at four-second expiry and recovers',async t=>{
    let calls=0,now=100;
    const ui=setup(async()=>{const n=++calls;return {ok:n===1||n>=4,json:async()=>n===1?live:{...live,fps:132}};},{performance:{now:()=>now}});
    const events=[];
    const id=ui.subscribe(s=>events.push(s));t.after(()=>ui.cancel(id));
    await ui.call('EnablePerfStatsNotification',{isEnable:true});
    await until(()=>events.length===1);
    now+=4001;
    await until(()=>events.length>=2);
    assert.equal(events[0].fps,121);
    assert.equal(events[1].available,false);assert.equal(events[1].fps,undefined);
    assert.equal(events[1].gpusPerfStats[0].gpuUtil,undefined);
    await until(()=>calls>=3);await wait(45);
    assert.equal(events.length,2);
    await until(()=>events.length>=3);
    assert.equal(events[2].fps,132);
});
test('expiry clears the HUD even while a later Viewer fetch stalls',async t=>{
    let calls=0;
    const ui=setup(async()=>++calls===1?{ok:true,json:async()=>live}:new Promise(()=>{}));
    const events=[];
    const id=ui.subscribe(s=>events.push(s));t.after(()=>ui.cancel(id));
    await ui.call('EnablePerfStatsNotification',{isEnable:true});
    await until(()=>events.length===1);
    await until(()=>events.length===2,5500);
    assert.equal(calls,2);
    assert.equal(events[1].available,false);
    assert.equal(events[1].fps,undefined);
});
test('repeated Enable(true) is idempotent; disabling clears the transient sample grace',async t=>{
    let calls=0;
    const ui=setup(async()=>({ok:++calls===1,json:async()=>live}));
    const events=[];
    const id=ui.subscribe(s=>events.push(s));t.after(()=>ui.cancel(id));
    await ui.call('EnablePerfStatsNotification',{isEnable:true});
    await until(()=>events.length===1);
    await ui.call('EnablePerfStatsNotification',{isEnable:true});
    await wait(30);assert.equal(calls,1);
    await ui.call('EnablePerfStatsNotification',{isEnable:false});
    await ui.call('EnablePerfStatsNotification',{isEnable:true});
    await until(()=>events.length===2);
    assert.equal(events[1].available,false);
});
test('in-flight sample cannot post to a disabled subscription',async t=>{
    let resolve;
    const ui=setup(()=>new Promise(r=>{resolve=r;})),events=[];
    const id=ui.subscribe(s=>events.push(s));t.after(()=>ui.cancel(id));
    await ui.call('EnablePerfStatsNotification',{isEnable:true});
    await ui.call('EnablePerfStatsNotification',{isEnable:false});
    resolve({ok:true,json:async()=>live});await wait(30);
    assert.deepEqual(events,[]);
});

test('system RAM uses the same binary GB and one-decimal rounding as Task Manager without mutating the source sample',async t=>{
    const data={...live,ramUsedMiB:12350.36};const ui=setup(async()=>({ok:true,json:async()=>data}));const events=[];
    const id=ui.subscribe(s=>events.push(s));t.after(()=>ui.cancel(id));
    await ui.call('EnablePerfStatsNotification',{isEnable:true});await wait(35);
    assert.equal(events[0].ramUsedGiB,12.1);assert.equal(events[0].ramUsedMiB,12350.36);assert.equal(data.ramUsedGiB,undefined);
});
test('real RAM total and available use measured total/used without inventing missing totals',async t=>{
 const data={...live,ramUsedMiB:12288,ramTotalMiB:32768,cpuTemp:62,cpuEffectiveMHz:2345};
 const ui=setup(async()=>({ok:true,json:async()=>data}));const events=[],id=ui.subscribe(s=>events.push(s));t.after(()=>ui.cancel(id));
 await ui.call('EnablePerfStatsNotification',{isEnable:true});await wait(40);
 assert.equal(events[0].ramTotalGiB,32);assert.equal(events[0].ramAvailableGiB,20);assert.equal(events[0].cpuTemp,62);assert.equal(events[0].cpuEffectiveMHz,2345);
 assert.equal(data.ramTotalGiB,undefined);
});