'use strict';
const {test}=require('node:test'),assert=require('node:assert/strict'),fs=require('node:fs'),vm=require('node:vm'),path=require('node:path');
const source=fs.readFileSync(path.join(__dirname,'../Module/NativeUI/dev-playground.js'),'utf8');
const tick=()=>new Promise(r=>setTimeout(r,15));
function boot(enabled=true){const forwarded=[];const ctx={setTimeout,clearTimeout,__CRIMSON_CONFIG__:{nativeUiPlayground:enabled},cefQuery:o=>{forwarded.push(JSON.parse(o.request));o.onSuccess?.('true');return 42;},cefQueryCancel:id=>forwarded.push({cancel:id})};ctx.window=ctx; vm.runInNewContext(source,ctx); const call=(module,method,payload={})=>new Promise((resolve,reject)=>ctx.cefQuery({request:JSON.stringify({command:'QUERY_IPC_EXTENSION_MESSAGE',module,method,payload}),onSuccess:s=>resolve(JSON.parse(s)),onFailure:(c,m)=>reject(Error(m))}));const host=(command,extra={})=>new Promise((resolve,reject)=>ctx.cefQuery({request:JSON.stringify({command,...extra}),onSuccess:s=>resolve(JSON.parse(s)),onFailure:(c,m)=>reject(Error(m))}));return {ctx,call,host,forwarded};}
test('outside exact DEV config simulator does not attach',()=>{const {ctx}=boot(false);assert.equal(ctx.__nextPlayground,undefined);});
test('Record/replay/screenshot state and native capture events are simulated, not forwarded',async()=>{const {ctx,call,forwarded}=boot();const events=[];const id=ctx.cefQuery({persistent:true,request:JSON.stringify({command:'QUERY_IPC_EXTENSION_MESSAGE',module:'ShareServer',method:'RegisterCaptureStateChangeNotifications'}),onSuccess:s=>events.push(JSON.parse(s))});assert.equal((await call('ShareServer','GetInitData')).captureSupported,true);await call('ShareServer','EnableRecord',{enable:true});assert.equal((await call('ShareServer','GetRecordRunningStatus')).status,true);await call('ShareServer','EnableRecord',{enable:false});await call('ShareServer','EnableInstantReplay',{enable:true});await call('ShareServer','SaveInstantReplay');await call('ShareServer','EnableInstantReplay',{enable:false});await call('ShareServer','CaptureScreenshot');await tick();assert.deepEqual(events.map(e=>e.captureMode+':'+e.recordingState),['manual:started','manual:available','dvr:enabled','dvr:started','dvr:saved','dvr:disabled','screenshot:available']);assert.ok(events.every(e=>e.simulated&&e.recordWidth===0&&e.recordHeight===0&&e.recordFramerate===0));assert.equal(ctx.__nextPlayground.snapshot().simulatedCaptures,3);ctx.cefQueryCancel(id);await call('ShareServer','CaptureScreenshot');await tick();assert.equal(events.length,7);assert.deepEqual(forwarded,[]);});
test('native video/audio/FPS and webcam/mic settings read back from sandbox',async()=>{const {call,host,forwarded}=boot();await call('ShareServer','SetInstantReplaySettings',{quality:'Custom',framerate:120,bitrateBps:30000000,replayLengthSeconds:60});assert.equal((await call('ShareServer','GetInstantReplaySettings')).framerate,120);assert.ok((await call('ShareServer','GetSupportedBitratesFramerates')).fpsList.includes(120));await call('ShareServer','SetMicSettings',{volumePercent:57,boostPercent:10});assert.equal((await call('ShareServer','GetMicSettings',{index:0})).volumePercent,57);await call('ShareServer','SetMicMode',{mode:'push-to-talk'});assert.equal((await call('ShareServer','GetMicMode')).mode,'push-to-talk');await call('ShareServer','SetAudioSettings',{systemVolumePercent:43,separateTracks:true});assert.equal((await call('ShareServer','GetAudioSettings')).systemVolumePercent,43);await call('ShareServer','EnableWebcam',{status:true});await call('ShareServer','EnableWebcamPreview',{enable:true});assert.equal((await call('ShareServer','GetWebcamEnable')).status,true);assert.equal((await call('ShareServer','GetWebcamPreviewState')).enabled,true);await host('QUERY_OSC_SET_FPS',{fps:180});assert.equal((await host('QUERY_OSC_GET_FPS')).fps,180);await assert.rejects(host('QUERY_OSC_SET_FPS',{fps:999}));assert.deepEqual(forwarded,[]);});
test('virtual disk paths only; account, game, deletion and external actions are blocked',async()=>{const {call,host,forwarded}=boot();assert.equal((await call('Gallery','GetDriveInfo')).freeSpaceMB,0);assert.equal((await call('Gallery','EnumerateDrives')).drives[0].type,'fixed');await call('Gallery','SetSettings',{settings:{path:'C:\\NEXT-UI-PLAYGROUND\\Temp'}});assert.equal((await call('Gallery','GetSettings')).settings.path,'C:\\NEXT-UI-PLAYGROUND\\Temp');await assert.rejects(call('Gallery','SetSettings',{settings:{path:'C:\\Users\\somebody'}}));await assert.rejects(call('Gallery','RemoveGalleryItem',{file:'C:\\file'}));await assert.rejects(call('NvAccount','OnLogin'));await assert.rejects(call('NvCamera','InsertFilter'));await assert.rejects(host('QUERY_OPEN_DIRECTORY_BROWSER'));assert.equal((await call('ShareServer','GetHighlightsEnable')).enabled,false);assert.deepEqual(forwarded,[]);});
test('real window state and host input path pass to root shim intact',async()=>{const {ctx,host,forwarded}=boot();await host('QUERY_WIN_OPEN_OSC');await host('QUERY_WIN_CLOSE_OSC');const id=ctx.cefQuery({request:JSON.stringify({command:'QUERY_IPC_EXTENSION_MESSAGE',module:'ShareServer',method:'RegisterWindowStateChangeNotifications'}),persistent:true});assert.equal(id,42);ctx.cefQueryCancel(id);assert.equal(forwarded[0].command,'QUERY_WIN_OPEN_OSC');assert.equal(forwarded[1].command,'QUERY_WIN_CLOSE_OSC');assert.equal(forwarded[2].method,'RegisterWindowStateChangeNotifications');assert.equal(forwarded[3].cancel,42);});

test('native performance service receives indexed synthetic GPU and stats without real logging',async()=>{
    const {ctx,call,forwarded}=boot();
    const gpu=await call('NvPerfMon','GetGpuInfo');
    assert.equal(gpu.gpus[0].index,0);
    assert.equal((await call('NvPerfMon','CheckRLASupportedDriver')).driverVersion,0);
    const samples=[];
    const id=ctx.cefQuery({persistent:true,request:JSON.stringify({command:'QUERY_IPC_EXTENSION_MESSAGE',module:'NvPerfMon',method:'RegisterPerfStatsNotifications'}),onSuccess:s=>samples.push(JSON.parse(s))});
    await call('NvPerfMon','EnablePerfStatsNotification',{isEnable:true,intervalMS:1000});
    await tick();
    assert.equal(samples[0].gpusPerfStats[0].gpuIndex,0);
    assert.equal(samples[0].fps,undefined);
    assert.equal(samples[0].gpusPerfStats[0].gpuUtil,undefined);
    assert.equal(samples[0].available,false);
    assert.equal(samples[0].simulated,true);
    await call('NvPerfMon','LoggingToggle',{enable:true,path:'C:\\NEXT-UI-PLAYGROUND\\Logs'});
    assert.equal(ctx.__nextPlayground.snapshot().perf.logging,true);
    await call('NvPerfMon','EnablePerfStatsNotification',{isEnable:false});
    ctx.cefQueryCancel(id);
    assert.equal(ctx.__nextPlayground.snapshot().perf.enabled,false);
    assert.deepEqual(forwarded,[]);
});

test('unknown hardware slots and factual telemetry remain anonymous/absent while UI controls stay selectable',async()=>{
    const {call,forwarded}=boot();
    const gpu=await call('NvPerfMon','GetGpuInfo');
    assert.equal(gpu.gpus[0].name,'—');
    assert.equal(gpu.gpus[0].gpuName,'—');
    assert.equal(gpu.gpus[0].available,false);
    assert.equal((await call('ShareServer','GetMicCount')).present,1);
    assert.equal((await call('ShareServer','GetMicSettings',{index:0})).name,'—');
    assert.equal((await call('ShareServer','GetWebcamPresent')).present,true);
    assert.equal((await call('ShareServer','GetInitData')).captureSupported,true);
    assert.deepEqual(forwarded,[]);
});

test('virtual storage preference changes cannot fabricate physical disk facts',async()=>{
    const {call,forwarded}=boot();
    const disk=await call('Gallery','GetDriveInfo');
    assert.equal(disk.totalSpaceMB,0);assert.equal(disk.freeSpaceMB,0);assert.equal(disk.available,false);
    const first=(await call('Gallery','GetSettings')).settings.capacity;
    assert.equal(first.enabled,false);assert.equal(first.totalDiskSpaceMB,0);assert.equal(first.usageMB,0);
    await call('Gallery','SetSettings',{settings:{capacity:{enabled:true,capacityPercent:40,totalDiskSpaceMB:999999,usageMB:123}}});
    const next=(await call('Gallery','GetSettings')).settings.capacity;
    assert.equal(next.enabled,true);assert.equal(next.capacityPercent,40);
    assert.equal(next.totalDiskSpaceMB,0);assert.equal(next.usageMB,0);
    assert.deepEqual(forwarded,[]);
});

test('OBS event subscription is forwarded to the real Backend stream, never simulated',()=>{
    const {ctx,forwarded}=boot();
    const id=ctx.cefQuery({persistent:true,request:JSON.stringify({command:'QUERY_IPC_EXTENSION_MESSAGE',module:'Duluka',method:'OBSNotification'})});
    assert.equal(id,42); assert.equal(forwarded[0].module,'Duluka');assert.equal(forwarded[0].method,'OBSNotification');
    ctx.cefQueryCancel(id); assert.equal(forwarded[1].cancel,42);
});

test('native language IPC and subscriptions bypass DEV simulation and retain server authority',async()=>{
    const {ctx,forwarded}=boot();
    for(const method of ['GetUserPreferredLanguage','SetUserPreferredLanguage','RegisterUserPreferredLanguageChangeNotification','UserPreferredLanguageChangeNotification']){
        const id=ctx.cefQuery({persistent:method==='UserPreferredLanguageChangeNotification',request:JSON.stringify({command:'QUERY_IPC_EXTENSION_MESSAGE',module:'GraphicsSetting',method,payload:{languageCode:'ru-RU'}})});
        assert.equal(id,42);assert.equal(forwarded.at(-1).method,method);
    }
    assert.equal(ctx.__nextPlayground.snapshot().language,undefined);
    ctx.cefQueryCancel(42);assert.equal(forwarded.at(-1).cancel,42);
});

test('only native theme preference and subscription bypass sandbox KV; unrelated values remain local',async()=>{
    const {ctx,call,forwarded}=boot();
    await call('NvKVStorage','Write',{key:'other',value:'local'});assert.equal(await call('NvKVStorage','Read',{key:'other'}),'local');
    for(const method of ['Read','Write','Delete','Notification']){
        const id=ctx.cefQuery({persistent:method==='Notification',request:JSON.stringify({command:'QUERY_IPC_EXTENSION_MESSAGE',module:'NvKVStorage',method,payload:{key:'userThemePreference',value:'light'}})});
        assert.equal(id,42);assert.equal(forwarded.at(-1).method,method);
    }
    assert.equal(ctx.__nextPlayground.snapshot().kv.userThemePreference,undefined);
    ctx.cefQueryCancel(42);assert.equal(forwarded.at(-1).cancel,42);
});
