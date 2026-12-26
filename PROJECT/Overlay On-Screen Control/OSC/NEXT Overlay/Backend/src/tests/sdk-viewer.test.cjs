'use strict';
const {test}=require('node:test');
const assert=require('node:assert/strict');
const fs=require('node:fs'),vm=require('node:vm'),path=require('node:path');
const src=fs.readFileSync(path.join(__dirname,'../Module/NativeUI/dev-playground.js'),'utf8');
function setup(fetch){
    const ctx={fetch,AbortController,setTimeout,clearTimeout,__CRIMSON_CONFIG__:{nativeUiPlayground:true}};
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
    await wait(30);assert.deepEqual(events,[live]);assert.equal(calls,2);
    ui.cancel(id);await wait(540);assert.equal(calls,2);
});
test('unavailable Viewer clears FPS and utilization, even after a good poll',async t=>{
    let calls=0;
    const ui=setup(async()=>({ok:++calls===1,json:async()=>live}));
    const events=[];
    const id=ui.subscribe(s=>events.push(s));t.after(()=>ui.cancel(id));
    await ui.call('EnablePerfStatsNotification',{isEnable:true});
    await wait(610);
    assert.equal(events[0].fps,121);
    assert.equal(events[1].available,false);assert.equal(events[1].fps,undefined);
    assert.equal(events[1].gpusPerfStats[0].gpuUtil,undefined);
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
