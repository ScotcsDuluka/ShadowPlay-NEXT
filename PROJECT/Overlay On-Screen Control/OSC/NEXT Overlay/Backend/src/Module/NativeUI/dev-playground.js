/* DEV settings simulator. Hardware statistics use the same-origin SDK Viewer bridge. */
(function (global) {
'use strict';
if (!global.__CRIMSON_CONFIG__?.nativeUiPlayground || global.__nextPlayground) return;
const prior = global.cefQuery, priorCancel = global.cefQueryCancel;
const cfg = global.__CRIMSON_CONFIG__;
const copy = v => v == null ? v : JSON.parse(JSON.stringify(v));
const state = {record:false,replay:false,mic:'off',webcam:false,webcamPreview:false,desktop:true,fps:120,
    video:{quality:'VeryGood',resolution:'1080p HD',framerate:60,bitrateBps:20000000,replayLengthSeconds:300,codec:'H264'},
    audio:{systemVolumePercent:100,separateTracks:false},micSettings:{index:0,name:'—',id:'dev-preview-mic',muted:false,enabled:true,volumePercent:100,boostPercent:0},
    gallery:{path:'C:\\NEXT-UI-PLAYGROUND\\Captures',tempFolderPath:'C:\\NEXT-UI-PLAYGROUND\\Temp',capacity:{enabled:false,capacityPercent:100,totalDiskSpaceMB:0,usageMB:0}},
    indicators:{},kv:Object.create(null),simulatedCaptures:0,perf:{enabled:false,logging:false,sampleSize:20}};
let nextId=1000000000;
const subs=new Map(),pending=new Set();
const key=(m,n)=>m+'/'+n;
const ack=()=>true;
const merge=(dst,p)=>{if(p&&typeof p==='object') for(const [k,v] of Object.entries(p)) if(Object.prototype.hasOwnProperty.call(dst,k))dst[k]=copy(v);return true;};
const response=(o,v)=>{try{o.onSuccess?.(JSON.stringify(v===undefined?null:v));}catch(e){}};
const error=(o,code,msg)=>{try{o.onFailure?.(code,msg);}catch(e){}};
const later=(fn)=>setTimeout(fn,0);
const emit=(m,n,value)=>{for(const [id,r] of subs) if(r.key===key(m,n))later(()=>{if(subs.has(id))response(r.opts,value);});};
// Preserve the native PerfMon shape. A missing sample clears stale hardware values.
let perfTimer=null, perfGeneration=0, perfDelay=500, perfBusy=false;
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
                && s.gpusPerfStats.length && s.gpusPerfStats.every((g,i)=>g?.gpuIndex===i)) return s;
        }
    }catch(e){ /* Helper unavailable, clear values on this tick. */ }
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
function stopPerfTimer(){
    ++perfGeneration;
    if(perfTimer!==null)clearTimeout(perfTimer);
    perfTimer=null;perfBusy=false;
}
async function publishPerf(){
    if(perfBusy)return;
    if(!state.perf.enabled||![...subs.values()].some(r=>r.key==='NvPerfMon/RegisterPerfStatsNotifications')){
        stopPerfTimer();return;
    }
    perfBusy=true;
    const generation=perfGeneration;
    const sample=await viewerSample();
    if(generation!==perfGeneration)return;
    perfBusy=false;
    for(const [id,r] of subs){
        if(r.key==='NvPerfMon/RegisterPerfStatsNotifications')later(()=>{
            if(generation===perfGeneration&&subs.has(id))response(r.opts,sample);
        });
    }
    perfTimer=setTimeout(publishPerf,perfDelay);
}
function enablePerf(p){
    state.perf.enabled=!!p.isEnable;
    perfDelay=Math.min(2000,Math.max(500,Number(p.intervalMS)||500));
    stopPerfTimer();
    if(state.perf.enabled)publishPerf();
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
const realIpc=new Set(['Duluka/OBSNotification','Duluka/GpuPreferenceApplied','Duluka/GpuRuntimeState','GraphicsSetting/GetUserPreferredLanguage','GraphicsSetting/SetUserPreferredLanguage','GraphicsSetting/RegisterUserPreferredLanguageChangeNotification','GraphicsSetting/UserPreferredLanguageChangeNotification','ShareServer/RegisterWindowStateChangeNotifications','ShareServer/RegisterHotkeyNotifications','ShareServer/GetHotkeyShortcut','ShareServer/SetHotkeyShortcut','ShareServer/ResetHotkeysToDefault','ShareServer/GetHotkeyMonitoring','ShareServer/SetHotkeyMonitoring','ApplicationControl/ReadGenericConfig','SystemInfo/GetSystemInfo','SystemInfo/GetDeviceId']);
const realHost=new Set(['QUERY_WIN_OPEN_OSC','QUERY_WIN_CLOSE_OSC','QUERY_OSC_DISPLAY_IS_DESKTOP_MODE','QUERY_FULLSCREEN_STATE','QUERY_OSC_SET_DISPLAY_RECTS','QUERY_OSC_SET_NOTIFIER_RECTS','QUERY_OSC_SET_PAINTING','QUERY_OSC_SET_CURSOR','QUERY_OSC_SET_INPUT_MODE','QUERY_OSC_SET_CURSOR_INFO','QUERY_OSC_SET_KEYBOARD_CAPTURE','QUERY_BROWSER_INFO','QUERY_IPC_MODULES_ACTIVE_NOTIFICATION','QUERY_IS_UI_REFRESHED','QUERY_OSC_REGISTER_CLOSE_EVENT','QUERY_OSC_REGISTER_RESIZE_EVENT','QUERY_REGISTER_APPLICATION_LIFETIME_EVENTS_CALLBACK','QUERY_REGISTER_WINDOW_EVENTS_CALLBACK','QUERY_READ_GENERIC_CONFIG','QUERY_READ_CONFIG','QUERY_OSC_GET_OPEN_STATE']);
const mockPersistent = new Set(['ShareServer/RegisterCaptureStateChangeNotifications','ShareServer/RegisterGeneralNotifications','ShareServer/RegisterAppNotifications','ShareServer/CaptureSavedNotification','ShareServer/RegisterSDKNotifications','Gallery/GalleryNotifications','Gallery/GalleryUpdatedNotification','Gallery/PathChangeNotification','Gallery/TempFolderChangeNotification','NvPerfMon/RegisterPerfStatsNotifications']);
function mock(o,fn){const id=++nextId;pending.add(id);later(()=>{if(!pending.delete(id))return;try{response(o,fn());}catch(e){error(o,501,'DEV simulation: '+e.message);}});return id;}
global.cefQuery=function(opts){let c;try{c=JSON.parse(opts.request);}catch(e){return mock(opts,()=>{throw Error('Invalid query');});}const p=c.payload&&typeof c.payload==='object'?c.payload:{};
 if(c.command==='QUERY_OSC_GET_FPS')return mock(opts,()=>({fps:state.fps,ok:true}));
 if(c.command==='QUERY_OSC_SET_FPS')return mock(opts,()=>{const n=Number(p.fps??c.fps??c.payload);if(!Number.isFinite(n)||n<60||n>240)throw Error('Invalid FPS');state.fps=n;return {fps:n,ok:true};});
 if(['QUERY_WRITE_CONFIG','QUERY_WRITE_GENERIC_CONFIG','QUERY_REMOVE_FROM_GENERIC_CONFIG','QUERY_CACHE_SHARED_STORAGE','QUERY_POST_CACHE_UPDATE_SHARED_STORAGE','QUERY_WRITE_SHARED_STORAGE','QUERY_REMOVE_FROM_SHARED_STORAGE','QUERY_READ_SHARED_STORAGE'].includes(c.command))return mock(opts,()=>{const k=JSON.stringify(p.path??c.path??'');if(c.command==='QUERY_READ_SHARED_STORAGE')return state.kv[k]??null;if(c.command.includes('REMOVE'))delete state.kv[k];else if('data' in p)state.kv[k]=copy(p.data);return true;});
 if(c.command!=='QUERY_IPC_EXTENSION_MESSAGE')return realHost.has(c.command)?prior(opts):mock(opts,()=>{throw Error('Unsupported native command');});
 const k=key(c.module,c.method);if(c.module==='NvKVStorage'&&(c.method==='Notification'||p.key==='userThemePreference'))return prior(opts);if(realIpc.has(k))return prior(opts);
 if(k==='NvPerfMon/GetGpuInfo'&&typeof global.fetch==='function')return gpuInfo(opts);
 if(opts.persistent&&mockPersistent.has(k)){const id=++nextId;subs.set(id,{key:k,opts});if(k==='NvPerfMon/RegisterPerfStatsNotifications'&&state.perf.enabled&&perfTimer===null)publishPerf();return id;}
 const group=Object.hasOwn(handlers,c.module)?handlers[c.module]:null;const fn=group&&Object.hasOwn(group,c.method)?group[c.method]:null;return mock(opts,()=>{if(typeof fn!=='function')throw Error('Unsupported IPC '+k);return copy(fn(p));});};
global.cefQueryCancel=function(id){if(subs.delete(id)){if(![...subs.values()].some(r=>r.key==='NvPerfMon/RegisterPerfStatsNotifications'))stopPerfTimer();return;}if(pending.delete(id))return;if(id<=1000000000&&priorCancel)priorCancel(id);};
global.__nextPlayground=Object.freeze({snapshot:()=>copy(state),mode:'DEV SIMULATION - no real capture or files'});
})(typeof window!=='undefined'?window:globalThis);
