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

test('Statistics visibility remembers ON/OFF across renderer recreation and defaults OFF',()=>{
  const store=new Map();const create=()=>{const ctx={setTimeout,clearTimeout,__CRIMSON_CONFIG__:{nativeUiPlayground:true},localStorage:{getItem:k=>store.get(k)??null,setItem:(k,v)=>store.set(k,v)},cefQuery:()=>0};ctx.window=ctx;vm.runInNewContext(source,ctx);return ctx.__nextStatsUi};
  let ui=create();assert.equal(ui.savedVisible(),false);ui.saveVisible(true);assert.equal(ui.savedVisible(),false,'startup writes cannot change preference before restore');assert.equal(ui.restoreVisible(),false);ui.saveVisible(true);ui=create();assert.equal(ui.restoreVisible(),true);ui.saveVisible(false);assert.equal(create().restoreVisible(),false);
});
test('real Storage delegates Gallery methods including deletion to the authorized real provider',async()=>{
  const {ctx,call,forwarded}=boot();ctx.__CRIMSON_CONFIG__.nativeStorageReal=true;
  await call('Gallery','EnumerateDrives');await call('Gallery','GetFolderListing',{directory:'C:'});await call('Gallery','GetDriveInfo',{drive:'C:'});await call('Gallery','GetSettings');await call('Gallery','IsDirectoryWriteable',{directory:'C:'});await call('Gallery','SetSettings',{settings:{path:'C:'}});
  assert.deepEqual(forwarded.map(x=>x.method),['EnumerateDrives','GetFolderListing','GetDriveInfo','GetSettings','IsDirectoryWriteable','SetSettings']);await call('Gallery','RemoveGalleryItem');assert.equal(forwarded.length,7);assert.equal(forwarded.at(-1).method,'RemoveGalleryItem');
});
test('real OSC restores first Recording and only reports verified matching terminal result once',async()=>{
 const forwarded=[],callbacks=[],resultQueries=[],baselineQueries=[],cancelled=[];
 let id=40;
 const ctx={setTimeout,clearTimeout,__CRIMSON_CONFIG__:{nativeUiPlayground:true,nativeStorageReal:true},cefQuery:o=>{
  const c=JSON.parse(o.request);forwarded.push(c);
  if(c.module==='Duluka'&&c.method==='CaptureSnapshot'){callbacks.push(o.onSuccess);return ++id}
  if(c.module==='Duluka'&&c.method==='GetCaptureSnapshot'){baselineQueries.push(o);return ++id}
  if(c.module==='Duluka'&&c.method==='GetCaptureResult'){resultQueries.push({o,c});return ++id}
  if(c.method==='EnableRecord'){o.onFailure?.(503,'capture unavailable');return ++id}
  o.onSuccess?.(JSON.stringify({recordingKnown:false,status:false}));return ++id
 },cefQueryCancel:id=>cancelled.push(id)};ctx.window=ctx;vm.runInNewContext(source,ctx);
 const call=(method,payload={})=>new Promise((resolve,reject)=>ctx.cefQuery({request:JSON.stringify({command:'QUERY_IPC_EXTENSION_MESSAGE',module:'ShareServer',method,payload}),onSuccess:s=>resolve(JSON.parse(s)),onFailure:(_,m)=>reject(Error(m))}));
 await assert.rejects(call('EnableRecord',{enable:true}),/capture unavailable/);
 assert.equal((await call('GetRecordRunningStatus')).status,false);
 assert.equal(ctx.__nextPlayground.snapshot().simulatedCaptures,0);
 const events=[],sub=ctx.cefQuery({persistent:true,request:JSON.stringify({command:'QUERY_IPC_EXTENSION_MESSAGE',module:'ShareServer',method:'RegisterCaptureStateChangeNotifications'}),onSuccess:s=>events.push(JSON.parse(s))});
 assert.equal(forwarded.at(-2).method,'CaptureSnapshot');assert.equal(forwarded.at(-1).method,'GetCaptureSnapshot');
 const recording=(R,J,S,revision)=>({runtimeId:R,revision,recordingKnown:true,recordingState:'Recording',activeJob:{jobId:J,sessionId:S,source:'Synthetic'}});
 const idle=(R,J,revision)=>({runtimeId:R,revision,recordingKnown:true,recordingState:'Idle',lastResultJobId:J,activeJob:null});
 const saved=(R,J,S)=>({runtimeId:R,jobId:J,sessionId:S,outcome:'Saved',verifiedSaved:true,source:'Synthetic',fileId:J,relativePath:J+'/recording.mp4',decodedFrames:27});
 const push=v=>callbacks[0](JSON.stringify(v));
 baselineQueries[0].onSuccess(JSON.stringify(recording('R','J','S',2)));
 assert.equal(events.length,1);assert.equal(events[0].recordingState,'started');assert.equal(events[0].jobId,'J');
 push(recording('R','J','S',2));assert.equal(events.length,1);
 push({recordingKnown:false,recordingState:'Unknown'});assert.equal(events.length,1);
 push(idle('R','other',3));assert.equal(resultQueries.length,0);
 push(idle('R','J',4));assert.equal(resultQueries.length,1);
 assert.deepEqual(resultQueries[0].c.payload,{runtimeId:'R',jobId:'J',sessionId:'S'});
 push(idle('R','J',5));assert.equal(resultQueries.length,1);
 resultQueries[0].o.onSuccess(JSON.stringify(saved('R','J','S')));
 assert.equal(events.length,2);assert.equal(events[1].recordingState,'available');assert.equal(events[1].verifiedSaved,true);assert.equal(events[1].relativePath,'J/recording.mp4');
 push(idle('R','J',6));assert.equal(events.length,2);
 push(recording('R','J2','S2',7));push(idle('R','J2',8));
 resultQueries[1].o.onSuccess(JSON.stringify({...saved('R','J2','S2'),outcome:'Failed',verifiedSaved:false}));
 assert.equal(events.length,3);assert.equal(events.at(-1).recordingState,'started');
 push(recording('R','J3','S3',9));push(idle('R','J3',10));
 push(recording('R2','NEW','NEWSESSION',1));
 resultQueries[2].o.onSuccess(JSON.stringify(saved('R','J3','S3')));
 assert.equal(events.filter(e=>e.recordingState==='available').length,1);
 ctx.cefQueryCancel(sub);assert.ok(cancelled.includes(sub));
 push(idle('R2','NEW',2));assert.equal(resultQueries.length,3);
 // A recreated renderer at Idle must never replay a historical terminal toast.
 const reopened=[];ctx.cefQuery({persistent:true,request:JSON.stringify({command:'QUERY_IPC_EXTENSION_MESSAGE',module:'ShareServer',method:'RegisterCaptureStateChangeNotifications'}),onSuccess:s=>reopened.push(JSON.parse(s))});
 baselineQueries[1].onSuccess(JSON.stringify(idle('R','J',20)));assert.deepEqual(reopened,[]);
 callbacks[1](JSON.stringify({resync:true}));assert.equal(baselineQueries.length,3);
 callbacks[1](JSON.stringify(recording('R','NEW2','SESSION2',21)));
 baselineQueries[2].onSuccess(JSON.stringify(idle('R','J',20)));assert.equal(reopened.length,1);assert.equal(reopened[0].jobId,'NEW2');
});

function bootRealCaptureRegression(){
 const callbacks=[],baselineQueries=[],resultQueries=[],events=[],timers=new Map(),forwarded=[],cancelled=[];
 let id=100,timerId=0;
 const ctx={setTimeout:(fn,delay)=>{const key=++timerId;timers.set(key,{fn,delay});return key},
  clearTimeout:key=>timers.delete(key),__CRIMSON_CONFIG__:{nativeUiPlayground:true,nativeStorageReal:true},
  cefQuery:o=>{const c=JSON.parse(o.request);forwarded.push(c);
   if(c.module==='Duluka'&&c.method==='CaptureSnapshot'){callbacks.push(o.onSuccess);return ++id}
   if(c.module==='Duluka'&&c.method==='GetCaptureSnapshot'){baselineQueries.push(o);return ++id}
   if(c.module==='Duluka'&&c.method==='GetCaptureResult'){resultQueries.push({o,c});return ++id}
   throw Error('Unexpected real IPC: '+c.module+'/'+c.method);
  },cefQueryCancel:key=>cancelled.push(key)};
 ctx.window=ctx;vm.runInNewContext(source,ctx);
 const sub=ctx.cefQuery({persistent:true,request:JSON.stringify({command:'QUERY_IPC_EXTENSION_MESSAGE',module:'ShareServer',method:'RegisterCaptureStateChangeNotifications'}),onSuccess:s=>events.push(JSON.parse(s))});
 const rec=(R,J,S,revision)=>({runtimeId:R,revision,recordingKnown:true,recordingState:'Recording',activeJob:{jobId:J,sessionId:S,source:'Synthetic'}});
 const idle=(R,J,revision)=>({runtimeId:R,revision,recordingKnown:true,recordingState:'Idle',lastResultJobId:J,activeJob:null});
 const saved=(R,J,S)=>({runtimeId:R,jobId:J,sessionId:S,outcome:'Saved',verifiedSaved:true,source:'Synthetic',fileId:J,relativePath:J+'/recording.mp4',decodedFrames:27});
 const push=v=>callbacks[0](JSON.stringify(v));
 const boot=v=>baselineQueries[0].onSuccess(JSON.stringify(v));
 const runTimer=()=>{const next=timers.entries().next().value;assert.ok(next,'expected pending read-only retry');timers.delete(next[0]);next[1].fn()};
 return {ctx,sub,events,forwarded,baselineQueries,resultQueries,timers,boot,push,rec,idle,saved,runTimer,cancelled};
}

test('real OSC rejects stale same-runtime Recording after Unknown and accepts newer state',()=>{
 const h=bootRealCaptureRegression();
 h.boot(h.rec('R','J1','S1',10));
 h.push({recordingKnown:false,recordingState:'Unknown'});
 h.push(h.rec('R','STALE','OLD',9));
 assert.deepEqual(h.events.map(e=>e.jobId),['J1']);
 h.push(h.rec('R','J2','S2',11));
 assert.deepEqual(h.events.map(e=>e.jobId),['J1','J2']);
 h.ctx.cefQueryCancel(h.sub);
});

test('real OSC retries transient result read despite unchanged Idle, then emits verified Saved once',()=>{
 const h=bootRealCaptureRegression();
 h.boot(h.rec('R','J','S',1));h.push(h.idle('R','J',2));
 assert.equal(h.resultQueries.length,1);
 h.resultQueries[0].o.onFailure(503,'temporary result query failure');
 h.push(h.idle('R','J',2));assert.equal(h.resultQueries.length,1);
 assert.equal(h.timers.size,1);h.runTimer();assert.equal(h.resultQueries.length,2);
 assert.deepEqual(h.resultQueries[1].c.payload,{runtimeId:'R',jobId:'J',sessionId:'S'});
 h.resultQueries[1].o.onSuccess(JSON.stringify(h.saved('R','J','S')));
 h.push(h.idle('R','J',2));h.push(h.idle('R','J',3));
 assert.equal(h.events.filter(e=>e.recordingState==='available').length,1);
 assert.equal(h.resultQueries.length,2);assert.equal(h.timers.size,0);
 assert.ok(h.forwarded.every(c=>['CaptureSnapshot','GetCaptureSnapshot','GetCaptureResult'].includes(c.method)));
 h.ctx.cefQueryCancel(h.sub);
});

test('real OSC cancels queued result retry on new runtime or subscription cancellation',()=>{
 const h=bootRealCaptureRegression();h.boot(h.rec('R','J','S',1));h.push(h.idle('R','J',2));
 h.resultQueries[0].o.onFailure(503,'temporary');assert.equal(h.timers.size,1);
 h.push(h.rec('R2','J2','S2',1));assert.equal(h.timers.size,0);
 h.push(h.idle('R2','J2',2));assert.equal(h.resultQueries.length,2);
 h.resultQueries[1].o.onFailure(503,'temporary');assert.equal(h.timers.size,1);
 h.ctx.cefQueryCancel(h.sub);assert.equal(h.timers.size,0);assert.equal(h.resultQueries.length,2);
});

test('real OSC bounds failed result reads and never emits Saved without verified result',()=>{
 const h=bootRealCaptureRegression();h.boot(h.rec('R','J','S',1));h.push(h.idle('R','J',2));
 for(let attempt=0;attempt<4;attempt++){
  assert.equal(h.resultQueries.length,attempt+1);h.resultQueries[attempt].o.onFailure(503,'temporary');
  if(attempt<3)h.runTimer();
 }
 assert.equal(h.timers.size,0);assert.equal(h.events.filter(e=>e.recordingState==='available').length,0);
 h.ctx.cefQueryCancel(h.sub);
});

test('real OSC equal-revision reappearance after Unknown is verified using authoritative baseline',()=>{
 const h=bootRealCaptureRegression();h.boot(h.rec('R','J','S',10));
 h.push({recordingKnown:false,recordingState:'Unknown'});
 h.push(h.rec('R','FAKE','OTHER',10));
 assert.deepEqual(h.events.map(e=>e.jobId),['J']);
 assert.equal(h.baselineQueries.length,2);
 h.baselineQueries[1].onSuccess(JSON.stringify(h.rec('R','J','S',10)));
 assert.deepEqual(h.events.map(e=>e.jobId),['J']);
 h.push(h.idle('R','J',11));assert.equal(h.resultQueries.length,1);
 assert.deepEqual(h.resultQueries[0].c.payload,{runtimeId:'R',jobId:'J',sessionId:'S'});
 h.ctx.cefQueryCancel(h.sub);
});
test('real OSC Unknown invalidates scheduled and in-flight reads; recovery cannot receive stale completion',()=>{
 const h=bootRealCaptureRegression();h.boot(h.rec('R','J','S',1));h.push(h.idle('R','J',2));
 h.resultQueries[0].o.onFailure(503,'temporary');assert.equal(h.timers.size,1);
 h.push({recordingKnown:false,recordingState:'Unknown'});assert.equal(h.timers.size,0);
 h.push(h.idle('R','J',3));assert.equal(h.resultQueries.length,2);
 h.push({recordingKnown:false,recordingState:'Unknown'});h.push(h.idle('R','J',4));
 assert.equal(h.resultQueries.length,3);
 h.resultQueries[1].o.onSuccess(JSON.stringify(h.saved('R','J','S')));
 assert.equal(h.events.filter(e=>e.recordingState==='available').length,0);
 h.resultQueries[2].o.onSuccess(JSON.stringify(h.saved('R','J','S')));
 assert.equal(h.events.filter(e=>e.recordingState==='available').length,1);
 h.ctx.cefQueryCancel(h.sub);
});

test('real OSC restores owner timing and only attaches duration from the verified result',()=>{
 const h=bootRealCaptureRegression();
 const rec=h.rec('R','J','S',1);
 Object.assign(rec.activeJob,{elapsedMs:421,startedAt:'2026-12-28T17:30:00Z'});
 h.boot(rec);
 assert.equal(h.events[0].elapsedMs,421);
 assert.equal(h.events[0].startedAt,rec.activeJob.startedAt);
 assert.equal(h.events[0].runtimeId,'R');
 h.push(h.idle('R','J',2));
 h.resultQueries[0].o.onSuccess(JSON.stringify({...h.saved('R','J','S'),durationMs:900}));
 assert.equal(h.events[1].durationMs,900);
 assert.equal(h.events[1].decodedFrames,27);
 h.push(h.rec('R','J2','S2',3));
 assert.equal(h.events[2].elapsedMs,null);
 h.ctx.cefQueryCancel(h.sub);
});

test('real OSC retries only a missing baseline and cancels the retry on new state or teardown',()=>{
 const h=bootRealCaptureRegression();
 h.baselineQueries[0].onFailure(503,'temporary');
 assert.equal(h.timers.size,1);
 h.runTimer();
 h.baselineQueries[1].onSuccess(JSON.stringify(h.rec('R','J','S',2)));
 assert.deepEqual(h.events.map(e=>e.jobId),['J']);
 h.push({resync:true});
 h.baselineQueries[2].onSuccess(JSON.stringify({recordingKnown:false,recordingState:'Unknown'}));
 assert.equal(h.timers.size,1);
 h.push(h.rec('R','J','S',3));
 assert.equal(h.timers.size,0);
 h.push({resync:true});
 h.baselineQueries[3].onFailure(503,'temporary');
 assert.equal(h.timers.size,1);
 h.ctx.cefQueryCancel(h.sub);
 assert.equal(h.timers.size,0);
 assert.ok(h.forwarded.every(c=>['CaptureSnapshot','GetCaptureSnapshot'].includes(c.method)));
});
test('real OSC stops retrying unavailable snapshots after three read-only retries',()=>{
 const h=bootRealCaptureRegression();
 for(let attempt=0;attempt<4;attempt++){
  h.baselineQueries[attempt].onFailure(503,'temporary');
  if(attempt<3)h.runTimer();
 }
 assert.equal(h.timers.size,0);
 assert.equal(h.events.length,0);
 h.ctx.cefQueryCancel(h.sub);
});

test('real capture settings use owner IPC and unsupported writes cannot succeed locally',async()=>{
 const calls=[],expected={configKnown:true,runtimeId:'R',configRevision:2,encoder:'nvenc',profile:'h264',source:'Synthetic',systemAudio:false,microphone:false};
 const ctx={setTimeout,clearTimeout,__CRIMSON_CONFIG__:{nativeUiPlayground:true,nativeStorageReal:true},cefQuery:o=>{calls.push(JSON.parse(o.request));o.onSuccess?.(JSON.stringify(expected));return 1;},cefQueryCancel(){}};ctx.window=ctx;vm.runInNewContext(source,ctx);
 const call=(module,method,payload={})=>new Promise((resolve,reject)=>ctx.cefQuery({request:JSON.stringify({command:'QUERY_IPC_EXTENSION_MESSAGE',module,method,payload}),onSuccess:s=>resolve(JSON.parse(s)),onFailure:(c,m)=>reject(Error(m))}));
 assert.deepEqual(await call('Duluka','GetCaptureSettings'),expected);
 for(const method of ['SetRecordSettings','SetInstantReplaySettings','SetDesktopCaptureEnabled'])await assert.rejects(call('ShareServer',method,{enable:true}),/not configurable/);
 const payload={runtimeId:'R',expectedConfigRevision:2,outputFolder:'Test'};
 assert.deepEqual(await call('Duluka','SetCaptureOutputFolder',payload),expected);
 assert.deepEqual(calls.map(c=>c.method),['GetCaptureSettings','SetCaptureOutputFolder']);
 assert.deepEqual(calls[1].payload,payload);
});
