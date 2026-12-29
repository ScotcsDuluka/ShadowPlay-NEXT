'use strict';
const { test } = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const crypto = require('node:crypto');
const { spawnSync } = require('node:child_process');
const vm = require('node:vm');
const moduleDir = path.join(__dirname, '../Module/NativeUI');
const vendorDir = path.join(__dirname, '../../../Frontend/osc');
const manifest = JSON.parse(fs.readFileSync(path.join(moduleDir, 'native-overlay-edits.json'), 'utf8'));
const sha = bytes => crypto.createHash('sha256').update(bytes).digest('hex');

test('native UI manifest is deterministic and reproduces the exact confirmed FPS patch', () => {
    const check = spawnSync(process.execPath, [path.join(moduleDir, 'build-manifest.cjs'), '--check'], { encoding: 'utf8' });
    assert.equal(check.status, 0, check.stderr);
    assert.match(check.stdout, /Native Angular FPS exact reference verified/);
});

test('native UI manifest retains vendor bytes and compiles the transformed bundle', () => {
    const raw = fs.readFileSync(path.join(vendorDir, manifest.vendorFile));
    assert.equal(sha(raw), manifest.inputSha256);
    let output = raw.toString('utf8');
    for (const edit of manifest.edits) {
        assert.notEqual(output.indexOf(edit.anchor), -1, edit.label);
        assert.equal(output.indexOf(edit.anchor), output.lastIndexOf(edit.anchor), edit.label);
        output = output.replace(edit.anchor, () => edit.replacement);
    }
    assert.equal(sha(Buffer.from(output)), manifest.outputSha256);
    assert.ok(output.includes('QUERY_OSC_GET_FPS'));
    assert.ok(output.includes('QUERY_OSC_SET_FPS'));
    assert.ok(output.includes('nv-hig-slider'));
    assert.ok(output.includes('nativeUiPreview'));
    assert.ok(output.includes('mainMenu.NotAvailable'));
    assert.doesNotThrow(() => new vm.Script(output, { filename: manifest.vendorFile }));
    assert.equal(sha(fs.readFileSync(path.join(vendorDir, manifest.vendorFile))), manifest.inputSha256);
});

test('all preview actions open native route or guard unavailable provider', () => {
    const source = fs.readFileSync(path.join(vendorDir, manifest.vendorFile), 'utf8');
    let patched = source;
    for (const edit of manifest.edits) patched = patched.replace(edit.anchor, () => edit.replacement);
    // Test the actual injected method prefix in a mock local Angular navigation object.
    const methods = [
        ['onClickManualRecord()', 'settings/video'],
        ['onScreenshotClicked()', 'settings/shortcuts'],
        ['onRotaryMic(Pt)', 'settings/audio'],
        ['onToggleMicSwitch(Pt)', 'settings/audio'],
        ['onChangeWebcam(Pt)', 'settings/hud'],
        ['onPhotoModeClicked()', 'nvcamera/photo-mode'],
        ['onGamesFilterClicked()', 'nvcamera/game-filters'],
    ];
    for (const [method, route] of methods) {
        const anchor = method+'{if(';
        const start = patched.indexOf(anchor);
        assert.notEqual(start, -1, method);
        const end = patched.indexOf(';}', start)+2;
        const fragment = patched.slice(start, end)+'return "original provider path";}';
        const calls = [];
        const context = {window:{__CRIMSON_CONFIG__:{nativeUiPreview:true}},M:{jby:{},onG:{Ui:'UI'}}};
        const implementation = vm.runInNewContext('({'+fragment+'})', context);
        const receiver = {isGfn:false,route:{parent:{}},shadowPlayService:{},nvcameraService:{},navigationService:{navigate(...args){calls.push(args);return 'opened';}}};
        assert.equal(implementation[method.split('(')[0]].call(receiver,1), 'opened', method);
        assert.equal(calls[0][0][0], '../'+route);
        receiver.isGfn = true;
        calls.length = 0;
        assert.equal(implementation[method.split('(')[0]].call(receiver,1), 'original provider path');
        assert.equal(calls.length, 0);
        receiver.isGfn=false;
        context.window.__CRIMSON_CONFIG__.nativeUiPlayground=true;
        const gameFilter=route==='nvcamera/game-filters';
        assert.equal(implementation[method.split('(')[0]].call(receiver,1), gameFilter?'opened':'original provider path');
        assert.equal(calls.length,gameFilter?1:0);
        if(gameFilter)assert.equal(calls[0][0][1].nextUiOnly,'true');
    }
});

test('lazy Replay chunk is pinned and retains native settings link', () => {
    const chunk = manifest.additionalBundles[0];
    const raw = fs.readFileSync(path.join(vendorDir,chunk.vendorFile));
    assert.equal(sha(raw), chunk.inputSha256);
    let output = raw.toString('utf8');
    for(const edit of chunk.edits) {
        assert.notEqual(output.indexOf(edit.anchor),-1,edit.label);
        output = output.replace(edit.anchor,() => edit.replacement);
    }
    assert.equal(sha(Buffer.from(output)),chunk.outputSha256);
    assert.doesNotThrow(() => new vm.Script(output));
    assert.ok(output.includes('onVideoCapureClicked'));
    assert.ok(output.includes('mainMenu.NotAvailable'));
});

test('local GFE capability keeps incompatible GFN Statistics service off and native PerfMon on',()=>{
    const raw=fs.readFileSync(path.join(vendorDir,manifest.vendorFile),'utf8');
    let transformed=raw;
    for(const edit of manifest.edits)transformed=transformed.replace(edit.anchor,()=>edit.replacement);
    assert.ok(transformed.includes('gfnMicrophone:!1,statistics:!1,gamepadOrientedMode:!1'));
    assert.ok(transformed.includes('ot.perfMon&&this.perfMonService?.init()'));
    assert.ok(!manifest.edits.some(e=>e.label==='explicit native DEV playground title'));
    assert.ok(!transformed.includes('NEXT UI PLAYGROUND (DEV SIMULATION)'));
});

test('Overlay Settings is an actual native child route with slider exclusively inside it', () => {
    let bundle=fs.readFileSync(path.join(vendorDir,manifest.vendorFile),'utf8');
    for(const edit of manifest.edits)bundle=bundle.replace(edit.anchor,()=>edit.replacement);
    const parentStart=bundle.indexOf('selectors:[["igo-settings"]]');
    const parent=bundle.slice(parentStart,bundle.indexOf('dependencies:[',parentStart));
    assert.ok(parent.includes('i.j41(14,"nv-item-button",22)'));
    assert.ok(parent.includes('Rt.onOverlaySettingsClicked()'));
    assert.ok(parent.includes('"chevron",!0)("tvRightIconExtraPadding",!1),i.R7$()'));
    assert.ok(!parent.includes('nv-hig-slider'),'parent must not render a slider');
    assert.ok(bundle.includes('{path:"overlay-settings",component:NextOverlaySettingsPage,data:{level:2}}'));
    const pageStart=bundle.indexOf('let NextOverlaySettingsPage=');
    const pageEnd=bundle.indexOf('var X=s(65706),H=s(89284)',pageStart);
    const page=bundle.slice(pageStart,pageEnd);
    assert.ok(page.includes('selectors:[["igo-next-overlay-settings"]]'));
    assert.ok(page.includes('nv-hig-slider'));
    assert.ok(page.includes('"min",60)("max",240)'));
    const requests=[],navigations=[];
    class NativeSettingsBase {
        constructor(nav,route,appbar){this.navigationService=nav;this.route=route;this.appBarService=appbar;}
        bar(title){this.title=title;}
        ngOnInit(){this.initialized=true;}
    }
    const context={r:NativeSettingsBase,i:{rXU:v=>v,VBU:v=>v,Vt3:()=>{},SKi:{}},f:{jby:{settings:'Settings'}},l:{},n:{},a:{},c:{},m:{},s:()=>({t:'native-slider'}),window:{setTimeout:f=>f(),cefQuery:opts=>{const req=JSON.parse(opts.request);requests.push(req);opts.onSuccess(JSON.stringify(req.command.includes("HOOK_FPS")?{fps:req.fps??60,scope:"hook",active:false,effectiveFps:req.fps??60}:{fps:req.fps??120}));}}};
    const child=vm.runInNewContext(page+'globalThis.Page=NextOverlaySettingsPage;Page',context);
    const nav={navigate:(...args)=>navigations.push(args)};
    const receiver=new child(nav,{parent:{}},{},{get:()=>({run:f=>f()})});
    assert.equal(receiver.title,'Overlay Settings');
    assert.equal(requests.length,0);
    receiver.ngOnInit();
    assert.equal(receiver.overlayFps,120);
    assert.equal(requests[0].command,'QUERY_OSC_GET_FPS');
    receiver.onOverlayFpsChange(175);
    assert.equal(receiver.overlayFps,175);
    assert.equal(requests[1].command,'QUERY_OSC_GET_HOOK_FPS');
    assert.equal(requests[2].command,'QUERY_OSC_SET_FPS');
    assert.equal(receiver.hookFps,60);receiver.onHookFpsChange(180);assert.equal(receiver.hookFps,180);assert.equal(requests[3].command,'QUERY_OSC_SET_HOOK_FPS');assert.equal(receiver.overlayFps,175);
    receiver.onBackClicked();
    assert.equal(navigations[0][0][0],'../settings/settings');
    const click=bundle.match(/onOverlaySettingsClicked\(\)\{return this\.navigationService\.navigate\(\["\.\.\/settings\/overlay-settings"\].*?\)\}/)?.[0];
    assert.ok(click,'parent navigation method is present');
    assert.equal(child.ɵcmp.decls,16);
    assert.equal(child.ɵcmp.vars,16);
    const hostLayout='[_nghost-%COMP%]{flex:1;position:absolute;width:100%;height:100%;box-sizing:border-box}';
    const vendor=fs.readFileSync(path.join(vendorDir,manifest.vendorFile),'utf8');
    const audioAt=vendor.indexOf('selectors:[["igo-audio"]]');
    const audioEnd=vendor.indexOf('return rn})();',audioAt);
    assert.ok(vendor.slice(audioAt,audioEnd).includes(hostLayout));
    assert.ok(child.ɵcmp.styles[0].startsWith(hostLayout),'same positioned host as native Audio page');
    assert.ok(!child.ɵcmp.styles[0].includes('animation:'));
    assert.ok(!child.ɵcmp.styles[0].includes('transition:'));
    const nativeTransition=vendor.slice(vendor.indexOf('"slideFadeAnimation",[(0,l.kY)'),vendor.indexOf('"slideFadeAnimationRtl",[(0,l.kY)'));
    assert.ok(nativeTransition.includes('left:"-100%"'));
    assert.ok(nativeTransition.includes('300ms cubic-bezier'));
    assert.ok(bundle.includes(nativeTransition),'native sidebar animation untouched');
});

test('NativeUI composes the owned FPS reference from the existing page directory unchanged',()=>{
    const pageDir=path.join(__dirname,'../Base/Overlay-Base/Settings/Overlay Settings');
    const ref=path.join(pageDir,'native-fps-reference.cjs');
    assert.equal(sha(fs.readFileSync(ref)),manifest.referenceSha256);
    assert.ok(fs.existsSync(path.join(pageDir,'native-overlay-settings-page.cjs')));
    assert.ok(!fs.existsSync(path.join(moduleDir,'native-fps-reference.cjs')));
    assert.ok(fs.existsSync(path.join(moduleDir,'dev-playground.js')));
});

test('native keyboard editor shows Press any key, live ordered modifiers, commits once on main keydown',()=>{
    const edit=manifest.edits.find(e=>e.label==='keyboard native live editor methods');
    const Editor=vm.runInNewContext('(class{'+edit.replacement+'})');
    const emitted=[];const row=Object.assign(new Editor(),{scString:'Alt + Z',selected:false,featureSupportService:{isGFEMode:()=>true},nextKeyHelper:{shortcutToString:keys=>keys.map(k=>({16:'Shift',17:'Ctrl',18:'Alt',91:'Win',90:'Z'}[k]||String.fromCharCode(k))).join('+')},shortcutData:{emit:keys=>emitted.push(Array.from(keys))}});
    const event=(keyCode,code,repeat=false)=>({keyCode,code,repeat,preventDefault(){},stopPropagation(){}});
    row.selectShortcut();assert.equal(row.scString,'Press any key');
    row.nextDown(event(18,'AltLeft'));assert.equal(row.scString,'Alt');
    row.nextDown(event(16,'ShiftLeft'));assert.equal(row.scString,'Alt + Shift');
    row.nextDown(event(90,'KeyZ'));assert.equal(row.scString,'Alt + Shift + Z');assert.deepEqual(emitted,[[18,16,90]]);
    row.nextUp(event(90,'KeyZ'));assert.equal(emitted.length,1);
    row.selectShortcut();row.nextDown(event(16,'ShiftRight'));row.nextDown(event(18,'AltRight'));row.nextDown(event(90,'KeyZ'));assert.deepEqual(emitted[1],[16,18,90]);
    row.selectShortcut();row.nextDown(event(18,'AltLeft'));row.nextDown(event(18,'AltLeft',true));row.nextDown(event(16,'ShiftLeft'));row.nextUp(event(18,'AltLeft'));row.nextDown(event(18,'AltRight'));row.nextDown(event(90,'KeyZ'));assert.deepEqual(emitted[2],[16,18,90]);
    row.selectShortcut();row.nextDown(event(18,'AltLeft'));row.nextCancel();assert.equal(row.scString,'Shift + Alt + Z');assert.equal(row.selected,false);
});

test('native keyboard optimistic row commits immediately and restores confirmed value on backend error',()=>{
    const edit=manifest.edits.find(e=>e.label==='keyboard optimistic native row and confirmed rollback');
    const start=edit.replacement.lastIndexOf('this.hotkeyService.setHotkeyString(Rt.name,Te)');
    const source=edit.replacement.slice(0,start)+'return;}';
    const contexts={zo:{cloneDeep:v=>JSON.parse(JSON.stringify(v))},P:{Q:()=>0},f:{DXY:{Valid:0,Invalid:1,InUse:2,Error:3}}};
    const methods=vm.runInNewContext('({'+source+'})',contexts);
    const responses=[],snacks=[];
    const page={...methods,hotkeys:[{name:'OpenIGO',key:'Alt + Z'}],featureSupportService:{isGFEMode:()=>true},hotkeyService:{hotkeyList:{},setHotkeyString:(name,keys)=>({pipe(){return this;},subscribe(fn){responses.push({fn,name,keys});}})},translate:{get:v=>({subscribe:fn=>fn(v)})},dialogHelperService:{openSnackBar:v=>{snacks.push(v);}}};
    page.setHotkeyString([18,16,90],0,{name:'OpenIGO',key:'Alt + Shift + Z'});assert.equal(page.hotkeys[0].key,'Alt + Shift + Z');assert.deepEqual(responses[0].keys,[18,16,90]);
    responses[0].fn(2);assert.equal(page.hotkeys[0].key,'Alt + Z');assert.equal(snacks[0],'snacks.HotkeyInUseInternal');
    page.setHotkeyString([16,18,90],0,{name:'OpenIGO',key:'Shift + Alt + Z'});responses[1].fn(0);assert.equal(page.hotkeys[0].key,'Shift + Alt + Z');
    page.setHotkeyString([18,16,90],0,{name:'OpenIGO',key:'Alt + Shift + Z'});page.setHotkeyString([17,18,90],0,{name:'OpenIGO',key:'Ctrl + Alt + Z'});responses[3].fn(0);responses[2].fn(1);assert.equal(page.hotkeys[0].key,'Ctrl + Alt + Z');
});

test('keyboard row geometry remains native and one-line on the Shortcuts page only',()=>{
    const edit=manifest.edits.find(e=>e.label==='keyboard native one-line row geometry');
    assert.ok(edit);
    assert.ok(edit.replacement.startsWith(edit.anchor),'native text color unchanged');
    const rules=edit.replacement.slice(edit.anchor.length);
    assert.ok(rules.includes('width:184px;display:flex;align-items:center'));
    assert.ok(rules.includes('margin-top:0;width:160px;height:24px;align-items:center'));
    assert.ok(rules.includes('white-space:nowrap;flex:0 0 auto;max-width:none'));
    assert.ok(rules.includes('position:static;white-space:nowrap'));
    assert.ok(rules.includes('translate(calc(160px - 100%))'));
    assert.ok(rules.split('}').filter(Boolean).every(rule=>rule.startsWith('igo-shortcuts nv-shortcut[_nghost-%COMP%]')));
    assert.ok(!rules.includes('background')&&!rules.includes('font-size')&&!rules.includes('border'));
});

test('native local Game Filter opens unavailable UI and restores native Highlights and unsupported rows',()=>{
    const find=label=>manifest.edits.find(e=>e.label===label);
    const visibility=find('local photo highlights and game filter visibility').replacement;
    const conditions=[...visibility.matchAll(/f\.Y8G\("ngIf",([^;]+?)\)(?=,f.R7\$\(\)|$)/g)];
    assert.equal(conditions.length,4);
    const ctx={window:{__CRIMSON_CONFIG__:{nativeUiPlayground:true}},Pt:{photoMode:true,isNgxAvailable:true,isGalleryEnabled:true,gameFilter:false,isGfn:false}};
    assert.equal(vm.runInNewContext(conditions[1][1],ctx),true);
    assert.equal(vm.runInNewContext(conditions[2][1],ctx),true);
    assert.ok(find("DEV native Highlights visible with unavailable status").replacement.includes("mainMenu.NotAvailable"));
    assert.ok(find("show native webcam selector").replacement.includes("Pt.isWebcamEnabled"));
    assert.equal(vm.runInNewContext(conditions[3][1],ctx),true);
    assert.equal(vm.runInNewContext(conditions[3][1],{...ctx,Pt:{...ctx.Pt,isGfn:true,gameFilter:true}}),true);
    const e=find('game filter UI-only route skips provider initialization');
    const end=e.replacement.indexOf('return this.logger.info("Game filter INIT")');
    const funcs=vm.runInNewContext('({'+e.replacement.slice(0,end)+'throw Error("provider path");}})',{
        window:{__CRIMSON_CONFIG__:{nativeUiPlayground:true}}, i:{naB:class{constructor(){this.modsSlotsInfo={slots:[{}, {}, {}]}}}},_:{Q:x=>x}});
    const callbacks=[];
    const page={route:{snapshot:{params:{nextUiOnly:'true'}}},igoConfig:{branding:'GFE'},navigationService:{escapeEvent:()=>({pipe(){return this},subscribe(fn){callbacks.push(fn)}})},onBackClicked(){this.back=true;}};
    funcs.ngOnInit.call(page);
    assert.equal(page.nextUiOnly,true); assert.equal(page.disabledDueToGlobalToggle,true);
    assert.equal(page.isAppStartedReceived,false); assert.equal(page.nvCameraSessionExists,false);
    assert.equal(page.slots.length,3); callbacks[0](); assert.equal(page.back,true);
    assert.ok(find('native filter section no provider initialization for UI-only').replacement.includes('if(this.nextUiOnly)'));
    assert.ok(find('native filter section no provider list refresh for UI-only').replacement.includes('this.filterListRender=[];return;'));
    assert.ok(find('native filter section UI-only cleanup skips provider settings writes').replacement.includes('if(this.nextUiOnly)'));
});

test('OBS entry and native child page use supplied icon and exact native routing',async()=>{
    const find=label=>manifest.edits.find(e=>e.label===label);
    const asset=path.join(__dirname,'../Base/Overlay-Base/Settings/Notifications/obs-studio-icon.png');
    const icon=find('register supplied OBS icon in native icon registry').replacement;
    const base64=icon.match(/data:image\/png;base64,([A-Za-z0-9+/=]+)/)[1];
    assert.deepEqual(Buffer.from(base64,'base64'),fs.readFileSync(asset));
    assert.equal(sha(fs.readFileSync(asset)),'1ddb98f9d2aa0a75afb84c0c5376d8753349f4e5083dd332124b74594b9c1480');
    const parent=find('native OBS row appended after all notification controls');
    assert.ok(parent.replacement.indexOf('igo-next-obs-entry')>parent.replacement.indexOf('DNE(6,Pi'));
    assert.ok(find('native OBS settings subpage route').replacement.includes('{path:"obs",component:NextObsSettingsPage,data:{level:3}}'));
    const src=find('owned OBS settings native page and notification entry').replacement;
    const end=src.indexOf('let yo=(()=>{');
    class NativePage{
        constructor(nav,route,appbar){this.navigationService=nav;this.route=route;this.appBarService=appbar;}
        bar(title){this.title=title;}
        ngOnInit(){this.initialized=true;}
        ngOnDestroy(){this.destroyed=true;}
    }
    const calls=[],bindings=[],nodes=[],listeners=[];
    const i={rXU:x=>x,VBU:x=>x,Vt3(){},RV6:()=>({}),eBV(){},Njj:x=>x,R7$(){},DNE(...args){nodes.push(args)},nrm(...args){nodes.push(args)},EFF(...args){nodes.push(args)},j41(...args){nodes.push(args)},k0s(){},Y8G(k,v){bindings.push([k,v]);return i.Y8G},R50(k,v){bindings.push([k,v])},JRh(v){bindings.push(["text",v])},bIt(k,fn){listeners.push([k,fn])},mxI(k,fn){listeners.push([k,fn])}};
    const requests=[],timers=[];let saved={enabled:false,host:'127.0.0.1',port:4455,passwordConfigured:false};let failNext=false;
    const win={setInterval(fn,ms){timers.push([fn,ms]);return 1},clearInterval(t){timers.push(['clear',t])},async fetch(url,opts){
        requests.push({url,method:opts.method,body:opts.body&&JSON.parse(opts.body)});
        if(failNext){failNext=false;return {ok:false,status:503}}
        if(url.endsWith('/settings')&&opts.method==='POST'){const p=JSON.parse(opts.body);saved={enabled:p.enabled,host:p.host,port:p.port,passwordConfigured:saved.passwordConfigured||!!p.password}}
        return {ok:true,json:async()=>url.endsWith('/status')?{enabled:saved.enabled,connected:saved.enabled,recording:false,recordingKnown:false,host:saved.host,port:saved.port,version:'',error:''}:saved};
    }};
    const ctx={window:win,r:NativePage,i,f:{jby:{notifications:'notifications'}},l:{},n:{},a:{},c:{},m:{},Ve:{},Se:{},Ce:{nM:'native-checkbox-focus'},Z:{So:'real-native-checkbox'},Qe:{},se:{BC:'native-forms',vS:'native-ngmodel'},Be:{},Mr:(tv,normal,large)=>({'font-body2':tv,'font-body1':normal,'font-body-largefont0':large}),_o:(tv,normal,large)=>({'font-body3':tv,'font-body2':normal,'font-body-largefont1':large}),s:()=>({Q:'native-input',iV:'native-button'})};
    const types=vm.runInNewContext(src.slice(0,end)+'({entry:NextObsEntry,page:NextObsSettingsPage})',ctx);
    const nav={navigate:(...args)=>calls.push(args)};
    const entry=new types.entry(nav,{parent:{}},{isGFEMode:()=>true});entry.open();assert.ok(types.entry.ɵcmp.styles[0].includes("margin-inline:-16px"));assert.ok(types.entry.ɵcmp.styles[0].includes("display:flex;flex-direction:column;align-items:stretch"));
    assert.equal(calls[0][0][0],'../settings/obs');
    assert.ok(src.includes('["svgIcon","next_obs_studio","titleString","OBS Studio","subTitle","Connection and notifications"'));
    assert.ok(src.includes('i.nrm(0,"nv-divider")'));
    const page=new types.page(nav,{parent:{}},{});
    page.ngOnInit();await new Promise(resolve=>setImmediate(resolve));assert.equal(page.title,'OBS Studio');assert.equal(page.loaded,true);assert.equal(timers[0][1],2000);
    assert.equal(page.host,'127.0.0.1'); assert.equal(page.port,'4455'); assert.equal(page.password,'');
    assert.equal(page.showNotifications,true); assert.equal(page.connect,false);
    assert.deepEqual(Object.keys(page.events),['RECORD_STARTED','RECORD_STOPPED','RECORD_PAUSED','RECORD_RESUMED','INSTANT_REPLAY_STARTED','INSTANT_REPLAY_STOPPED','INSTANT_REPLAY_SAVED','BROADCAST_STARTED','BROADCAST_STOPPED']);
    const cmp=types.page.ɵcmp;cmp.template(1,page);cmp.template(2,page);
    assert.equal(nodes.filter(n=>n[1]==='mat-checkbox').length,9);
    assert.equal(nodes.filter(n=>n[1]==='mat-slide-toggle').length,2);
    assert.equal(nodes.filter(n=>n[1]==='nv-input').length,3);
    assert.ok(bindings.some(([k,v])=>k==='text'&&String(v).startsWith('Connection status:')));
    assert.ok(!nodes.some(n=>n[1]==='Gallery'||n[1]==='Test Connection'));
    assert.ok(bindings.some(([k,v])=>k==='inputType'&&v==='password'));
    assert.equal(bindings.length,cmp.vars);
    assert.equal(new Set(nodes.map(n=>n[0])).size,cmp.decls);
    page.port='65536'; assert.equal(page.canSave(),false);
    page.port='4460'; page.host=' 192.168.1.20 ';page.password='sample draft';assert.equal(page.canSave(),true);
    await page.save();assert.equal(page.host,'192.168.1.20');assert.equal(page.port,'4460');assert.equal(page.password,'');
    page.host='other';page.password='draft';page.undo();assert.equal(page.host,'192.168.1.20');assert.equal(page.password,'');
    await page.setConnect(true);assert.equal(page.connect,true);assert.equal(requests.filter(r=>r.method==='POST').at(-1).body.password,undefined);assert.equal(page.passwordConfigured,true);
    failNext=true;await page.setConnect(false);assert.equal(page.connect,true);assert.match(page.requestMessage,/Could not save/);
    page.showNotifications=false;bindings.length=0;cmp.template(2,page);
    assert.equal(bindings.filter(([k,v])=>k==='disabled'&&v===true).length,11);
    page.password='temporary';page.ngOnDestroy();assert.equal(page.password,'');assert.equal(page.destroyed,true);
    page.onBackClicked();assert.equal(calls[1][0][0],'../settings/notifications');
    assert.ok(cmp.styles[0].includes('[_nghost-%COMP%]{flex:1;position:absolute;width:100%;height:100%;box-sizing:border-box}'));assert.ok(cmp.dependencies.includes('real-native-checkbox')&&cmp.dependencies.includes('native-checkbox-focus')&&cmp.dependencies.includes('native-ngmodel'));assert.ok(cmp.styles[0].includes('.notification-label[_ngcontent-%COMP%]{padding-top:12px;padding-bottom:12px}'));assert.equal(page.obsCategoryClass['font-body2'],true);assert.equal(page.obsRowClass['font-body1'],true);assert.equal(page.obsCheckboxClass['igo-notification-mat'],true);
    assert.ok(src.includes('/api/obs/settings')&&src.includes('/api/obs/status')&&!src.includes('localStorage')&&!src.includes('WebSocket('));assert.deepEqual(timers.at(-1),['clear',1]);
});

test('original native AppThemeService applies light/dark and authoritative System colors without writing',()=>{
    let source=fs.readFileSync(path.join(__dirname,'../../../Frontend/osc/main.497d57969ef1c036.js'),'utf8');
    for(const e of manifest.edits){const i=source.indexOf(e.anchor);assert.ok(i>=0,e.label);source=source.slice(0,i)+e.replacement+source.slice(i+e.anchor.length);}
    const start=source.indexOf('const Sd=[{name:"Dark"'),end=source.indexOf(',x0=(()=>',start);
    const actual=source.slice(start,end)+';E0';
    const classes=new Set(),operations=[];let themeListener=null;
    const media={matches:false,addEventListener(_,fn){themeListener=fn},removeEventListener(){themeListener=null}};
    const win={matchMedia:()=>media,document:{body:{classList:{add:k=>classes.add(k),remove:k=>classes.delete(k)}}}};
    class Obs{constructor(values){this.values=values}pipe(...ops){return ops.reduce((x,f)=>f(x),this)}subscribe(fn){for(const v of this.values)fn(v)}}
    const map=fn=>o=>new Obs(o.values.map(fn)),tap=fn=>o=>{o.values.forEach(fn);return o};
    const cmds={Common:{Nvkvstorage:{Read:'Read',Notification:'Notification',Write:'Write',Delete:'Delete'},Applicationcontrol:{SetCEFWindowTheme:'Frame'}}};
    const ctx={ie:{jDH:x=>x,KVO:x=>x},L:{J6:0},n:{NZ:0},Ve:0,ue:{s:()=>o=>o},c:{T:map},I:{M:tap},T:{u:v=>map(()=>v)},M:{W:()=>o=>o},y:{of:v=>new Obs([v])},f:{$:v=>new Obs([v])},se:{Ts:cmds}};
    const Service=vm.runInNewContext(actual,ctx);
    let initial={key:'userThemePreference',value:'system',effectiveTheme:'light',revision:4,themeSeq:1};
    let live=initial;
    const bridge={executeCommand(cmd,p){operations.push([cmd,p]);return new Obs([cmd==='Read'?initial:cmd==='Notification'?live:true])}};
    const service=new Service({getLogger:()=>({info(){},error(){}})},bridge,{window:win});
    service.initialize().subscribe(()=>{});assert.equal(service.getCurrentTheme().key,'system');assert.equal(service.getCurrentAppliedTheme().key,'light');assert.ok(classes.has('light-theme'));assert.equal(themeListener,null,'Backend owns effective System, not stale media');
    live={...initial,effectiveTheme:'dark',themeSeq:2};service.listenAndApplyTheme().subscribe(()=>{});assert.equal(service.getCurrentTheme().key,'system');assert.ok(!classes.has('light-theme'));
    live={...initial,value:'light',effectiveTheme:'light',revision:5,themeSeq:3};service.listenAndApplyTheme().subscribe(()=>{});assert.ok(classes.has('light-theme'));assert.equal(service.getCurrentTheme().key,'light');
    live={...initial,effectiveTheme:null,revision:6};service.listenAndApplyTheme().subscribe(()=>{});assert.equal(typeof themeListener,'function');assert.ok(!classes.has('light-theme'));
    live={...initial,value:'dark',effectiveTheme:'dark',revision:7};service.listenAndApplyTheme().subscribe(()=>{});assert.equal(themeListener,null);assert.ok(!classes.has('light-theme'));
    assert.ok(operations.every(([cmd])=>cmd!=='Write'&&cmd!=='Delete'),'authoritative event application must not write');
    assert.ok(operations.some(([cmd,p])=>cmd==='Frame'&&p.systemTheme==='light'));
    const css=fs.readFileSync(path.join(__dirname,'../../../Frontend/osc/styles.ce91e2858f72d1ca.css'),'utf8');assert.ok(css.includes('body.light-theme{--hig-dialog-bg-color: #f7f7f7'));
});

test('local unavailable feature entries preserve provider guards and navigation origin',()=>{
    const find=label=>manifest.edits.find(e=>e.label===label).replacement;
    assert.match(find('DEV NGX native disabled state'),/dlssoverride.dlssoverride/);
    assert.match(find('DEV G-Assist disabled when no provider'),/mainMenu.NotAvailable/);
    const window={__CRIMSON_CONFIG__:{nativeUiPlayground:true}};
    for(const [label,method] of [['DEV NGX click guard','onNgxClicked'],['DEV G-Assist click guard','onGAssistClicked']]){
        const replacement=find(label);
        const prefix=replacement.slice(0,replacement.lastIndexOf('this.logger'));
        const obj=vm.runInNewContext('({'+prefix+'throw Error("provider accessed");}})',{window,M:{jby:{mainMenu:"main"}}});
        const calls=[];assert.doesNotThrow(()=>obj[method].call({isGfn:false,route:{parent:{}},navigationService:{navigate:(...a)=>calls.push(a)}}));assert.equal(calls.length,1);assert.equal(calls[0][0][1].nextUiOnly,"true");
        assert.throws(()=>obj[method].call({isGfn:true}),/provider accessed/);
    }
    const replacement=find('DEV Highlights page without SDK queries');
    const prefix=replacement.slice(0,replacement.indexOf('this.highlightsOnL0&&'));
    const obj=vm.runInNewContext('({'+prefix+'throw Error("SDK accessed");}})',{window});
    Object.setPrototypeOf(obj,{ngOnInit(){}});
    for(const [origin,caller] of [['settings','../settings/settings'],['main','../main-menu']]){
        const state={igoConfig:{branding:'GFE'},route:{snapshot:{params:{nextHighlightsOrigin:origin}}}};
        obj.ngOnInit.call(state);
        assert.equal(state.caller,caller);
        assert.equal(state.hlCaptureSwitchModel,false);
        assert.equal(state.nextHighlightsUnavailable,true);
    }
    assert.match(find('DEV Highlights capture toggle disabled'),/nextHighlightsUnavailable/);
});
test('native main menu scrolls internally without shrinking the content group',()=>{
    const edit=manifest.edits.find(e=>e.label==='native main menu vertical scroll with fixed app bar');
    assert.ok(edit);
    assert.match(edit.replacement,/overflow-y:auto;overflow-x:hidden/);
    assert.match(edit.replacement,/align-self:flex-start;height:max-content!important;min-height:100%!important/);
    assert.match(edit.replacement,/nv-divider\[_ngcontent-%COMP%\]\{margin-top:auto!important\}/);
    const gameProfile=manifest.edits.find(e=>e.label==='native Game Profiles main menu insert');
    assert.ok(gameProfile);
    assert.match(gameProfile.replacement,/f\.qex\(9\),f\.nrm\(10,"nv-divider",7\),f\.DNE\(18,NextGameProfilesMainRow,1,2,"ng-container",3\)/);
    assert.match(edit.replacement,/div\[fxflex\]\{flex:0 0 auto!important;max-height:none!important\}/);
    const row=manifest.edits.find(e=>e.label==='native Game Profiles main menu constants');
    assert.match(row.replacement,/nextGameProfiles.preference/);
    const webcam=manifest.edits.find(e=>e.label==='local main menu webcam visibility');
    assert.match(webcam.replacement,/gn.isGfn&&gn.isWebcamEnabled/);
    assert.ok(!edit.replacement.includes('.sidebar-content'));
});
test('deep native lazy bundles are pinned, deterministic and provider-guarded',()=>{
    for(const name of ['177.51c6c837ebd192b5.js','137.b12ae6cf932a6e38.js']){
      const chunk=manifest.additionalBundles.find(b=>b.vendorFile===name);
      const raw=fs.readFileSync(path.join(vendorDir,name));
      assert.equal(sha(raw),chunk.inputSha256);
      let body=raw.toString('utf8');
      for(const e of chunk.edits){assert.equal(body.split(e.anchor).length,2,e.label);body=body.replace(e.anchor,()=>e.replacement);}
      assert.equal(sha(Buffer.from(body)),chunk.outputSha256);
      assert.match(body,/nextUiOnly/);
      assert.match(body,/mainMenu.NotAvailable/);
      new vm.Script(body);
    }
});
