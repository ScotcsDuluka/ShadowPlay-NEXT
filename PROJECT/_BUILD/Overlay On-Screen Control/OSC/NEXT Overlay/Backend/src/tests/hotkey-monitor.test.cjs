'use strict';
const {test}=require('node:test'),assert=require('node:assert/strict'),fs=require('node:fs'),vm=require('node:vm'),path=require('node:path');
const source=fs.readFileSync(path.join(__dirname,'../Base/Overlay-Base/Settings/Keyboard Shortcuts/hotkey-monitor.js'),'utf8');
const playground=fs.readFileSync(path.join(__dirname,'../Module/NativeUI/dev-playground.js'),'utf8');
function setup(withPreview=false){
    const forwarded=[],fetches=[],listeners={};let activePage=true,timer=null,clears=0,id=0;
    const ctx={crypto:{randomUUID:()=> 'test-editor-lease'},setTimeout,clearTimeout,setInterval:f=>(timer=f,++id),clearInterval:()=>{timer=null;clears++;},document:{querySelector:()=>activePage?{}:null},fetch:(url,opts)=>{fetches.push({url,body:JSON.parse(opts.body)});return Promise.resolve({});},addEventListener:(k,f)=>{listeners[k]=f;},cefQuery:opts=>{forwarded.push(JSON.parse(opts.request));opts.onSuccess?.('{"_return_internal":0}');return 77;},cefQueryCancel:()=>{},__CRIMSON_CONFIG__:{nativeUiPlayground:withPreview}};ctx.window=ctx;vm.runInNewContext(source,ctx);if(withPreview)vm.runInNewContext(playground,ctx);
    const call=(method,payload)=>new Promise(resolve=>ctx.cefQuery({request:JSON.stringify({command:'QUERY_IPC_EXTENSION_MESSAGE',module:'ShareServer',method,payload}),onSuccess:s=>resolve(JSON.parse(s))}));
    return {ctx,call,forwarded,fetches,listeners,tick:()=>timer?.(),hide:()=>{activePage=false;},clears:()=>clears};
}
test('native editing pause obtains owner lease; heartbeat and page removal release without triggering shortcuts',async()=>{
    const a=setup();await a.call('SetHotkeyMonitoring',{enable:false});
    assert.equal(a.forwarded[0].payload.leaseId,'test-editor-lease');assert.equal(a.forwarded[0].payload.leaseSeq,1);
    a.tick();assert.deepEqual(a.fetches[0].body,{enable:false,leaseId:'test-editor-lease',leaseSeq:2});
    await a.call('SetHotkeyShortcut',{hotkey:'OpenIGO',keys:[18,90]});assert.equal(a.forwarded[1].payload.leaseId,'test-editor-lease');
    a.hide();a.tick();assert.deepEqual(a.fetches[1].body,{enable:true,leaseId:'test-editor-lease',leaseSeq:4});assert.ok(a.clears()>0);
    assert.ok(a.forwarded.every(x=>x.method==='SetHotkeyMonitoring'||x.method==='SetHotkeyShortcut'));
});
test('native back and pagehide stop lease; playground forwards real hotkey IPC instead of mock data',async()=>{
    const a=setup(true);await a.call('SetHotkeyMonitoring',{enable:false});await a.call('GetHotkeyShortcut',{hotkey:'OpenIGO'});await a.call('SetHotkeyShortcut',{hotkey:'OpenIGO',keys:[17,18,89]});await a.call('ResetHotkeysToDefault',{});
    assert.equal(a.forwarded[1].method,'GetHotkeyShortcut');assert.equal(a.forwarded[2].payload.leaseId,'test-editor-lease');assert.equal(a.forwarded[3].payload.leaseId,'test-editor-lease');
    await a.call('SetHotkeyMonitoring',{enable:true});a.tick();assert.equal(a.fetches.length,0);assert.ok(a.clears()>0);
    await a.call('SetHotkeyMonitoring',{enable:false});a.listeners.pagehide();assert.equal(a.fetches.at(-1).body.enable,true);assert.equal(a.fetches.at(-1).body.leaseId,'test-editor-lease');
});
