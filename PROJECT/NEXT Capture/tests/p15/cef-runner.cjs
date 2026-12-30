'use strict';
// CEF P15 renderer acceptance. Only the owned test gateway is permitted to
// receive capture commands; every unrelated IPC is blocked at a loopback proxy.
const assert = require('node:assert/strict');
const fs = require('node:fs');
const {join, dirname, resolve, isAbsolute, basename} = require('node:path');
const http = require('node:http');
const {once} = require('node:events');
const {execFileSync} = require('node:child_process');
const {setTimeout: sleep} = require('node:timers/promises');

const origin = port => `http://127.0.0.1:${port}`;
const safePort = port => Number.isInteger(port) && port >= 49152 && port <= 65535 && !(port >= 59012 && port <= 59015);
const settingsOutputFolder='P15-CEF-Clips';
const capturePaths = new Set([
    '/__crimson/ShareServer/GetCaptureState', '/__crimson/ShareServer/GetRecordEnableStatus',
    '/__crimson/ShareServer/GetRecordRunningStatus', '/__crimson/ShareServer/EnableRecord',
    '/__crimson/ShareServer/RegisterCaptureStateChangeNotifications', '/__crimson/ShareServer/CaptureSavedNotification',
    '/__crimson/Duluka/GetCaptureSnapshot', '/__crimson/Duluka/GetCaptureResult', '/__crimson/Duluka/GetCaptureSettings', '/__crimson/Duluka/CaptureSnapshot'
]);
// Fake only unrelated fixture inputs; no user account, hardware identity,
// real Gallery, or installed Host routes are queried by this browser.
const theme={key:'userThemePreference',value:'dark',effectiveTheme:'dark',revision:0,themeSeq:0};
const language={languageCode:'en-US',revision:0};
const mockGet=new Map([['/api/theme',theme],['/api/language',language],['/api/overlay-data',{}],
    ['/Backend/v.1.0/HotkeyConfig',{}],['/Backend/v.1.0/OpenShare',{open:true}]]);
const mockPost=new Map([
    ['SystemInfo/GetDeviceId','P15-CEF-FIXTURE'],['SystemInfo/GetSystemInfo',{UserDefaultUILanguage:'en_US',OSName:'Windows'}],
    ['Gallery/GetSettings',{settings:{path:'C:\\P15-TEST\\Media',tempFolderPath:'C:\\P15-TEST\\Temp',capacity:{enabled:false,capacityPercent:100,totalDiskSpaceMB:0,usageMB:0}}}],
    ['Gallery/GalleryNotifications',null],['Gallery/GetFolderListing',{directories:[],files:[]}],['Gallery/GetFolderCRC',{crc:0}],
    ['Gallery/GetRecentUGC',{recents:[]}],['Gallery/GetAppUGC',{ugc:[]}],['Gallery/GetAppStats',{screenshots:0,videos:0}],
    ['Gallery/GetDriveInfo',{totalSpaceMB:0,freeSpaceMB:0,available:false}],['Gallery/GalleryUpdatedNotification',null],
    ['NvKVStorage/Read',theme],['NvKVStorage/Notification',theme],['GraphicsSetting/GetUserPreferredLanguage',language],
    ['GraphicsSetting/SetUserPreferredLanguage',language],['GraphicsSetting/RegisterUserPreferredLanguageChangeNotification',language],
    ['GraphicsSetting/UserPreferredLanguageChangeNotification',language],['ApplicationControl/ReadGenericConfig',{}],
    ['ShareServer/RegisterWindowStateChangeNotifications',null],['ShareServer/RegisterHotkeyNotifications',null],
    ['ShareServer/GetHotkeyShortcuts',[]],['ShareServer/GetHotkeyShortcut',null],['ShareServer/GetHotkeyMonitoring',{monitoring:true}],
    ['ShareServer/SetHotkeyMonitoring',{_return_internal:0}],['Duluka/OBSNotification',null],['Duluka/GpuPreferenceApplied',null],
    ['Duluka/GpuRuntimeState',null],['Duluka/OntologyCatalogUpdated',null],['Duluka/OntologyForegroundState',null]
]);
const safeGet = p => p.startsWith('/next-overlay/osc/') || p.startsWith('/next-overlay/www/assets/') ||
    ['/__crimson/config.js','/__crimson/crimson-shim.js','/__crimson/sdk-statistics.js','/__crimson/hotkey-monitor.js',
     '/__crimson/overlay-controls.js','/__crimson/obs-notification-preferences.js','/__crimson/notifier-preferences.js',
     '/__crimson/native-notifier-runtime.js','/__crimson/events','/mods/list'].includes(p);
function stageAssets(overlay, source) {
    // source is the project root (not a deployed build or its current user data).
    const copyTree = (from, to) => {
        fs.mkdirSync(to, {recursive:true});
        for(const entry of fs.readdirSync(from, {withFileTypes:true})) {
            assert.ok(!entry.isSymbolicLink(), 'Refuse linked asset');
            const a=join(from,entry.name), b=join(to,entry.name);
            if(entry.isDirectory()) copyTree(a,b);
            else if(entry.isFile()) fs.copyFileSync(a,b,fs.constants.COPYFILE_EXCL);
        }
    };
    copyTree(join(source,'Frontend','osc'), join(overlay,'Frontend','osc'));
    const config = join('Backend','src','Base','!BaseConfig.json');
    fs.mkdirSync(dirname(join(overlay,config)),{recursive:true});
    fs.copyFileSync(join(source,config),join(overlay,config),fs.constants.COPYFILE_EXCL);
    const controls=join('Backend','src','Base','Overlay-Base','overlay-controls.js');
    fs.mkdirSync(dirname(join(overlay,controls)),{recursive:true});
    fs.copyFileSync(join(source,controls),join(overlay,controls),fs.constants.COPYFILE_EXCL);
}
async function listen(server) {
    server.listen(0,'127.0.0.1'); await once(server,'listening');
    const port=server.address().port; assert.ok(safePort(port),`unexpected test port ${port}`); return port;
}
async function proxyFor(helperPort, requests, galleryRoot, receiptOnly=false) {
    const galleryRead=new Set(['GetSettings','GetRecentUGC','GetThumbnail','GetFileMetadata','GetImageFileDimensions','GetFolderCRC','GetFolderListing','GetAppStats','GetAppUGC','GalleryNotifications','GalleryUpdatedNotification','PathChangeNotification','TempFolderChangeNotification']);
    const galleryAllowed=path=>Boolean(galleryRoot&&path.startsWith('/__crimson/Gallery/')&&galleryRead.has(path.split('/').pop()));
    const within=path=>typeof path==='string'&&isAbsolute(path)&&(resolve(path).toLowerCase()===resolve(galleryRoot).toLowerCase()||resolve(path).toLowerCase().startsWith(resolve(galleryRoot).toLowerCase()+'\\'));
    assert.ok(safePort(helperPort));
    const server=http.createServer(async(req,res)=>{
        try {
            const url=new URL(req.url,'http://127.0.0.1');
            const path=url.pathname;
            if(url.origin==='http://127.0.0.1' && !req.url.includes('\\') && !path.includes('%')) {
                const table=req.method==='GET'?mockGet:(req.method==='POST'?mockPost:null);
                const key=req.method==='POST'&&path.startsWith('/__crimson/')?path.slice('/__crimson/'.length):path;
                if(table?.has(key)&&!galleryAllowed(path)) {requests.push({method:req.method,path,forwarded:false,mocked:true});req.resume();res.writeHead(200,{'Content-Type':'application/json'});res.end(JSON.stringify(table.get(key)));return;}
            }
            const editFolder = !receiptOnly && process.env.NEXT_P15_CEF_MODE==='settings-controls'
                && path==='/__crimson/Duluka/SetCaptureOutputFolder';
            const allow = (req.method==='GET' && safeGet(path)) || (req.method==='POST' && (editFolder||(capturePaths.has(path)&&!(receiptOnly&&path.endsWith('/EnableRecord')))||galleryAllowed(path)));
            if(!allow || url.origin!=='http://127.0.0.1' || req.url.includes('\\') || path.includes('%')) {
                requests.push({method:req.method,path,forwarded:false});
                res.writeHead(403,{'Content-Type':'application/json'});res.end('{"error":"p15_fixture_unrelated_ipc"}');return;
            }
            const chunks=[];let size=0;
            for await(const c of req){size+=c.length;if(size>8192)throw Error('oversized test request');chunks.push(c);}
            const body=Buffer.concat(chunks);
            if(path.endsWith('/EnableRecord')) {
                const p=JSON.parse(body); assert.equal(typeof p.enable,'boolean'); assert.equal(Object.keys(p).length,1);
            }
            let galleryPayload=null;
            if(galleryAllowed(path)){
                galleryPayload=body.length?(JSON.parse(body)??{}):{};
                for(const key of ['file','directory','path'])if(Object.hasOwn(galleryPayload,key))assert.ok(within(galleryPayload[key]),'Gallery fixture path outside owned test root');
                if(path.endsWith('/GetThumbnail')||path.endsWith('/GetFileMetadata')||path.endsWith('/GetImageFileDimensions'))assert.ok(within(galleryPayload.file));
                if(path.endsWith('/GetFolderListing')||path.endsWith('/GetFolderCRC'))assert.ok(within(galleryPayload.directory));
            }
            const recorded={method:req.method,path,forwarded:true,...(path.endsWith('/EnableRecord')?{enable:JSON.parse(body).enable}:{}),...(galleryPayload?{galleryPayload}:{})};
            requests.push(recorded);
            const headers={Origin:origin(helperPort),Referer:origin(helperPort)+'/next-overlay/osc/'};
            for(const h of ['content-type','x-crimson-persistent','x-crimson-wait','x-crimson-reset']) if(req.headers[h]) headers[h]=req.headers[h];
            const response=await fetch(origin(helperPort)+url.pathname+url.search,{method:req.method,headers,
                body:req.method==='POST'?body:undefined,redirect:'error',signal:AbortSignal.timeout(12000)});
            const forwardHeaders={};for(const h of ['content-type','x-crimson-reset','x-crimson-wait']){const v=response.headers.get(h);if(v)forwardHeaders[h]=v;}
            const bytes=Buffer.from(await response.arrayBuffer());recorded.status=response.status;
            if(path.endsWith('/GetCaptureResult')&&response.status===200) {
                const v=JSON.parse(bytes.toString('utf8'));
                recorded.result={runtimeId:v.runtimeId,jobId:v.jobId,sessionId:v.sessionId,verifiedSaved:v.verifiedSaved,decodedFrames:v.decodedFrames,durationMs:v.durationMs};
            }
            if((editFolder||path.endsWith('/GetCaptureSettings'))&&response.status===200)recorded.settings=JSON.parse(bytes.toString('utf8'));
            if(galleryAllowed(path)&&response.status===200&&path.endsWith('/GetRecentUGC'))recorded.recents=JSON.parse(bytes.toString('utf8')).recents;
            if(galleryAllowed(path)&&response.status===200&&path.endsWith('/GetAppUGC'))recorded.ugc=JSON.parse(bytes.toString('utf8')).ugc;
            if(galleryAllowed(path)&&response.status===200&&(path.endsWith('/GetThumbnail')||path.endsWith('/GetFileMetadata'))){
                const item=JSON.parse(bytes.toString('utf8'));const png=item.thumbnail?.startsWith('data:image/png;base64,')?Buffer.from(item.thumbnail.split(',')[1],'base64'):null;
                recorded.thumbnail=png&&png.length>=24?{bytes:png.length,width:png.readUInt32BE(16),height:png.readUInt32BE(20),signature:png.subarray(0,8).toString('hex')}:null;
            }
            res.writeHead(response.status,forwardHeaders);res.end(bytes);
        }catch(e){if(!res.headersSent)res.writeHead(502,{'Content-Type':'application/json'});res.end(JSON.stringify({error:'fixture_proxy',message:String(e)}));}
    });
    return {server,port:await listen(server)};
}
async function connect(port, expected) {
    const end=Date.now()+20000;
    while(Date.now()<end) {
        try {
            const targets=await (await fetch(origin(port)+'/json/list',{signal:AbortSignal.timeout(1000)})).json();
            const page=targets.find(t=>t.type==='page'&&t.url.startsWith(expected));
            if(page) {
                const wsUrl=new URL(page.webSocketDebuggerUrl);
                assert.equal(wsUrl.hostname,'127.0.0.1');assert.equal(Number(wsUrl.port),port);
                const ws=new WebSocket(wsUrl.href);await once(ws,'open');
                let id=0;const pending=new Map(),events=[];
                ws.addEventListener('message',e=>{const m=JSON.parse(e.data); if(m.id&&pending.has(m.id)){const p=pending.get(m.id);pending.delete(m.id);m.error?p.reject(Error(JSON.stringify(m.error))):p.resolve(m.result);}else if(m.method)events.push(m);});
                const call=(method,params={})=>new Promise((resolve,reject)=>{const key=++id;const timer=setTimeout(()=>{pending.delete(key);reject(Error('CDP timeout: '+method));},10000);pending.set(key,{resolve:v=>{clearTimeout(timer);resolve(v);},reject:e=>{clearTimeout(timer);reject(e);}});ws.send(JSON.stringify({id:key,method,params}));});
                const js=async expression=>{const x=await call('Runtime.evaluate',{expression,returnByValue:true,awaitPromise:true});if(x.exceptionDetails)throw Error(JSON.stringify(x.exceptionDetails));return x.result.value;};
                return {call,js,events,close:()=>ws.close()};
            }
        }catch(e){if(e.code==='ERR_ASSERTION')throw e;}
        await sleep(150);
    }
    throw Error('CEF target did not become ready');
}
async function captureControls(cdp, gatewayPort, requests, root, expectedFolder, galleryRoot, hotkey=null) {
    assert.ok(safePort(gatewayPort));
    const deadline = async (fn, label, ms=8000, delay=35) => {
        const end=Date.now()+ms;
        while(Date.now()<end){const v=await fn();if(v)return v;await sleep(delay);}
        throw Error('CEF acceptance timeout: '+label);
    };
    async function snap() {
        const res=await fetch(origin(gatewayPort)+'/v1/capture/status',{signal:AbortSignal.timeout(1500)});
        assert.equal(res.status,200);const r=await res.json();assert.equal(r.ok,true);return r.snapshot;
    }
    async function recordButton(word) {
        return cdp.js(`(()=>{const candidates=[...document.querySelectorAll('button,[role=button]')].map(e=>{const r=e.getBoundingClientRect(),text=(e.innerText||e.getAttribute('aria-label')||e.title||'').trim();return {text,x:r.x+r.width/2,y:r.y+r.height/2,w:r.width,h:r.height,disabled:e.disabled||e.getAttribute('aria-disabled')==='true'};}).filter(b=>/^Record\\b/i.test(b.text)&&new RegExp(${JSON.stringify(word)},'i').test(b.text)&&b.x>0&&b.x<innerWidth&&b.y>0&&b.y<innerHeight&&!b.disabled);return candidates.length===1?candidates[0]:null;})()`);
    }
    async function click(btn) {
        assert.ok(btn.x>0&&btn.y>0);
        await cdp.call('Input.dispatchMouseEvent',{type:'mouseMoved',x:btn.x,y:btn.y});
        await cdp.call('Input.dispatchMouseEvent',{type:'mousePressed',x:btn.x,y:btn.y,button:'left',clickCount:1});
        await cdp.call('Input.dispatchMouseEvent',{type:'mouseReleased',x:btn.x,y:btn.y,button:'left',clickCount:1});
    }
    const before=await snap();assert.equal(before.recordingState,'Idle');assert.equal(before.commandReady,true);
    if(hotkey){
        assert.equal(before.channel,'TEST');
        if(await hotkey.state()==='closed')await hotkey.fire('OpenShare');
        assert.equal(await hotkey.state(),'open');
        await sleep(400);
    }
    const start=await deadline(()=>recordButton('Start'),'Record Start button');
    if(hotkey)await hotkey.fire('RecordToggle');
    else await click(start);
    const active=await deadline(async()=>{const s=await snap();return s.recordingState==='Recording'&&s.activeJob?s:null;},'owner Recording',4500,20);
    assert.equal(active.activeJob.source,'Synthetic');
    assert.ok(active.activeJob.jobId&&active.activeJob.sessionId);
    console.log(hotkey?'RecordToggle -> owned job Recording':'CEF click Start -> owned job Recording',active.activeJob.jobId);
    let stop,continuity;
    if(hotkey){
        const ensureSame=async label=>{
            const s=await snap();
            assert.equal(s.recordingState,'Recording',label);
            assert.equal(s.runtimeId,active.runtimeId);
            assert.equal(s.configRevision,active.configRevision);
            for(const key of ['jobId','sessionId','source','startedAt'])
                assert.equal(s.activeJob[key],active.activeJob[key],key);
            assert.equal(s.activeJob.stopRequested,false);
            assert.ok(Number.isSafeInteger(s.activeJob.elapsedMs) && s.activeJob.elapsedMs>=0);
            return s.activeJob;
        };
        const live=await deadline(()=>recordButton('Stop'),'hotkey Record Stop',1100,15);
        assert.equal(await hotkey.state(),'open');
        const opened=await ensureSame('initial menu');
        await hotkey.fire('OpenShare');
        assert.equal(await hotkey.state(),'closed');
        await deadline(async()=>!await recordButton('Stop')&&!await recordButton('Start'),'CEF menu dismissal',850,15);
        const hidden=await ensureSame('hidden menu');
        await hotkey.fire('OpenShare');
        assert.equal(await hotkey.state(),'open');
        stop=await deadline(()=>recordButton('Stop'),'CEF reopened with Stop',850,15);
        const resumed=await ensureSame('reopened menu');
        assert.ok(opened.elapsedMs<=hidden.elapsedMs && hidden.elapsedMs<=resumed.elapsedMs && opened.elapsedMs<resumed.elapsedMs);
        continuity={live,opened,hidden,resumed};
        console.log('CEF same active job across OpenShare',opened.elapsedMs,hidden.elapsedMs,resumed.elapsedMs);
    }else{
        // If the vendor auto-dismissed the panel, send the same page-open intent as
        // the actual host, without starting or stopping through a hidden endpoint.
        stop=await recordButton('Stop');
        if(!stop) await cdp.js(`(()=>{if(!document.body.innerText.includes('Record')){window.__crimsonShim.pageAction('close');window.__crimsonShim.pageAction('open');}return true})()`);
        stop=stop||await deadline(()=>recordButton('Stop'),'visible Record Stop button',1400,20);
    }
    if(process.env.NEXT_P15_CEF_MODE==='settings-controls') {
        // Capture the native elapsed counter before Stop. Do not delay the click
        // until a full second has passed in the two-second synthetic fixture.
        stop=await deadline(async()=>{
            const b=await recordButton('Stop');
            return b && /\b\d{2}:\d{2}:\d{2}\b/.test(b.text)?b:null;
        },'visible elapsed time on Record Stop',1200,25);
        console.log('CEF elapsed',stop.text);
    }
    const liveShot=await cdp.call('Page.captureScreenshot',{format:'png',fromSurface:true});
    if(hotkey)await hotkey.fire('RecordToggle');
    else await click(stop);
    fs.writeFileSync(join(root,'recording.png'),Buffer.from(liveShot.data,'base64'));
    if(!hotkey)await deadline(()=>requests.find(r=>r.path.endsWith('/EnableRecord')&&r.enable===false),'CEF Stop request',1500,15);
    const final=await deadline(async()=>{const s=await snap();return s.recordingState==='Idle'&&s.lastResultJobId===active.activeJob.jobId?s:null;},'owner Idle and matching result',12000);
    const resultRes=await fetch(origin(gatewayPort)+'/v1/capture/request',{method:'POST',headers:{'Content-Type':'application/json'},
        body:JSON.stringify({requestId:'p15-cef-result-proof', command:'GetResult',body:{jobId:active.activeJob.jobId}})});
    assert.equal(resultRes.status,200);const result=await resultRes.json();
    assert.equal(result.status,'Ok');assert.equal(result.runtimeId,active.runtimeId);
    assert.equal(result.data.sessionId,active.activeJob.sessionId);assert.equal(result.data.jobId,active.activeJob.jobId);
    assert.equal(result.data.source,'Synthetic');assert.equal(result.data.outcome,'Saved');
    const v=result.data.verification;assert.equal(v.level,'FullDecode');assert.equal(v.passed,true);assert.equal(v.audioTracks,0);
    assert.ok(v.decodedFrames>0&&v.decodedFrames<60,'Stop must precede auto completion');assert.equal(v.expectedFrames,v.decodedFrames);
    const expectedFile=join(root,'..','data','Local','ShadowPlay NEXT TEST','NEXT Capture','Sessions',String(active.windowsSessionId),'Output',expectedFolder,result.data.outputs[0].relativePath);
    assert.ok(fs.statSync(expectedFile).size>0,'verified MP4 missing');
    const delivered=await deadline(()=>requests.find(r=>r.path.endsWith('/GetCaptureResult')&&r.result?.verifiedSaved===true),'CEF verified Saved result',5000);
    assert.deepEqual(delivered.result,{runtimeId:result.runtimeId,jobId:result.data.jobId,sessionId:result.data.sessionId,
        verifiedSaved:true,decodedFrames:v.decodedFrames,durationMs:result.data.outputs[0].durationMs});
    const resetButton=await deadline(()=>recordButton('Start'),'Record UI resets after Stop',4000);
    let galleryProof=null;
    if(galleryRoot){
        const notice=await deadline(()=>cdp.js('document.body.innerText.includes("Recording saved")'),'actual OSC Recording saved toast',12000,60);
        assert.equal(notice,true);
        const nativeThumb=await deadline(()=>requests.find(r=>r.path.endsWith('/GetThumbnail')&&r.galleryPayload?.width===70&&r.galleryPayload?.height===70&&r.thumbnail?.signature==='89504e470d0a1a0a'),'native OSC 70px thumbnail',10000);
        assert.equal(nativeThumb.galleryPayload.file.toLowerCase(),expectedFile.toLowerCase());
        assert.equal(nativeThumb.thumbnail.width,70);assert.equal(nativeThumb.thumbnail.height,70);
        const savedShot=await cdp.call('Page.captureScreenshot',{format:'png',fromSurface:true});
        fs.writeFileSync(join(root,'gallery-recording-saved.png'),Buffer.from(savedShot.data,'base64'));
        const recent=await deadline(()=>requests.find(r=>r.path.endsWith('/GetRecentUGC')&&r.recents?.some(x=>x.path.toLowerCase()===expectedFile.toLowerCase())),'actual native Recent data',8000);
        assert.equal(recent.recents.filter(x=>x.path.toLowerCase()===expectedFile.toLowerCase()).length,1);
        galleryProof={toast:'Recording saved',thumbnail:nativeThumb.thumbnail,recents:recent.recents};
    }
    // Let the original notification animation settle; no desktop screenshot.
    await sleep(450);
    const afterText=await cdp.js('document.body?.innerText || ""');
    assert.deepEqual(requests.filter(r=>r.path.endsWith('/EnableRecord')).map(r=>r.enable),hotkey?[]:[true,false]);
    assert.equal(requests.filter(r=>r.path.endsWith('/GetCaptureResult')&&r.result?.verifiedSaved).length,1);
    const shot=await cdp.call('Page.captureScreenshot',{format:'png',fromSurface:true});fs.writeFileSync(join(root,'after-stop.png'),Buffer.from(shot.data,'base64'));
    console.log(`PASS: ${hotkey?"RecordToggle and CEF OpenShare continuity":"CEF Record Start/Stop UI clicks"}, ${v.decodedFrames}/${v.expectedFrames} decoded, ${result.data.outputs[0].durationMs} ms`);
    return {start,stop,continuity,resetButton,active,final,result,cefDelivered:delivered.result,afterText,media:expectedFile,galleryProof};
}
async function settingsProbe(cdp, root, gatewayPort, expectedConfig, requests) {
    const snapshot=()=>cdp.js(`({text:document.body?.innerText||'',clickables:[...document.querySelectorAll('button,[role=button],[aria-label],[title],[mattooltip]')].map(e=>{const r=e.getBoundingClientRect();return {tag:e.tagName,text:(e.innerText||'').trim().slice(0,120),aria:e.getAttribute('aria-label'),title:e.title,tooltip:e.getAttribute('mattooltip'),cls:String(e.className).slice(0,100),x:r.x+r.width/2,y:r.y+r.height/2,w:r.width,h:r.height}}).filter(e=>e.w>0&&e.h>0&&e.x>0&&e.x<innerWidth&&e.y>0&&e.y<innerHeight).slice(0,160)})`);
    await sleep(500);const first=await snapshot();fs.writeFileSync(join(root,'settings-main.json'),JSON.stringify(first,null,2));
        const gear=await cdp.js(`(()=>{const icon=document.querySelector('mat-icon[data-mat-icon-name="settings"]');const e=icon?.closest('button');if(!e)return null;const r=e.getBoundingClientRect();return {x:r.x+r.width/2,y:r.y+r.height/2,w:r.width,h:r.height,viewport:{width:innerWidth,height:innerHeight,dpr:devicePixelRatio}}})()`);
    assert.ok(gear?.w>0&&gear?.h>0&&gear.x>0&&gear.y>0,'settings gear not confirmed');
    fs.writeFileSync(join(root,'settings-hit.json'),JSON.stringify(gear,null,2));
    await cdp.call('Input.dispatchMouseEvent',{type:'mousePressed',x:gear.x,y:gear.y,button:'left',clickCount:1});
    await cdp.call('Input.dispatchMouseEvent',{type:'mouseReleased',x:gear.x,y:gear.y,button:'left',clickCount:1});
const end=Date.now()+5000;let page;
    while(Date.now()<end){page=await snapshot();if(page.clickables.some(e=>/^(Video capture|Video recording)/i.test(e.text)))break;await sleep(150);}
    fs.writeFileSync(join(root,'settings-page.json'),JSON.stringify(page,null,2));
    const image=await cdp.call('Page.captureScreenshot',{format:'png',fromSurface:true});fs.writeFileSync(join(root,'settings-page.png'),Buffer.from(image.data,'base64'));
    console.log('CEF Settings menu',page.text.slice(0,600));
    assert.ok(/Video capture|Video Capture|Video recording/i.test(page.text),'video settings entry missing');
    const video=page.clickables.find(e=>/^(Video capture|Video recording)/i.test(e.text));
    assert.ok(video,'clickable Video capture entry missing');
    await cdp.call('Input.dispatchMouseEvent',{type:'mousePressed',x:video.x,y:video.y,button:'left',clickCount:1});
    await cdp.call('Input.dispatchMouseEvent',{type:'mouseReleased',x:video.x,y:video.y,button:'left',clickCount:1});
    const end2=Date.now()+5000;let detail;
    while(Date.now()<end2){detail=await snapshot();if(detail.text.includes('Engine: Duluka Capture')&&detail.text.includes('Encoder: NVIDIA NVENC')&&detail.text.includes('Codec: H.264'))break;await sleep(150);}
    fs.writeFileSync(join(root,'settings-detail.json'),JSON.stringify(detail,null,2));
    const shot=await cdp.call('Page.captureScreenshot',{format:'png',fromSurface:true});fs.writeFileSync(join(root,'settings-detail.png'),Buffer.from(shot.data,'base64'));
    assert.ok(detail.text.includes('Engine: Duluka Capture')&&detail.text.includes('Encoder: NVIDIA NVENC'),'actual owner encoder not displayed');
    assert.ok(detail.text.includes('Codec: H.264')&&detail.text.includes('Synthetic (TEST only)'),'owner profile/source missing');
    assert.ok(detail.text.includes('not configurable by NEXT Capture yet')&&!detail.text.includes('No data!'),'unsupported values must not be shown as selectable legacy values');
    const ownerRead=requests.find(r=>r.path.endsWith('/GetCaptureSettings')&&r.settings?.configKnown===true);
    assert.ok(ownerRead,'no verified settings response delivered to CEF');
    assert.equal(ownerRead.settings.configRevision,expectedConfig.configRevision);assert.equal(ownerRead.settings.encoder,expectedConfig.encoder);
    const read=await fetch(origin(gatewayPort)+'/v1/capture/request',{method:'POST',headers:{'Content-Type':'application/json'},
        body:JSON.stringify({requestId:'p15-cef-settings-readback',command:'GetConfig',body:{}})});
    assert.equal(read.status,200);const response=await read.json();assert.equal(response.status,'Ok');
    assert.deepEqual(response.data,expectedConfig,'Opening settings must not change the authoritative owner config');
    assert.ok(!requests.some(r=>r.path.endsWith('/EnableRecord')||r.path.endsWith('/SetRecordSettings')||r.path.endsWith('/SetInstantReplaySettings')||r.path.endsWith('/SetDesktopCaptureEnabled')),'Settings navigation must not issue Capture or unsupported settings commands');
    console.log('CEF video settings rendered',detail.text.slice(0,800));
    return {menu:page,detail,viewport:gear.viewport,ownerConfig:response.data,settingsAuthoritative:true,cefSettings:ownerRead.settings};
}
// Drive the same CEF renderer through settings and both recording buttons.
// No direct setters, simulated DOM clicks or fallback recording commands.
async function settingsControls(cdp,root,gatewayPort,expectedConfig,requests,galleryRoot) {
    const settingsUi=await settingsProbe(cdp,root,gatewayPort,expectedConfig,requests);
    const initial=settingsUi.cefSettings;
    assert.equal(initial.editable,true,'owner must allow editing in this TEST session');
    assert.equal(initial.outputFolder,expectedConfig.outputFolder);
    const outputFolder=settingsOutputFolder;
    const wait=async(expr,label)=>{
        const until=Date.now()+5500;
        do {const v=await cdp.js(expr);if(v)return v;await sleep(80);}while(Date.now()<until);
        throw Error('CEF timeout: '+label+' / '+await cdp.js('document.body.innerText.slice(0,650)'));
    };
    const click=async(expr,label)=>{
        const point=await wait(`(()=>{const e=${expr};if(!e||e.disabled)return null;
            const r=e.getBoundingClientRect(),x=r.x+r.width/2,y=r.y+r.height/2;
            return r.width&&r.height&&e.contains(document.elementFromPoint(x,y))?{x,y}:null})()`,label);
        await cdp.call('Input.dispatchMouseEvent',{type:'mouseMoved',...point});
        for(const type of ['mousePressed','mouseReleased'])
            await cdp.call('Input.dispatchMouseEvent',{type,...point,button:'left',clickCount:1});
    };
    const input="document.querySelector('next-capture-folder input')";
    const button="document.querySelector('next-capture-folder button')";
    await wait(input+'?.value === '+JSON.stringify(initial.outputFolder),'owner folder');
    await cdp.js(input+".scrollIntoView({block:'center'})");
    await sleep(230);
    assert.equal(await cdp.js(button+'.disabled'),true);
    await click(input,'folder input');
    const replace=async text=>{
        assert.equal(await cdp.js('document.activeElement==='+input),true);
        const key={key:'a',code:'KeyA',windowsVirtualKeyCode:65,modifiers:2};
        await cdp.call('Input.dispatchKeyEvent',{type:'rawKeyDown',...key,commands:['selectAll']});
        await cdp.call('Input.dispatchKeyEvent',{type:'keyUp',...key});
        await cdp.call('Input.insertText',{text});
        assert.equal(await cdp.js(input+'.value'),text);
    };
    for(const invalid of ['../outside','NUL.txt']){
        await replace(invalid);
        assert.equal(await cdp.js(button+'.disabled'),true);
    }
    assert.ok(!requests.some(r=>r.path.endsWith('/SetCaptureOutputFolder')));
    await replace(outputFolder);
    await click(button,'Save');
    await wait("document.querySelector('next-capture-folder [role=status]')?.innerText==='Saved'",'confirmed settings');
    const saved=await cdp.call('Page.captureScreenshot',{format:'png',fromSurface:true});
    fs.writeFileSync(join(root,'settings-saved.png'),Buffer.from(saved.data,'base64'));
    const writes=()=>requests.filter(r=>r.path.endsWith('/SetCaptureOutputFolder'));
    assert.equal(writes().length,1);
    const updated=writes()[0].settings;
    assert.equal(updated.runtimeId,initial.runtimeId);assert.equal(updated.outputFolder,outputFolder);
    assert.equal(updated.configRevision,expectedConfig.configRevision+1);
    const expected={...expectedConfig,configRevision:updated.configRevision,outputFolder};
    const response=await fetch(origin(gatewayPort)+'/v1/capture/request',{method:'POST',
        headers:{'Content-Type':'application/json'},body:JSON.stringify({requestId:'p15-cef-saved-readback',command:'GetConfig',body:{}})});
    assert.equal(response.status,200);
    const owner=await response.json();
    assert.equal(owner.status,'Ok');assert.equal(owner.runtimeId,initial.runtimeId);
    assert.deepEqual(owner.data,expected);
    console.log('PASS: CEF Save confirmed',outputFolder,'revision',updated.configRevision);
    const back="document.elementFromPoint(28,28)?.closest('button')";
    await click(back,'Back to settings');
    await wait("!document.querySelector('next-capture-folder') && document.body.innerText.includes('Video capture')",'Settings menu');
    await sleep(400);
    await click(back,'Back to main');
    await wait("document.body.innerText.includes('Record') && document.querySelector('mat-icon[data-mat-icon-name=settings]')!==null",'Main menu');
    await sleep(400);
    const controls=await captureControls(cdp,gatewayPort,requests,root,outputFolder,galleryRoot);
    assert.equal(controls.active.runtimeId,initial.runtimeId);
    assert.equal(controls.active.configRevision,updated.configRevision);
    assert.equal(writes().length,1,'navigation or recording saved settings twice');
    const config=join(root,'..','data','Local','ShadowPlay NEXT TEST','NEXT Capture','Sessions',String(controls.active.windowsSessionId),'config.json');
    assert.deepEqual(JSON.parse(fs.readFileSync(config,'utf8')),expected);
    return {settingsUi,updated,controls,settingsPersisted:true};
}
async function receiptProbe(cdp,gatewayPort,requests,root,file){
    const snap=async()=>{const r=await fetch(origin(gatewayPort)+'/v1/capture/status',{signal:AbortSignal.timeout(2000)});assert.equal(r.status,200);return (await r.json()).snapshot;};
    const before=await snap();assert.equal(before.channel,'TEST');assert.equal(before.canStart,false);assert.equal(before.recordingState,'Idle');
    const readyUntil=Date.now()+8000;let gallery;
    while(Date.now()<readyUntil){
        gallery=await cdp.js(`(()=>{const e=[...document.querySelectorAll('button,[role=button]')].find(e=>(e.innerText||'').trim()==='Gallery');if(!e)return null;const r=e.getBoundingClientRect();return r.x>=0&&r.right<=innerWidth&&r.width>0&&r.height>0?{x:r.x+r.width/2,y:r.y+r.height/2}:null})()`);
        if(gallery)break;await sleep(100);
    }
    assert.ok(gallery,'visible Gallery entry absent');
    await cdp.call('Input.dispatchMouseEvent',{type:'mousePressed',x:gallery.x,y:gallery.y,button:'left',clickCount:1});
    await cdp.call('Input.dispatchMouseEvent',{type:'mouseReleased',x:gallery.x,y:gallery.y,button:'left',clickCount:1});
    const end=Date.now()+18000;let recent,thumb,dom;
    while(Date.now()<end){
        recent=requests.find(r=>(r.recents||r.ugc)?.some(x=>x.path.toLowerCase()===file.toLowerCase()));
        thumb=requests.find(r=>(r.path.endsWith('/GetThumbnail')||r.path.endsWith('/GetFileMetadata'))&&r.galleryPayload?.file?.toLowerCase()===file.toLowerCase()&&r.thumbnail?.signature==='89504e470d0a1a0a');
        dom=await cdp.js(`(()=>{const elements=[...document.querySelectorAll('img,div,span')].filter(e=>{const r=e.getBoundingClientRect();return r.width>0&&r.height>0&&r.x<innerWidth&&r.y<innerHeight&&r.right>0&&r.bottom>0});const png=elements.filter(e=>(e.currentSrc||e.src||getComputedStyle(e).backgroundImage||'').includes('data:image/png;base64,')||(e.currentSrc||e.src||getComputedStyle(e).backgroundImage||'').includes('blob:http')).map(e=>{const r=e.getBoundingClientRect();return {tag:e.tagName,w:Math.round(r.width),h:Math.round(r.height),loaded:e.tagName==='IMG'?e.complete&&e.naturalWidth>0:true}});return {text:document.body.innerText.slice(0,1500),png}})()`);
        if(recent&&thumb&&dom.png.some(p=>p.loaded))break;
        await sleep(150);
    }
    fs.writeFileSync(join(root,'receipt-dom.json'),JSON.stringify(dom,null,2));
    const shot=await cdp.call('Page.captureScreenshot',{format:'png',fromSurface:true});
    fs.writeFileSync(join(root,'desktop-receipt-ui.png'),Buffer.from(shot.data,'base64'));
    assert.ok(recent,'actual Desktop Recent IPC missing');
    assert.equal((recent.recents||recent.ugc).filter(x=>x.path.toLowerCase()===file.toLowerCase()).length,1);
    assert.ok(thumb,'authentic OSC thumbnail request missing');
    assert.ok(dom.png.some(p=>p.loaded),'no visible decoded thumbnail image in rendered CEF');
    const after=await snap();assert.equal(after.recordingState,'Idle');assert.equal(after.canStart,false);
    assert.equal(after.lastResultJobId,before.lastResultJobId);assert.equal(after.activeJob,null);
    assert.ok(!requests.some(r=>r.path.endsWith('/EnableRecord')&&r.forwarded),'receipt-only proxy forwarded mutation');
    console.log('PASS CEF visible approved Desktop receipt, one Recent, authentic thumbnail, no Start');
    return {recent:recent.recents||recent.ugc,thumbnail:thumb.thumbnail,dom,before,after,noStart:true};
}
async function runCefUi({fixture, helperPort, gatewayPort, expectedFolder, expectedConfig, run, launch,galleryRoot,receiptFile,hotkey}) {
    assert.ok(isAbsolute(fixture)&&basename(fixture)==='P15-CEF-Fixture.exe'&&fs.statSync(fixture).isFile());
    const reopen=!receiptFile && process.env.NEXT_P15_CEF_MODE==='hotkey-reopen';
    const requests=[];const proxy=await proxyFor(helperPort,requests,galleryRoot,!!receiptFile || reopen);
    const reservation=http.createServer();const debug=await listen(reservation);await new Promise(r=>reservation.close(r));
    assert.notEqual(debug,proxy.port);assert.notEqual(debug,helperPort);
    const root=join(run,'cef-fixture');fs.mkdirSync(root);fs.writeFileSync(join(root,'p15-owned-test.marker'),'P15 synthetic only');
    let cdp,child;
    try {
        const address=origin(proxy.port)+'/next-overlay/osc/';
        child=launch(fixture,[address,String(debug),root]);
        cdp=await connect(debug,address);
        const debugListeners=execFileSync('netstat.exe',['-ano','-p','tcp'],{encoding:'utf8',windowsHide:true,timeout:5000})
            .split(/\r?\n/).map(line=>line.trim().split(/\s+/)).filter(fields=>fields[0]==='TCP'&&fields[1]?.endsWith(':'+debug)&&fields[3]==='LISTENING');
        assert.ok(debugListeners.length>0,'debug listener evidence missing');
        assert.ok(debugListeners.every(fields=>[origin(debug).slice(7),'[::1]:'+debug].includes(fields[1])&&Number(fields[4])===child.pid),'debug listener must be loopback-only and owned by fixture');
        fs.writeFileSync(join(root,'debug-listener.json'),JSON.stringify(debugListeners));
        await cdp.call('Page.enable'); await cdp.call('Runtime.enable'); await cdp.call('Log.enable');
        const end=Date.now()+15000;let state;
        while(Date.now()<end){
            state=await cdp.js(`({url:location.href,ready:document.readyState,text:document.body?.innerText?.slice(0,3500)||'', buttons:[...document.querySelectorAll('button,[role=button]')].filter(e=>e.getBoundingClientRect().width>0).map(e=>({text:(e.innerText||e.getAttribute('aria-label')||e.title||'').trim().slice(0,120),cls:String(e.className).slice(0,120),rect:{x:e.getBoundingClientRect().x,y:e.getBoundingClientRect().y,w:e.getBoundingClientRect().width,h:e.getBoundingClientRect().height}})).slice(0,60)})`);
            if(state.text&&state.buttons.length>2)break;
            await sleep(250);
        }
        const shot=await cdp.call('Page.captureScreenshot',{format:'png',fromSurface:true});
        fs.writeFileSync(join(root,'ui.png'),Buffer.from(shot.data,'base64'));
        fs.writeFileSync(join(root,'dom.json'),JSON.stringify(state,null,2));
        fs.writeFileSync(join(root,'cdp-events.json'),JSON.stringify(cdp.events.filter(e=>e.method==='Runtime.exceptionThrown'||e.method==='Log.entryAdded'||e.method==='Runtime.consoleAPICalled'),null,2));
        assert.ok(state?.text&&state.buttons.length>2,'actual rendered UI did not load');
        console.log('CEF UI rendered',state.text.slice(0,200),JSON.stringify(state.buttons.slice(0,8)));
        assert.ok(fs.existsSync(join(root,'paint.txt')),'CEF OSR paint missing');
        const base={dom:state,paint:fs.readFileSync(join(root,'paint.txt'),'utf8')};
        if(receiptFile)return {...base,receiptUi:await receiptProbe(cdp,gatewayPort,requests,root,receiptFile)};
        if(reopen){
            assert.ok(hotkey,'TEST Backend hotkey handler required');
            return {...base,controls:await captureControls(cdp,gatewayPort,requests,root,expectedFolder,galleryRoot,hotkey)};
        }
        if(process.env.NEXT_P15_CEF_MODE==='settings-controls'){
            return {...base,...await settingsControls(cdp,root,gatewayPort,expectedConfig,requests,galleryRoot)};
        }
        if(process.env.NEXT_P15_CEF_MODE==='settings')return {...base,settingsUi:await settingsProbe(cdp,root,gatewayPort,expectedConfig,requests)};
        if(process.env.NEXT_P15_CEF_MODE!=='controls')return {probe:true,...base};
        return {...base,controls:await captureControls(cdp,gatewayPort,requests,root,expectedFolder,galleryRoot)};
    } finally {
        if(cdp)cdp.close();fs.writeFileSync(join(root,'close.flag'),'close');
        if(child&&child.exitCode===null)await Promise.race([once(child,'exit'),sleep(8000)]);
        proxy.server.closeAllConnections();await new Promise(r=>proxy.server.close(r));
        fs.writeFileSync(join(root,'requests.json'),JSON.stringify(requests,null,2));
    }
}
module.exports={stageAssets,runCefUi,settingsOutputFolder};
