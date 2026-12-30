/* DEV settings simulator. Hardware statistics use the same-origin SDK Viewer bridge. */
(function (global) {
'use strict';
const isPlayground=global.__CRIMSON_CONFIG__?.nativeUiPlayground===true;
if ((!isPlayground&&!global.__CRIMSON_CONFIG__?.nativeSdkStatistics)||global.__nextStatsUi) return;
const prior = global.cefQuery, priorCancel = global.cefQueryCancel;
const cfg = global.__CRIMSON_CONFIG__;
// The Angular video page passes only the verified owner response. Never use
// simulator state or send the whole config back through the renderer.
if(cfg.nativeStorageReal===true && global.customElements && !global.customElements.get('next-capture-folder')){
 global.customElements.define('next-capture-folder',class extends global.HTMLElement {
  set settings(owner){
   this.replaceChildren();
   if(!owner?.configKnown || owner.editable!==true || !Number.isSafeInteger(owner.configRevision)
      || typeof owner.outputFolder!=='string' || !owner.runtimeId)return;
   this.style.cssText='display:block;width:100%;box-sizing:border-box;padding:0 16px 16px;margin-top:16px';
   const create=(tag,parent,css,text)=>{
    const el=this.ownerDocument.createElement(tag);
    el.style.cssText=css;
    if(text)el.textContent=text;
    parent.appendChild(el);
    return el;
   };
   const label=create('label',this,'display:block;font-size:14px;color:#eee','Test output folder');
   const row=create('div',this,'display:flex;gap:12px;margin:8px 0;align-items:center');
   const input=create('input',row,'flex:1;min-width:0;height:36px;box-sizing:border-box;background:#181818;border:1px solid #888;color:white;padding:0 10px;font:inherit;user-select:text');
   input.type='text';input.id='next-capture-output-folder';label.htmlFor=input.id;
   input.maxLength=255;input.autocomplete='off';input.spellcheck=false;
   input.value=owner.outputFolder;
   const button=create('button',row,'height:36px;min-width:86px;border:none;background:#76b900;color:#101010;font:inherit;font-weight:600','Save');
   button.type='button';
   const status=create('div',this,'font-size:13px;line-height:18px;color:#bbb');
   status.setAttribute('role','status');
   let current=owner;
   const refresh=()=>{
    const name=input.value;
    const reserved=/^(con|prn|aux|nul|conin\$|conout\$|(?:com|lpt)[0-9\u00b9\u00b2\u00b3])$/i.test(name.split('.')[0].trimEnd());
    const valid=!reserved && name && name.trim()===name && !/[\\/:*?"<>|\x00-\x1f]|[.]$/.test(name);
    button.disabled=input.disabled || !valid || current.outputFolder===name;
    button.style.opacity=button.disabled?'.55':'1';
    button.style.cursor=button.disabled?'default':'pointer';
    status.textContent=valid?'One folder name inside TEST output.':'Enter one folder name without a path.';
   };
   input.addEventListener('input',refresh);
   input.addEventListener('keydown',event=>{
    event.stopPropagation();
    if(event.key==='Enter' && !event.isComposing){event.preventDefault();button.click();}
   });
   refresh();
   button.addEventListener('click',()=>{
    if(button.disabled || input.disabled)return;
    const outputFolder=input.value;
    const {runtimeId,configRevision:expectedConfigRevision}=current;
    const payload={runtimeId,expectedConfigRevision,outputFolder};
    input.disabled=true;refresh();status.textContent='Saving...';
    const failed=()=>{status.textContent='Save not confirmed. Reopen Video capture to check.';};
    try {
     global.cefQuery({request:JSON.stringify({command:'QUERY_IPC_EXTENSION_MESSAGE',system:'CrimsonNative',module:'Duluka',method:'SetCaptureOutputFolder',payload}),
      onSuccess:raw=>{
       let saved;
       try{saved=JSON.parse(raw);}catch(_){return failed();}
       if(saved?.configKnown!==true || saved.runtimeId!==runtimeId || saved.outputFolder!==outputFolder
          || saved.configRevision!==expectedConfigRevision+1)return failed();
       current=saved;input.disabled=saved.editable!==true;refresh();status.textContent='Saved';
      },onFailure:failed});
    }catch(_){failed();}
   });
  }
 });
}

const copy = v => v == null ? v : JSON.parse(JSON.stringify(v));
const state = {record:false,replay:false,mic:'off',webcam:false,webcamPreview:false,desktop:true,fps:120,
    video:{quality:'VeryGood',resolution:'1080p HD',framerate:60,bitrateBps:20000000,replayLengthSeconds:300,codec:'H264'},
    audio:{systemVolumePercent:100,separateTracks:false},micSettings:{index:0,name:'—',id:'dev-preview-mic',muted:false,enabled:true,volumePercent:100,boostPercent:0},
    gallery:{path:'C:\\NEXT-UI-PLAYGROUND\\Captures',tempFolderPath:'C:\\NEXT-UI-PLAYGROUND\\Temp',capacity:{enabled:false,capacityPercent:100,totalDiskSpaceMB:0,usageMB:0}},
    indicators:{},kv:Object.create(null),simulatedCaptures:0,perf:{enabled:false,logging:false,sampleSize:20}};
let nextId=1000000000;
const subs=new Map(),pending=new Set(),realCaptureSubs=new Map();
const key=(m,n)=>m+'/'+n;
const ack=()=>true;
const merge=(dst,p)=>{if(p&&typeof p==='object') for(const [k,v] of Object.entries(p)) if(Object.prototype.hasOwnProperty.call(dst,k))dst[k]=copy(v);return true;};
const response=(o,v)=>{try{o.onSuccess?.(JSON.stringify(v===undefined?null:v));}catch(e){}};
const error=(o,code,msg)=>{try{o.onFailure?.(code,msg);}catch(e){}};
const later=(fn)=>setTimeout(fn,0);
const emit=(m,n,value)=>{for(const [id,r] of subs) if(r.key===key(m,n))later(()=>{if(subs.has(id))response(r.opts,value);});};
// Preserve the native PerfMon shape. Transient bridge failures must not collapse the HUD; the last real sample expires on a bounded deadline.
let perfTimer=null, perfGeneration=0, perfDelay=500, perfBusy=false;
const perfGraceMs=4000;
const perfNow=()=>global.performance?.now?.()??Date.now();
let perfExpiryTimer=null,perfLastGoodAt=null,perfUnavailablePublished=false;
const rates=[250,500,1000,1500];
const fonts=['Default','ASUS ROG','Segoe UI','Consolas'];
const storageKey='next.stats.';
function readOption(key,fallback){
    try{return JSON.parse(global.localStorage.getItem(storageKey+key))??fallback;}catch{return fallback;}
}
function storeOption(key,value){
    try{global.localStorage.setItem(storageKey+key,JSON.stringify(value));}catch{}
}
const ids=['fps','fps1pc','fpsMin','fpsMax','frameTime','renderLatency',
    'gpuUtil','gpuTemp','gpuClock','gpuPower','fanPercent','vramClock','vramUsedMiB',
    'cpuUtil','cpuClock','cpuTemp','cpuPower','cpuVoltage','cpuFanRpm','ramUsedGiB','cpuBaseClock','cpuEffectiveMHz','cpuCores','cpuThreads','cpuSockets','cpuL2KiB','cpuL3KiB','ramTotalGiB','ramAvailableGiB','vramTotalMiB','sharedUsedMiB','sharedTotalMiB'];
let style,requestSerial=0;
async function postSetting(name,body){
    const res=await global.fetch('/__crimson/sdk-'+name,{method:'POST',mode:'same-origin',cache:'no-store',body});
    if(!res.ok)throw Error('SDK setting unavailable');
    return res.json();
}
if(global.document?.createElement&&global.document?.head){
    const nativeStyle=global.document.createElement('style');
    nativeStyle.textContent='igo-performance .next-view,igo-performance-metrics-menu .next-view{padding:10px 16px 14px;min-height:28px} .next-view span{font-size:.9em;opacity:.85}';
    global.document.head.appendChild(nativeStyle);
}
let visibilityReady=false;
const ui=global.__nextStatsUi={
    savedVisible(){return readOption("visible",false)===true;},
    restoreVisible(){visibilityReady=true;return this.savedVisible();},
    saveVisible(value){if(visibilityReady&&typeof value==="boolean")storeOption("visible",value);},
    ids,fonts,rates:rates.map(n=>n+' ms'),
    rate:1,font:0,status:'',
    setFont(index){
        if(!Number.isInteger(index)||!fonts[index])return;
        this.font=index;storeOption('font',index);
        if(!global.document?.createElement||!global.document?.head)return;
        if(!style){style=global.document.createElement('style');global.document.head.appendChild(style);}
        style.textContent=index?'@font-face{font-family:"ASUS ROG";src:url("/__crimson/res/ROGFontsv1.6-Regular.ttf") format("truetype");font-display:swap;size-adjust:149%;ascent-override:67.1%;descent-override:22.1%;line-gap-override:0%}'+
            'html body :is(nv-performance-overlay,nv-statistics-overlay),html body :is(nv-performance-overlay,nv-statistics-overlay) *:not(mat-icon):not(mat-icon *):not(svg):not(svg *):not(.material-icons):not(.material-icons *){font-family:"'+fonts[index]+'", "Segoe UI", sans-serif!important}'+
            // ROG capitals use a lower cap height than NVIDIA's font. Keep the same
            // fitted glyph size/line box, but center the native row's text (including units).
            (index===1?'html body nv-performance-overlay [fxlayout="row"][fxlayoutalign="start end"],html body nv-performance-overlay .metric-info,html body nv-statistics-overlay .standard-holder,html body nv-statistics-overlay .standard-data{align-items:center!important}'+
            'html body nv-performance-overlay :is(.metric-name,.metric-value,.metric-unit){align-self:center!important}':''):'';
    },
    async setInterval(index){
        if(!Number.isInteger(index)||!rates[index])return;
        const serial=++requestSerial;
        this.rate=index;perfDelay=rates[index];storeOption('ms',perfDelay);
        this.status='Applying…';
        const result=await postSetting('interval',String(perfDelay)).catch(()=>null);
        if(serial!==requestSerial)return;
        this.status=result?.sent?'':'Viewer unavailable · interval pending';
        if(perfTimer!==null&&!perfBusy){clearTimeout(perfTimer);perfTimer=setTimeout(publishPerf,perfDelay);}
    },
    descriptors(c){
        return [
            ['cpuPower','CPU Package Power','CPU W',c.CPU,'perfmon.watt'],
            ['cpuVoltage','CPU Voltage','Vcore',c.CPU,'perfmon.volt'],
            ['cpuFanRpm','CPU Fan','Fan',c.CPU,'perfmon.rpm'],
            ['ramUsedGiB','System memory','RAM',c.CPU,'GB'],
            ['vramUsedMiB','Video memory','VRAM',c.GPU,'MiB'],
            ['fanPercent','GPU Fan','Fan',c.GPU,'perfmon.percentage'],
            ['cpuBaseClock','CPU Base Clock','CPU Base',c.CPU,'MHz'],
            ['cpuEffectiveMHz','CPU Effective Clock (estimated)','CPU Effective',c.CPU,'MHz'],
            ['cpuCores','CPU Cores','Cores',c.CPU,''],
            ['cpuThreads','CPU Threads','Threads',c.CPU,''],
            ['cpuSockets','CPU Sockets','Sockets',c.CPU,''],
            ['cpuL2KiB','CPU L2 Cache','L2',c.CPU,'KiB'],
            ['cpuL3KiB','CPU L3 Cache','L3',c.CPU,'KiB'],
            ['ramTotalGiB','System Memory Total','RAM Total',c.CPU,'GB'],
            ['ramAvailableGiB','System Memory Available','RAM Available',c.CPU,'GB'],
            ['vramTotalMiB','Video Memory Total','VRAM Total',c.GPU,'MiB'],
            ['sharedUsedMiB','GPU Shared Memory Used','Shared Used',c.GPU,'MiB'],
            ['sharedTotalMiB','GPU Shared Memory Total','Shared Total',c.GPU,'MiB']
        ].map(([metricId,name,shortName,category,unit])=>({metricId,name,shortName,category,unit,visible:false}));
    },
    load(data){
        data.activeMetricSetId=9999;
        const selected=readOption('selected',null);
        data.customMetrics=Array.isArray(selected)?ids.filter(id=>selected.includes(id)||(id==="ramUsedGiB"&&selected.includes("ramUsedMiB"))):ids.slice();
    },
    save(rows){if(rows?.length)storeOption('selected',rows.filter(r=>r.isCustomSelected).map(r=>r.metricId));},
    visibility(row){
        row.visible=ids.includes(row.metricId)&&row.value!=null&&row.value!==''&&Number.isFinite(Number(row.value))&&Number(row.value)>=0;
        row.isUnitHidden=!row.visible||!row.unit;
    },
    changed(service,rows,index){
        if(index!==0)return false;
        const visible=rows.filter(r=>r.visible).map(r=>r.metricId).join(',');
        if(service.nextVisible===visible)return false;
        service.nextVisible=visible;return true;
    }
};
ui.setFont(readOption('font',0));
const savedRate=rates.indexOf(readOption('ms',500));
ui.rate=savedRate<0?1:savedRate;
let viewerActive=false;

function perfSample(){return {gpusPerfStats:[{gpuIndex:0}],available:false,simulated:true};}
async function viewerSample(){
    if(typeof global.fetch!=='function')return perfSample();
    const abort=new AbortController();
    const timer=setTimeout(()=>abort.abort(),1500);
    try{
        const res=await global.fetch('/__crimson/sdk-stats',{
            method:'POST',mode:'same-origin',cache:'no-store',signal:abort.signal
        });
        if(res.ok){
            const s=await res.json();
            if(s.available===true && s.simulated===false && Array.isArray(s.gpusPerfStats)
                && s.gpusPerfStats.length && s.gpusPerfStats.every((g,i)=>g?.gpuIndex===i)) {const next={...s};const valid=n=>typeof n==="number"&&Number.isFinite(n)&&n>=0;const gib=n=>Math.round(n/1024*10)/10;if(valid(s.ramUsedMiB))next.ramUsedGiB=gib(s.ramUsedMiB);if(valid(s.ramTotalMiB))next.ramTotalGiB=gib(s.ramTotalMiB);if(valid(s.ramTotalMiB)&&valid(s.ramUsedMiB)&&s.ramTotalMiB>=s.ramUsedMiB)next.ramAvailableGiB=gib(s.ramTotalMiB-s.ramUsedMiB);return next;}
        }
    }catch(e){ /* Helper unavailable; the publisher owns the bounded expiry. */ }
    finally{clearTimeout(timer);}
    return perfSample();
}
function gpuInfo(opts){
    const id=++nextId;
    pending.add(id);
    viewerSample().then(s=>{
        if(!pending.delete(id))return;
        response(opts,s.available&&s.gpus?.length?{available:true,gpus:s.gpus}:handlers.NvPerfMon.GetGpuInfo());
    });
    return id;
}
function hasPerfSubscribers(){return [...subs.values()].some(r=>r.key==='NvPerfMon/RegisterPerfStatsNotifications');}
function cancelPerfExpiry(){if(perfExpiryTimer!==null)clearTimeout(perfExpiryTimer);perfExpiryTimer=null;}
function stopPerfTimer(){
    ++perfGeneration;
    if(perfTimer!==null)clearTimeout(perfTimer);
    perfTimer=null;perfBusy=false;cancelPerfExpiry();
    perfLastGoodAt=null;perfUnavailablePublished=false;viewerActive=false;
}
function emitPerfSample(sample,generation){
    for(const [id,r] of subs){
        if(r.key==='NvPerfMon/RegisterPerfStatsNotifications')later(()=>{
            if(generation===perfGeneration&&subs.has(id)&&state.perf.enabled)response(r.opts,sample);
        });
    }
}
function clearExpiredPerf(generation){
    if(generation!==perfGeneration||!state.perf.enabled||!hasPerfSubscribers())return;
    if(perfLastGoodAt!==null&&perfNow()-perfLastGoodAt<perfGraceMs)return;
    cancelPerfExpiry();perfLastGoodAt=null;viewerActive=false;
    // Send one explicit unavailable snapshot, not a stream of empty frames.
    if(!perfUnavailablePublished){perfUnavailablePublished=true;emitPerfSample(perfSample(),generation);}
}
function armPerfExpiry(generation){
    cancelPerfExpiry();
    const expire=()=>{
        if(generation!==perfGeneration||perfLastGoodAt===null)return;
        const remaining=perfGraceMs-(perfNow()-perfLastGoodAt);
        if(remaining>0)perfExpiryTimer=setTimeout(expire,remaining);
        else clearExpiredPerf(generation);
    };
    perfExpiryTimer=setTimeout(expire,perfGraceMs);
}
async function publishPerf(){
    if(perfBusy)return;
    perfTimer=null;
    if(!state.perf.enabled||!hasPerfSubscribers()){
        stopPerfTimer();return;
    }
    perfBusy=true;
    const generation=perfGeneration;
    const sample=await viewerSample();
    if(generation!==perfGeneration)return;
    perfBusy=false;
    if(sample.available&&!viewerActive&&global.document)ui.setInterval(ui.rate);
    if(sample.available){
        viewerActive=true;perfUnavailablePublished=false;perfLastGoodAt=perfNow();
        armPerfExpiry(generation);emitPerfSample(sample,generation);
    }else{
        // No fabricated data: leave the last real packet in place during the brief
        // grace period, then clear even if the next request itself is stalled.
        clearExpiredPerf(generation);
    }
    perfTimer=setTimeout(publishPerf,perfDelay);
}
function enablePerf(p){
    const enabled=!!p.isEnable;
    perfDelay=rates[ui.rate];
    if(enabled===state.perf.enabled){
        if(enabled&&!perfBusy&&perfTimer===null&&hasPerfSubscribers())publishPerf();
        return true;
    }
    state.perf.enabled=enabled;
    stopPerfTimer();
    if(enabled)publishPerf();
    return true;
}
const capture=(mode,recordingState)=>emit('ShareServer','RegisterCaptureStateChangeNotifications',{captureMode:mode,recordingState,captureMethod:'manual',recordWidth:0,recordHeight:0,recordFramerate:0,recordCodec:'',simulated:true});
const caps=(p)=>({bitrateBpsMin:5000000,bitrateBpsMax:100000000,bitrateBpsDefault:20000000,framerates:[30,60,120],fpsList:[30,60,120],supportedFPSCount:3,fpsDefault:60});
const fakePrefix='C:\\NEXT-UI-PLAYGROUND';
const localVirtualPath=p=>typeof p==='string'&&(p===fakePrefix||p.startsWith(fakePrefix+'\\'))&&!p.includes('..');
const setFolder=p=>{const v=p.settings||p;for(const t of ['path','tempFolderPath'])if(t in v&&!localVirtualPath(v[t]))throw Error('Only virtual playground paths are accepted');for(const t of ['path','tempFolderPath'])if(t in v)state.gallery[t]=v[t];if(v.capacity&&typeof v.capacity==='object'){const c=v.capacity;if(typeof c.enabled==='boolean')state.gallery.capacity.enabled=c.enabled;if(Number.isFinite(c.capacityPercent))state.gallery.capacity.capacityPercent=Math.max(0,Math.min(100,c.capacityPercent));}return true;};
const support=()=>({support:true,supported:true,enable:true});
const unavailable=()=>({support:false,supported:false,enable:false,enabled:false,active:false});
const handlers={
 ShareServer:{
  GetInitData:()=>({captureSupported:true,simulated:true}),GetCaptureState:()=>({state:state.record?'Recording':'Ready'}),GetCaptureControlPIDMode:()=>({valid:false}),GetCaptureProcessInfo:()=>({appType:'in-focus',appName:'',pid:0,cmsId:0,DRSAppName:'',profileName:'',shortName:''}),GetDesktopCaptureSupportReason:()=>({support:true,desktopCaptureUnsupportedReason:[]}),GetDesktopCaptureSupported:support,GetDesktopCaptureEnabled:()=>({enable:state.desktop,enabled:state.desktop}),SetDesktopCaptureEnabled:p=>(state.desktop=!!p.enable,true),
  GetRecordEnableStatus:()=>({status:state.record}),GetRecordRunningStatus:()=>({status:state.record,running:state.record}),EnableRecord:p=>{const on=!!p.enable;if(on!==state.record){state.record=on;if(!on)state.simulatedCaptures++;capture('manual',on?'started':'available');}return true;},
  GetInstantReplayEnableStatus:()=>({status:state.replay}),GetInstantReplayRunningStatus:()=>({status:state.replay,running:state.replay}),EnableInstantReplay:p=>{const on=!!p.enable;if(on!==state.replay){state.replay=on;capture('dvr',on?'enabled':'disabled');if(on)capture('dvr','started');}return true;},SaveInstantReplay:()=>{if(!state.replay)throw Error('Start simulated replay first');state.simulatedCaptures++;capture('dvr','saved');return true;},
  GetScreenshotSupport:support,CaptureScreenshot:()=>{state.simulatedCaptures++;capture('screenshot','available');return true;},
  GetRecordSettings:()=>state.video,GetInstantReplaySettings:()=>state.video,SetRecordSettings:p=>merge(state.video,p),SetInstantReplaySettings:p=>merge(state.video,p),GetLastInstantReplayLength:()=>({replayLengthSeconds:state.video.replayLengthSeconds}),GetSupportedResolutionsCodecs:()=>({resolutions:['In-game','720p HD','1080p HD','1440p HD','2160p 4K'],codecs:['H264'],defaultCodec:'H264'}),GetSupportedResolutions:()=>({resolutions:['In-game','720p HD','1080p HD','1440p HD','2160p 4K']}),GetSupportedFramerates:()=>({framerates:[30,60,120]}),GetSupportedBitrates:caps,GetSupportedBitratesFramerates:caps,GetQualityDefaultData:p=>({...state.video,...caps(p),quality:p.quality||state.video.quality}),GetHevcSupportedState:unavailable,Get4KSupport:support,
  GetMicCount:()=>({present:1}),GetMicMode:()=>({mode:state.mic}),SetMicMode:p=>{if(!['off','on','push-to-talk','ptt'].includes(p.mode))throw Error('Invalid mode');state.mic=p.mode==='ptt'?'push-to-talk':p.mode;return true;},MicPTTMode:ack,GetMicSettings:p=>p.index===-1?{index:0}:state.micSettings,SetMicSettings:p=>merge(state.micSettings,p.settings||p),
  GetAudioMode:()=>({mode:state.audio.separateTracks?'Separate':'Single'}),SetAudioMode:p=>(state.audio.separateTracks=p.mode==='Separate',true),GetAudioSettings:()=>state.audio,SetAudioSettings:p=>merge(state.audio,p.settings||p),
  GetWebcamPresent:()=>({present:true}),GetWebcamEnable:()=>({status:state.webcam,enabled:state.webcam,enable:state.webcam}),GetWebcamShown:()=>({shown:state.webcamPreview}),EnableWebcam:p=>(state.webcam=!!(p.status??p.enable),true),ToggleWebcam:()=>{state.webcam=!state.webcam;return true;},GetWebcamPreviewState:()=>({enabled:state.webcamPreview}),EnableWebcamPreview:p=>(state.webcamPreview=!!p.enable,true),
  GetIndicatorSupported:support,GetIndicatorOverlaySettings:p=>state.indicators[p.id]||{enable:false,position:'UpperRight',size:'Small'},SetIndicatorOverlaySettings:p=>(state.indicators[p.id]={...state.indicators[p.id],...copy(p.settings||p)},true),
  GetHighlightsEnable:unavailable,GetHighlightsActive:unavailable,GetNvCameraToggleState:unavailable,GetBroadcastSupported:unavailable,GetBroadcastEnableStatus:()=>({status:false}),GetBroadcastRunningStatus:()=>({status:false}),GetCustomOverlaySupport:unavailable,GetSDKInstanceActive:()=>({active:false}),GetSDKPermissions:()=>({}),GetApplicationConfigs:()=>({apps:[]}),
  SetHotkeyDynamicEnable:ack,
  SetCaptureSupported:ack,SetOverlayReady:ack,SyncShadowPlaySettings:ack,SetTelemtryInfoToShadowPlay:ack,NotifyAppOverlayState:ack
 },
 Gallery:{GetSettings:()=>({settings:state.gallery}),SetSettings:setFolder,GetDriveInfo:()=>({totalSpaceMB:0,freeSpaceMB:0,available:false}),CheckDiskSpace:()=>({lowDiskSpace:false,available:false}),EnumerateDrives:()=>({drives:[{name:'C:\\',type:'fixed'}]}),GetFolderListing:p=>({directories:localVirtualPath(p.directory)?(p.directory===fakePrefix?['Captures','Temp']:[]):p.directory==='C:\\'?['NEXT-UI-PLAYGROUND']:[],files:[]}),GetFolderCRC:()=>({crc:0}),GetAppStats:()=>({screenshots:0,videos:0}),GetRecentUGC:()=>({recents:[]}),GetAppUGC:()=>({ugc:[]}),GetHighlightsCount:()=>({count:0}),IsDirectoryWriteable:p=>({writeable:localVirtualPath(p.directory||p.path),writable:localVirtualPath(p.directory||p.path)}),CancelPathUpdate:ack,MigrateHighlightsTracker:ack},
 NvKVStorage:{Read:p=>Object.hasOwn(state.kv,p.key)?state.kv[p.key]:null,Write:p=>{if(typeof p.key==='string')state.kv[p.key]=copy(p.value);return true;},Delete:p=>{delete state.kv[p.key];return true;}},
 GraphicsSetting:{GetAIDVCSupport:unavailable,GetAIHDRSupport_V2:unavailable,GetNIS2State:unavailable}, NvCamera:{GetFreestyleWhitelisted:()=>({whitelisted:false}),GetAnselEnabledStatus:unavailable,GetFeatureSet:unavailable}, NvPerfMon:{GetRLAMonitorSupport:unavailable,CheckRLASupportedDriver:()=>({supported:false,driverVersion:0}),GetGpuInfo:()=>({gpus:[{index:0,gpuIndex:0,name:'—',gpuName:'—',available:false}],available:false}),GetDefaultLoggingPath:()=>({path:{logpath:fakePrefix+'\\Logs'}}),SetMetricSampleSize:p=>(state.perf.sampleSize=Number(p.sampleSize)||20,true),EnablePerfStatsNotification:enablePerf,LoggingToggle:p=>(state.perf.logging=!!p.enable,true),SetProcessId:ack,ResetAverageMetrics:ack,AlignLatencyMonitoringRectangle:ack,ShowFlashIndicator:ack,SetFlashIndicatorSize:ack,GetNGXOverrideState:unavailable},NvAccount:{GetUserAccountAndDeviceConsent:()=>({deviceConsent:false,accountConsent:false,userId:''})},Rise:{RiseSupported:unavailable,VqVoiceQuerySupported:unavailable,GameAssistSupported:unavailable},Diagnostics:{SendExceptionInfo:ack},NvLocalizedConfig:{GetLocalizationData:()=>({})}
};
// Explicit safe native transport commands and only real window-state/hotkey registration are delegated.
const realIpc=new Set(['Duluka/OBSNotification','Duluka/GpuPreferenceApplied','Duluka/GpuRuntimeState','Duluka/OntologyCatalogUpdated','Duluka/OntologyForegroundState','GraphicsSetting/GetUserPreferredLanguage','GraphicsSetting/SetUserPreferredLanguage','GraphicsSetting/RegisterUserPreferredLanguageChangeNotification','GraphicsSetting/UserPreferredLanguageChangeNotification','ShareServer/RegisterWindowStateChangeNotifications','ShareServer/RegisterHotkeyNotifications','ShareServer/GetHotkeyShortcut','ShareServer/SetHotkeyShortcut','ShareServer/ResetHotkeysToDefault','ShareServer/GetHotkeyMonitoring','ShareServer/SetHotkeyMonitoring','ApplicationControl/ReadGenericConfig','SystemInfo/GetSystemInfo','SystemInfo/GetDeviceId']);
const realHost=new Set(['QUERY_WIN_OPEN_OSC','QUERY_WIN_CLOSE_OSC','QUERY_OSC_DISPLAY_IS_DESKTOP_MODE','QUERY_FULLSCREEN_STATE','QUERY_OSC_SET_DISPLAY_RECTS','QUERY_OSC_SET_NOTIFIER_RECTS','QUERY_OSC_SET_PAINTING','QUERY_OSC_SET_CURSOR','QUERY_OSC_SET_INPUT_MODE','QUERY_OSC_SET_CURSOR_INFO','QUERY_OSC_SET_KEYBOARD_CAPTURE','QUERY_BROWSER_INFO','QUERY_IPC_MODULES_ACTIVE_NOTIFICATION','QUERY_IS_UI_REFRESHED','QUERY_OSC_REGISTER_CLOSE_EVENT','QUERY_OSC_REGISTER_RESIZE_EVENT','QUERY_REGISTER_APPLICATION_LIFETIME_EVENTS_CALLBACK','QUERY_REGISTER_WINDOW_EVENTS_CALLBACK','QUERY_READ_GENERIC_CONFIG','QUERY_READ_CONFIG','QUERY_OSC_GET_OPEN_STATE','QUERY_OSC_NATIVE_GALLERY_PLAYER']);
const mockPersistent = new Set(['ShareServer/RegisterCaptureStateChangeNotifications','ShareServer/RegisterGeneralNotifications','ShareServer/RegisterAppNotifications','ShareServer/CaptureSavedNotification','ShareServer/RegisterSDKNotifications','Gallery/GalleryNotifications','Gallery/GalleryUpdatedNotification','Gallery/PathChangeNotification','Gallery/TempFolderChangeNotification','NvPerfMon/RegisterPerfStatsNotifications']);
function mock(o,fn){const id=++nextId;pending.add(id);later(()=>{if(!pending.delete(id))return;try{response(o,fn());}catch(e){error(o,501,'DEV simulation: '+e.message);}});return id;}
global.cefQuery=function(opts){let c;try{c=JSON.parse(opts.request);}catch(e){return mock(opts,()=>{throw Error('Invalid query');});}const p=c.payload&&typeof c.payload==='object'?c.payload:{};
 // Real OSC: use the authoritative Capture Gateway. Pure playground retains its simulation.
 if(cfg.nativeStorageReal===true&&c.module==="ShareServer"&&["GetCaptureState","GetRecordEnableStatus","GetRecordRunningStatus","EnableRecord","CaptureSavedNotification"].includes(c.method))return prior(opts);
 if(cfg.nativeStorageReal===true&&c.module==="Duluka"&&["GetCaptureSnapshot","GetCaptureResult","GetCaptureSettings","SetCaptureOutputFolder","SetCaptureVideoSettings","SetCapturePreferences","CaptureSnapshot"].includes(c.method))return prior(opts);
 if(cfg.nativeStorageReal===true&&c.module==="ShareServer"&&["SetRecordSettings","SetInstantReplaySettings","SetDesktopCaptureEnabled"].includes(c.method))return mock(opts,()=>{throw Error("Capture settings are not configurable by this provider")});
 if(cfg.nativeStorageReal===true&&c.module==="ShareServer"&&c.method==="RegisterCaptureStateChangeNotifications"&&opts.persistent){
    // The vendor's "available" event displays RecordSaving and clears MR state.
    // Stop acceptance clears the running counter. Gallery independently confirms the saved file.
    let current=null,runtime=null,highRevision=-1,observed=null,requested=null,live=true,eventVersion=0,baselineBusy=false,baselineAgain=false;
    let resultRetryTimer=null,resultRetries=0,resultRetryExhausted=false;
    let baselineTimer=null,baselineRetries=0;
    const clearBaseline=()=>{
      if(baselineTimer!==null)clearTimeout(baselineTimer);
      baselineTimer=null;baselineRetries=0;
    };
    const identity=v=>typeof v==="string"&&/^[A-Za-z0-9_-]{1,64}$/.test(v);
    const parse=text=>{try{return JSON.parse(text)}catch(_){return null}};
    const query=(method,payload,ok,fail)=>prior({
      request:JSON.stringify({...c,module:"Duluka",method,payload}),persistent:false,
      onSuccess:text=>{if(live)ok(parse(text))},onFailure:()=>{if(live)fail?.()}
    });
    const resetResultRead=()=>{
      if(resultRetryTimer!==null)clearTimeout(resultRetryTimer);
      resultRetryTimer=null;requested=null;resultRetries=0;resultRetryExhausted=false;
    };
    const saving=(runtimeId,jobId,sessionId)=>{
      if(!observed||observed.saving||observed.runtimeId!==runtimeId||observed.jobId!==jobId||observed.sessionId!==sessionId)return;
      observed.saving=true;
      response(opts,{captureMode:"manual",recordingState:"available",nativeState:"Stopping",runtimeId,jobId,sessionId,verifiedSaved:false});
    };
    const matchesTerminal=ticket=>live&&observed===ticket&&current&&current.runtimeId===ticket.runtimeId&&current.recordingState==="Idle"&&current.lastResultJobId===ticket.jobId;
    const requestResult=ticket=>{
      if(!matchesTerminal(ticket)||requested||resultRetryTimer!==null||resultRetryExhausted)return;
      const request={ticket};requested=request;
      query("GetCaptureResult",ticket,result=>{
        if(requested!==request)return;
        requested=null;
        if(!matchesTerminal(ticket)||!result||result.runtimeId!==ticket.runtimeId||result.jobId!==ticket.jobId||result.sessionId!==ticket.sessionId)return;
        observed=null;resetResultRead();
        if(result.outcome!=="Saved"||result.verifiedSaved!==true||result.fileId!==ticket.jobId||result.relativePath!==ticket.jobId+"/recording.mp4"||!Number.isSafeInteger(result.decodedFrames)||result.decodedFrames<=0)return;
        response(opts,{captureMode:"manual",recordingState:"available",source:result.source,nativeState:"Idle",jobId:ticket.jobId,sessionId:ticket.sessionId,verifiedSaved:true,fileId:result.fileId,relativePath:result.relativePath,
          runtimeId:ticket.runtimeId,decodedFrames:result.decodedFrames,
          durationMs:Number.isSafeInteger(result.durationMs)&&result.durationMs>0?result.durationMs:null});
      },()=>{
        if(requested!==request)return;
        requested=null;
        if(!matchesTerminal(ticket))return;
        // Watch suppresses unchanged Idle snapshots. Retry only this read, never a recording command.
        if(resultRetries>=3){resultRetryExhausted=true;return}
        const delay=250*2**resultRetries++;
        resultRetryTimer=setTimeout(()=>{resultRetryTimer=null;requestResult(ticket)},delay);
      });
    };
    const apply=(snapshot,authoritative=false)=>{
      if(!live||!snapshot)return;
      if(snapshot.recordingKnown!==true||snapshot.recordingState==="Unknown"){current=null;resetResultRead();return}
      if(!identity(snapshot.runtimeId)||!Number.isSafeInteger(snapshot.revision)||snapshot.revision<0)return;
      if(runtime===snapshot.runtimeId){
        // Unknown invalidates current state, not the same-runtime revision high-water mark.
        if(snapshot.revision<highRevision)return;
        if(snapshot.revision===highRevision){
          if(current)return;
          if(!authoritative){baseline();return}
        }
      }else{runtime=snapshot.runtimeId;highRevision=-1;observed=null;resetResultRead()}
      highRevision=snapshot.revision;current=snapshot;
      const job=snapshot.activeJob;
      if(snapshot.recordingState==="Recording"&&job&&identity(job.jobId)&&identity(job.sessionId)){
        resetResultRead();
        if(!observed||observed.jobId!==job.jobId||observed.sessionId!==job.sessionId){
          observed={runtimeId:runtime,jobId:job.jobId,sessionId:job.sessionId};
          response(opts,{captureMode:"manual",recordingState:"started",captureMethod:job.source==="Synthetic"?"synthetic-test":"manual",source:job.source,nativeState:"Recording",jobId:job.jobId,sessionId:job.sessionId,
            runtimeId:runtime,startedAt:typeof job.startedAt==="string"?job.startedAt:null,
            elapsedMs:Number.isSafeInteger(job.elapsedMs)&&job.elapsedMs>=0?job.elapsedMs:null});
        }
        return;
      }
      if(job?.stopRequested===true&&["Stopping","Draining","Finalizing","Verifying"].includes(snapshot.recordingState)){
        saving(runtime,job.jobId,job.sessionId);
      }
      if(!observed||!matchesTerminal(observed)){resetResultRead();return}
      if(observed.saving){observed=null;resetResultRead();return}
      requestResult(observed);
    };
    const baseline=()=>{
      if(!live)return;
      if(baselineBusy){baselineAgain=true;return}
      baselineBusy=true;const stamp=eventVersion;
      const done=()=>{baselineBusy=false;if(baselineAgain){baselineAgain=false;baseline()}};
      const finish=snapshot=>{
        if(stamp===eventVersion){
          apply(snapshot,true);
          // Watch deduplicates stable snapshots. A failed read on reconnect
          // needs a bounded retry even when no further event arrives.
          if(snapshot?.recordingKnown===true)clearBaseline();
          else if(!baselineAgain&&baselineRetries<3){
            baselineTimer=setTimeout(()=>{baselineTimer=null;baseline()},250*2**baselineRetries++);
          }
        }
        done();
      };
      query("GetCaptureSnapshot",{},finish,()=>finish(null));
    };
    const id=prior({...opts,request:JSON.stringify({...c,module:"Duluka",method:"CaptureSnapshot"}),onSuccess:text=>{
      if(!live)return;
      const snapshot=parse(text);
      clearBaseline();
      if(snapshot?.stopAccepted===true){saving(snapshot.runtimeId,snapshot.jobId,snapshot.sessionId);return}
      if(snapshot?.resync===true){baseline();return}
      eventVersion++;apply(snapshot);
    }});
    realCaptureSubs.set(id,()=>{live=false;clearBaseline();resetResultRead()});
    baseline();
    return id;
 }
 if(!isPlayground){
    if(c.command!=='QUERY_IPC_EXTENSION_MESSAGE'||c.module!=='NvPerfMon')return prior(opts);
    const k=key(c.module,c.method);
    if(k==='NvPerfMon/GetGpuInfo')return gpuInfo(opts);
    if(k==='NvPerfMon/RegisterPerfStatsNotifications'&&opts.persistent){const id=++nextId;subs.set(id,{key:k,opts});if(state.perf.enabled&&perfTimer===null)publishPerf();return id;}
    if(k==='NvPerfMon/EnablePerfStatsNotification')return mock(opts,()=>enablePerf(p));
    if(k==='NvPerfMon/SetMetricSampleSize')return mock(opts,()=>{state.perf.sampleSize=Number(p.sampleSize)||20;return true;});
    if(k==='NvPerfMon/GetRLAMonitorSupport'||k==='NvPerfMon/CheckRLASupportedDriver')return mock(opts,()=>({support:false,supported:false,available:false}));
    return prior(opts);
 }
 if(c.command==='QUERY_OSC_GET_FPS')return mock(opts,()=>({fps:state.fps,ok:true}));
 if(c.command==='QUERY_OSC_SET_FPS')return mock(opts,()=>{const n=Number(p.fps??c.fps??c.payload);if(!Number.isFinite(n)||n<60||n>240)throw Error('Invalid FPS');state.fps=n;return {fps:n,ok:true};});
 if(['QUERY_WRITE_CONFIG','QUERY_WRITE_GENERIC_CONFIG','QUERY_REMOVE_FROM_GENERIC_CONFIG','QUERY_CACHE_SHARED_STORAGE','QUERY_POST_CACHE_UPDATE_SHARED_STORAGE','QUERY_WRITE_SHARED_STORAGE','QUERY_REMOVE_FROM_SHARED_STORAGE','QUERY_READ_SHARED_STORAGE'].includes(c.command))return mock(opts,()=>{const k=JSON.stringify(p.path??c.path??'');if(c.command==='QUERY_READ_SHARED_STORAGE')return state.kv[k]??null;if(c.command.includes('REMOVE'))delete state.kv[k];else if('data' in p)state.kv[k]=copy(p.data);return true;});
 if(c.command!=='QUERY_IPC_EXTENSION_MESSAGE')return realHost.has(c.command)?prior(opts):mock(opts,()=>{throw Error('Unsupported native command');});
 const k=key(c.module,c.method);if(cfg.nativeStorageReal===true&&c.module==="Gallery"&&["GetSettings","SetSettings","EnumerateDrives","GetFolderListing","GetDriveInfo","IsDirectoryWriteable","GetFolderCRC","GetRecentUGC","GetAppStats","GetAppUGC","OpenFileLocation","GetFileMetadata","GetThumbnail","GetImageFileDimensions","RemoveGalleryItem","GalleryNotifications","GalleryUpdatedNotification","PathChangeNotification","TempFolderChangeNotification","GalleryCapStateChangeNotification","MontageNotification"].includes(c.method))return prior(opts);if(c.module==='NvKVStorage'&&(c.method==='Notification'||p.key==='userThemePreference'))return prior(opts);if(realIpc.has(k))return prior(opts);
 if(k==='NvPerfMon/GetGpuInfo'&&typeof global.fetch==='function')return gpuInfo(opts);
 if(opts.persistent&&mockPersistent.has(k)){const id=++nextId;subs.set(id,{key:k,opts});if(k==='NvPerfMon/RegisterPerfStatsNotifications'&&state.perf.enabled&&perfTimer===null)publishPerf();return id;}
 const group=Object.hasOwn(handlers,c.module)?handlers[c.module]:null;const fn=group&&Object.hasOwn(group,c.method)?group[c.method]:null;return mock(opts,()=>{if(typeof fn!=='function')throw Error('Unsupported IPC '+k);return copy(fn(p));});};
global.cefQueryCancel=function(id){if(realCaptureSubs.has(id)){realCaptureSubs.get(id)();realCaptureSubs.delete(id);if(priorCancel)priorCancel(id);return;}if(subs.delete(id)){if(![...subs.values()].some(r=>r.key==='NvPerfMon/RegisterPerfStatsNotifications'))stopPerfTimer();return;}if(pending.delete(id))return;if(id<=1000000000&&priorCancel)priorCancel(id);};
if(isPlayground)global.__nextPlayground=Object.freeze({snapshot:()=>copy(state),mode:'DEV SIMULATION - no real capture or files'});
})(typeof window!=='undefined'?window:globalThis);

/* NEXT original OSC Gallery media-source compatibility */
(function () {
  'use strict'; if(!window.__CRIMSON_CONFIG__?.nativeStorageReal || !window.document || !window.MutationObserver) return;

  // OSC Gallery playback bridge. Convert local file: URLs from NVIDIA's
  // existing Video Editor into read-only HTTP WebM segments.
    function filePath(value) {
    if (typeof value !== 'string') return null;
    try {
      var u = new URL(value, location.href);
      if (u.origin !== location.origin || u.pathname !== '/__crimson/gallery-media') return null;
      return u.searchParams.get('file');
    } catch (_) { return null; }
  }

// Native media only; original Gallery component remains the owner of play/seek/volume UI.
  var nativeSequence = 0, nativeActive = null;
  function nativeQuery(state, op, fields) {
    return new Promise(function (resolve, reject) {
      if (typeof window.cefQuery !== 'function') { reject(new Error('native host unavailable')); return; }
      window.cefQuery({
        request: JSON.stringify(Object.assign({command:'QUERY_OSC_NATIVE_GALLERY_PLAYER',session:state.id,op:op},fields||{})),
        onSuccess:function(raw){try{var data=JSON.parse(raw);if(!data.ok)throw new Error(data.error||'native media unavailable');resolve(data);}catch(e){reject(e);}},
        onFailure:function(code,msg){reject(new Error(msg||('native media '+code)));}
      });
    });
  }
  function nativeBounds(video) {
    var r=video.getBoundingClientRect();
    if (!(r.width>0&&r.height>0)) {
      var p=video.closest('.preview-container');
      if(p) r=p.getBoundingClientRect();
    }
    var holes=[],preview=video.closest("igo-preview");
    if(preview)preview.querySelectorAll(".video-overlay-button .circle-play,.video-overlay-button .nav-button,.navigation-buttons .nav-button").forEach(function(el){
      for(var p=el;p&&p!==preview;p=p.parentElement){var css=getComputedStyle(p);if(css.display==="none"||css.visibility==="hidden"||Number(css.opacity)===0)return;}
      var a=el.getBoundingClientRect();if(a.width>0&&a.height>0&&a.right>r.left&&a.left<r.right&&a.bottom>r.top&&a.top<r.bottom)holes.push({x:a.left-2,y:a.top-2,width:a.width+4,height:a.height+4});
    });
    return {x:r.left,y:r.top,width:r.width,height:r.height,viewportWidth:window.innerWidth,viewportHeight:window.innerHeight,visible:r.width>0&&r.height>0&&video.isConnected&&!document.hidden,holes:holes};
  }
  function nativeStart(video,filename,source) {
    var old=video.__nvNativePlayback;
    if(old&&!old.disposed&&old.file===filename)return;
    if(old)old.dispose();
    if(nativeActive&&!nativeActive.disposed)nativeActive.dispose();
    var segmented=video.__nvSegmentPlayback;if(segmented)segmented.dispose();
    var state={id:String(Date.now())+'-'+(++nativeSequence),file:filename,disposed:false,failed:false,opened:false,ready:false,source:source,position:0,duration:NaN,width:0,height:0,paused:true,muted:!!video.muted,volume:Number(video.volume),started:performance.now(),timer:null,rectKey:'',props:new Map(),observer:null,cleared:false};
    video.__nvNativePlayback=state; nativeActive=state;
    var srcDescriptor=Object.getOwnPropertyDescriptor(HTMLMediaElement.prototype,'src'),browserLoad=HTMLMediaElement.prototype.load;
    function event(name){if(!state.disposed)video.dispatchEvent(new Event(name));}
    function define(name,descriptor){state.props.set(name,Object.getOwnPropertyDescriptor(video,name));Object.defineProperty(video,name,Object.assign({configurable:true},descriptor));}
    function restore(){state.props.forEach(function(prev,k){try{if(prev)Object.defineProperty(video,k,prev);else delete video[k];}catch(_){}});state.props.clear();}
    state.dispose=function(){
      if(state.disposed)return;state.disposed=true;if(state.timer!==null)clearTimeout(state.timer);state.observer?.disconnect();
      if(state.opened)nativeQuery(state,'close').catch(function(){});
      restore();if(video.__nvNativePlayback===state)delete video.__nvNativePlayback;if(nativeActive===state)nativeActive=null;
    };
    function fail(e){
      if(state.disposed||state.failed)return;
      state.failed=true;
      if(!state.ready && video.isConnected && video.__nvNativePlayback===state){
        console.warn('[NEXT Gallery] Native preview unavailable, using source-size segments',e);
        state.dispose();start(video,filename);return;
      }
      console.error('NEXT Gallery native playback',e);event('error');state.dispose();
    }
    function control(action,value) {
      if(state.disposed||!state.opened)return Promise.reject(new Error('native media not ready'));
      return nativeQuery(state,'control',{action:action,value:Number(value)||0});
    }
    function geometry(){
      if(state.disposed||!state.opened)return;
      var b=nativeBounds(video),key=JSON.stringify(b);
      if(key!==state.rectKey){state.rectKey=key;nativeQuery(state,'rect',b).catch(fail);}
    }
    function poll(){
      if(state.disposed)return;if(!video.isConnected){state.dispose();return;}
      nativeQuery(state,'state').then(function(info){
        if(state.disposed)return;
        var wasPaused=state.paused, wasReady=state.ready;
        state.position=Number(info.position)||0;state.duration=Number(info.duration)||NaN;
        state.width=Number(info.width)||0;state.height=Number(info.height)||0;
        state.paused=info.status!==2;state.ready=!!info.ready;
        if(state.ready&&!wasReady){
          console.info('[NEXT Gallery Native] source='+state.width+'x'+state.height+' ready_ms='+Math.round(performance.now()-state.started)+' mf_ms='+info.firstReadyMs);
          event('loadedmetadata');event('loadeddata');event('canplay');
        }
        if(wasReady&&wasPaused!==state.paused)event(state.paused?'pause':'play');
        if(state.ready&&!state.paused)event('timeupdate');
        if(state.ready&&state.duration>0&&state.position>=state.duration-0.025&&state.paused)event('ended');
        if(!state.ready&&performance.now()-state.started>8000)throw new Error('native media readiness timed out');
        geometry();state.timer=setTimeout(poll,state.ready?(state.paused?300:100):35);
      }).catch(fail);
    }
    nativeQuery(state,'capability').then(async function(){
      if(state.disposed)return;
      // Keep the real HTML video element in the layout. Only the media implementation is replaced.
      define('src',{get:function(){return state.source;},set:function(value){
        var f=filePath(value);if(f===state.file){state.source=String(value);return;}
        state.dispose();srcDescriptor.set.call(video,value);
      }});
      define('currentSrc',{get:function(){return state.source;}});
      define('videoWidth',{get:function(){return state.width;}});
      define('videoHeight',{get:function(){return state.height;}});
      define('duration',{get:function(){return state.duration;}});
      define('readyState',{get:function(){return state.ready?4:0;}});
      define('paused',{get:function(){return state.paused;}});
      define('ended',{get:function(){return state.ready&&state.paused&&state.position>=state.duration-0.025;}});
      define('currentTime',{get:function(){return state.position;},set:function(v){if(!isFinite(v)||v<0)return;control(3,v).then(function(){if(!state.disposed){event('seeking');event('seeked');}}).catch(fail);}});
      define('volume',{get:function(){return state.volume;},set:function(v){if(!isFinite(v))return;state.volume=Math.max(0,Math.min(1,v));if(state.opened)control(5,state.volume).catch(fail);}});
      define('muted',{get:function(){return state.muted;},set:function(v){state.muted=!!v;if(state.opened)control(4,state.muted?1:0).catch(fail);}});
      define('play',{value:function(){return control(1,0).then(function(){if(!state.disposed){state.paused=false;event('play');}});},writable:true});
      define('pause',{value:function(){if(state.opened)control(2,0).then(function(){if(!state.disposed){state.paused=true;event('pause');}}).catch(fail);},writable:true});
      define('load',{value:function(){},writable:true});
      // Cancel the browser's own decoder. The native player reads the original file directly.
      state.cleared=true;video.removeAttribute('src');
      video.querySelectorAll('source[src]').forEach(function(el){el.removeAttribute('src');});
      try{browserLoad.call(video);}catch(_){}
      var b=nativeBounds(video);
      if(!(b.width>0&&b.height>0)) {
        // The first mutation may run before Angular finishes layout.
        for(var i=0;i<8 && !state.disposed && !(b.width>0&&b.height>0);i++){
          await new Promise(function(resolve){setTimeout(resolve,16);});b=nativeBounds(video);
        }
        if(state.disposed)return;
        if(!(b.width>0&&b.height>0))throw new Error('native preview has no layout geometry');
      }
      return nativeQuery(state,'open',Object.assign({file:filename,volume:state.volume,muted:state.muted,autoplay:!!video.autoplay},b)).then(function(){
        if(state.disposed){nativeQuery(state,'close').catch(function(){});return}
        state.opened=true;state.rectKey=JSON.stringify(b);
        if(window.ResizeObserver){state.observer=new ResizeObserver(geometry);state.observer.observe(video);}
        poll();
      });
    },function(){
      // No desktop surface in game mode. Keep the in-overlay compatibility path.
      if(state.disposed)return;state.dispose();start(video,filename);
    }).catch(fail);
  }

function start(video, filename) {
    var old = video.__nvSegmentPlayback;
    if (old && !old.disposed && !old.failed && old.file === filename) return;
    if (old) old.dispose();

    var disposed = false, failed = false, fetching = false;
    var media = null, videoBuffer = null, audioBuffer = null;
    var objectUrl = null, controller = null, infoController = null, info = null;
    var generation = 0, inFlightStart = -1, appended = Object.create(null);
    var listeners = [];
    var state = {
      file: filename,
      disposed: false,
      dispose: function () {
        if (disposed) return;
        disposed = state.disposed = true;
        generation++;
        if (controller) controller.abort();
        if (infoController) infoController.abort();
        controller = infoController = null;
        listeners.forEach(function (item) { item[0].removeEventListener(item[1], item[2]); });
        listeners = [];
        if (video.__nvSegmentPlayback === state) video.__nvSegmentPlayback = null;
        // Release this session's decoder, never a newly selected clip's source.
        if (objectUrl && video.getAttribute('src') === objectUrl) {
          try { video.pause(); video.removeAttribute('src'); video.load(); } catch (_) {}
        }
        if (objectUrl) URL.revokeObjectURL(objectUrl);
        objectUrl = null; videoBuffer = audioBuffer = media = null;
      }
    };
    video.__nvSegmentPlayback = state;

    function listen(target, event, handler) {
      target.addEventListener(event, handler);
      listeners.push([target, event, handler]);
    }
    function fail(error) {
      if (disposed || failed || (error && error.name === 'AbortError')) return;
      failed = true; state.failed = true; if(controller)controller.abort(); if(infoController)infoController.abort();
      console.error('Gallery segment playback failed', error);
      video.dispatchEvent(new Event('error'));
    }
    function bufferedAt(buffer, time) {
      if (!buffer) return false;
      for (var i = 0; i < buffer.buffered.length; i++) {
        if (buffer.buffered.start(i) <= time + 0.08 &&
            buffer.buffered.end(i) > time + 0.08) return true;
      }
      return false;
    }
    function currentSegment() {
      var t = Math.min(Math.max(0, Number(video.currentTime) || 0), Math.max(0, info.duration - 0.001));
      return Math.floor(t / info.segmentDuration) * info.segmentDuration;
    }
    function mediaBufferedAt(time) {
      return bufferedAt(videoBuffer, time) && (!audioBuffer || bufferedAt(audioBuffer, time));
    }
    function bufferEndAt(buffer, time) {
      if (!buffer) return Number.POSITIVE_INFINITY;
      for (var i = 0; i < buffer.buffered.length; i++) {
        if (buffer.buffered.start(i) <= time + 0.08 && buffer.buffered.end(i) > time + 0.08)
          return buffer.buffered.end(i);
      }
      return time;
    }
    function hasRange(buffer, start, end) {
      if (!buffer || end <= start) return false;
      for (var i = 0; i < buffer.buffered.length; i++)
        if (buffer.buffered.start(i) < end - 0.1 && buffer.buffered.end(i) > start + 0.1) return true;
      return false;
    }
    function trimOutsideWindow(time) {
      // Prioritize the target of a fresh seek, then release distant ranges.
      if (!mediaBufferedAt(time)) return false;
      var seg = info.segmentDuration;
      var lower = Math.max(0, Math.floor((time - 8) / seg) * seg);
      var upper = Math.min(info.duration, Math.ceil((time + 8) / seg) * seg);
      var range = lower > 0 && (hasRange(videoBuffer, 0, lower) || hasRange(audioBuffer, 0, lower))
        ? [0, lower] : upper < info.duration && (hasRange(videoBuffer, upper, info.duration) || hasRange(audioBuffer, upper, info.duration))
        ? [upper, info.duration] : null;
      if (!range) return false;
      Object.keys(appended).forEach(function (key) {
        var at = Number(key);
        if (at >= range[0] && at < range[1]) delete appended[key];
      });
      try {
        if (hasRange(videoBuffer, range[0], range[1])) videoBuffer.remove(range[0], range[1]);
        if (hasRange(audioBuffer, range[0], range[1])) audioBuffer.remove(range[0], range[1]);
      } catch (error) { fail(error); }
      return true;
    }
    function cancelPending() {
      if (!fetching) return;
      generation++;
      fetching = false;
      inFlightStart = -1;
      if (controller) controller.abort();
      controller = null;
    }
    function onSeek() {
      if (disposed || failed || !info) return;
      var target = currentSegment();
      if (fetching && target !== inFlightStart) cancelPending();
      pump();
    }
    function pump() {
      if (disposed || failed || !info || !videoBuffer) return;
      if (!document.documentElement.contains(video)) { state.dispose(); return; }
      var time = Number(video.currentTime) || 0;
      if (!isFinite(time) || time < 0) time = 0;

      // A seek must win against old prefetch requests. Never append stale
      // media after a different timeline position is requested.
      if (fetching && currentSegment() !== inFlightStart &&
          !mediaBufferedAt(time)) cancelPending();
      if (fetching || videoBuffer.updating || (audioBuffer && audioBuffer.updating)) return;

      if (trimOutsideWindow(time)) return;
      var start = currentSegment();
      // Both audio and video must cover the current timeline position.
      if (mediaBufferedAt(time)) {
        var end = Math.min(bufferEndAt(videoBuffer, time), bufferEndAt(audioBuffer, time));
        // A paused seek near a segment boundary still needs enough future data to decode the target frame.
        if ((video.paused && !video.seeking && video.readyState >= 2) || end - time > 4) return;
        start = Math.floor((end + 0.1) / info.segmentDuration) * info.segmentDuration;
      }
      if (start >= info.duration) return;
      if (appended[start]) {
        // May have been evicted by the media engine after a seek.
        if (mediaBufferedAt(start + 0.2)) return;
        delete appended[start];
      }

      fetching = true;
      inFlightStart = start;
      var token = ++generation;
      controller = window.AbortController ? new AbortController() : null;
      var options = controller ? { signal: controller.signal } : {};
      var base = new URL('/__crimson/gallery-media?mode=segment', location.href);
      base.searchParams.set('file', filename);
      base.searchParams.set('segment', String(start));
      function get(track) {
        var endpoint = new URL(base.href);
        endpoint.searchParams.set('track', track);
        return fetch(endpoint.href, options).then(function (response) {
          if (!response.ok) throw new Error('Gallery ' + track + ' segment HTTP ' + response.status);
          return response.arrayBuffer();
        });
      }
      Promise.all([get('video'), info.audio ? get('audio') : Promise.resolve(null)]).then(function (parts) {
        if (disposed || token !== generation) return;
        if (videoBuffer.updating || (audioBuffer && audioBuffer.updating)) return;
        // No SourceBuffer.abort() here: aborting before every append resets
        // the parser and can break playback after seeking.
        videoBuffer.appendBuffer(parts[0]);
        if (audioBuffer && parts[1]) audioBuffer.appendBuffer(parts[1]);
        appended[start] = true;
      }).catch(function (error) {
        if (token === generation) fail(error);
      }).then(function () {
        if (disposed || token !== generation) return;
        fetching = false;
        controller = null;
        inFlightStart = -1;
        pump();
      });
    }

    var url = new URL('/__crimson/gallery-media?mode=info', location.href);
    url.searchParams.set('file', filename);
    infoController = window.AbortController ? new AbortController() : null;
    fetch(url.href, infoController ? {signal:infoController.signal} : {}).then(function (response) {
      if (!response.ok) throw new Error('Gallery playback info HTTP ' + response.status);
      return response.json();
    }).then(function (data) {
      if (disposed) return;
      if (!data || !(data.duration > 0) || !(data.segmentDuration > 0) ||
          !isFinite(data.duration) || !isFinite(data.segmentDuration)) {
        throw new Error('Invalid Gallery playback metadata');
      }
      infoController = null; info = data;
      var videoMime = 'video/webm; codecs="vp8"';
      var audioMime = 'audio/webm; codecs="vorbis"';
      if (!window.MediaSource || !MediaSource.isTypeSupported(videoMime) ||
          (info.audio && !MediaSource.isTypeSupported(audioMime))) {
        throw new Error('CEF MediaSource WebM codec is unsupported');
      }
      media = new MediaSource();
      listen(media, 'sourceopen', function () {
        if (disposed || videoBuffer) return;
        try {
          videoBuffer = media.addSourceBuffer(videoMime);
          videoBuffer.mode = 'segments';
          videoBuffer.timestampOffset = -0.05;
          listen(videoBuffer, 'updateend', pump);
          listen(videoBuffer, 'error', fail);
          if (info.audio) {
            audioBuffer = media.addSourceBuffer(audioMime);
            audioBuffer.mode = 'segments';
            audioBuffer.timestampOffset = -0.05;
            listen(audioBuffer, 'updateend', pump);
            listen(audioBuffer, 'error', fail);
          }
          media.duration = info.duration;
          pump();
        } catch (error) { fail(error); }
      });
      listen(media, 'error', fail);
      listen(video, 'timeupdate', pump); listen(video, 'play', pump); listen(video, 'waiting', pump);
      listen(video, 'seeking', onSeek);
      listen(video, 'loadedmetadata', function () {
        if (!disposed && video.autoplay) {
          var playing = video.play();
          if (playing && playing.catch) playing.catch(function () {});
        }
      });
      objectUrl = URL.createObjectURL(media);
      video.src = objectUrl;
      video.load();
    }).catch(fail);
  }

  function rewrite(element) {
    if (!element || !element.getAttribute) return;
    var source = element.getAttribute('src');
    var video = element.tagName === 'VIDEO' ? element : element.parentElement;
    if (!video || video.tagName !== 'VIDEO') return;
    var filename = filePath(source);
    if (filename) { var ext = filename.split(".").pop().toLowerCase(); var direct = ext==="webm" ? video.canPlayType("video/webm") : ["mp4","m4v","mov"].includes(ext) ? video.canPlayType('video/mp4; codecs="avc1.42E01E"') : ""; // Prefer original bytes. The desktop host checks focus and Gallery access
      // before it lets Media Foundation decode H.264 on the OSC surface.
      var native=video.__nvNativePlayback;
      if(native && native.file!==filename) native.dispose();
      if(direct){
        if(video.__nvSegmentPlayback)video.__nvSegmentPlayback.dispose();
      } else if(typeof window.cefQuery==='function' && ['mp4','m4v','mov'].includes(ext)) {
        nativeStart(video,filename,source);
      } else start(video,filename);
    }
    else if ((element === video || !video.getAttribute('src')) && (!source || source.indexOf('blob:') !== 0) &&
             video.__nvSegmentPlayback && !video.__nvSegmentPlayback.disposed) {
      video.__nvSegmentPlayback.dispose();
    }
  }
  function scan(node) {
    if (!node || node.nodeType !== 1) return;
    if (node.matches('video[src],source[src]')) rewrite(node);
    var list = node.querySelectorAll('video[src],source[src]');
    for (var i = 0; i < list.length; i++) rewrite(list[i]);
  }
  // The host hot-loader can inject this script as well as index.html. Replace
  // its previous observer so a reload does not leave multiple watchers active.
  var previousObserver = window.__nvGalleryMediaObserver;
  if (previousObserver) previousObserver.disconnect();
  scan(document.documentElement);
  var observer = new MutationObserver(function (changes) {
    for (var i = 0; i < changes.length; i++) {
      var change = changes[i];
      if (change.type === 'attributes') rewrite(change.target);
      else {
        for (var j = 0; j < change.addedNodes.length; j++) scan(change.addedNodes[j]);
        for (var k = 0; k < change.removedNodes.length; k++) {
          var node = change.removedNodes[k];
          if (node.nodeType !== 1) continue;
          var videos = node.tagName === 'VIDEO' ? [node] : node.querySelectorAll('video');
          for (var v = 0; v < videos.length; v++) {
            if (document.documentElement.contains(videos[v])) continue; if (videos[v].__nvNativePlayback) videos[v].__nvNativePlayback.dispose();
            if (videos[v].__nvSegmentPlayback) videos[v].__nvSegmentPlayback.dispose();
          }
        }
      }
    }
  });
  observer.observe(document.documentElement, {
    childList: true, attributes: true, attributeFilter: ['src'], subtree: true
  });
  window.__nvGalleryMediaObserver = observer;
})();