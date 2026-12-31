'use strict';
const {test}=require('node:test'),assert=require('node:assert/strict'),fs=require('node:fs'),path=require('node:path'),vm=require('node:vm');
const root=path.join(__dirname,'../src');
const api=fs.readFileSync(path.join(root,'Communication/OscHostApi.inc'),'utf8');
const browser=fs.readFileSync(path.join(root,'CEF/OscCefBrowser.inc'),'utf8');
const core=fs.readFileSync(path.join(root,'Base/OscHostCore.inc'),'utf8');
const windowSource=fs.readFileSync(path.join(root,'Window/OscWindowProcedure.inc'),'utf8');
const code=api.match(/const std::string js = R"OSC\(([\s\S]+?)\)OSC" \+ std::string/)[1];
function document(shimReady=true) {
 const window={}, actions=[], timers=[];
 const shim={pageAction:action=>actions.push(action)};
 if(shimReady)window.__crimsonShim=shim;
 const context=vm.createContext({window,setTimeout:fn=>timers.push(fn)});
 return {window,actions,timers,shim,dispatch:(revision,action)=>vm.runInContext(code+'('+revision+','+JSON.stringify(action)+');',context),
   tick:()=>{const queued=timers.splice(0);queued.forEach(fn=>fn());}};
}
test('host navigation reconciles authoritative state at CEF UI execution, never a historical pre-browser close',()=>{
 assert.ok(![core,api,browser].some(text=>text.includes('g_pending_page_action')));
 assert.match(browser,/completed navigation[\s\S]{0,230}QueueOscPageAction\(\);/);
 assert.match(api,/class OscPageActionTask[\s\S]{0,850}g_ui_open_snapshot\.load\(std::memory_order_acquire\)/);
 assert.match(api,/static void QueueOscPageAction\(\)[\s\S]{0,300}CefPostTask\(TID_UI, new OscPageActionTask\(\)\)/);
 assert.equal([...windowSource.matchAll(/QueueOscPageAction\(\);/g)].length,2);
});
test('same-document repeated open after load does not restart even if shim did not implement dedup',()=>{
 const d=document(); d.dispatch(1,'open');d.dispatch(2,'open');d.dispatch(3,'open'); assert.deepEqual(d.actions,['open']);
});
test('real close and subsequent open remain delivered',()=>{
 const d=document();d.dispatch(1,'open');d.dispatch(2,'close');d.dispatch(3,'open'); assert.deepEqual(d.actions,['open','close','open']);
});
test('startup before shim receives only latest absolute intent and ignores superseded retries',()=>{
 const d=document(false);d.dispatch(1,'close');d.dispatch(2,'open');d.dispatch(3,'open');d.window.__crimsonShim=d.shim;d.tick();assert.deepEqual(d.actions,['open']);assert.equal(d.timers.length,0);
});
test('out-of-order stale dispatch cannot cancel current state',()=>{
 const d=document();d.dispatch(4,'open');d.dispatch(3,'close');assert.deepEqual(d.actions,['open']);
});
test('new document and replaced shim get current state again',()=>{
 const d=document();d.dispatch(1,'open');const replacement=[];d.window.__crimsonShim={pageAction:action=>replacement.push(action)};d.dispatch(2,'open');assert.deepEqual(replacement,['open']);
 const fresh=document();fresh.dispatch(3,'open');assert.deepEqual(fresh.actions,['open']);
});
test('no permanently scheduled retry if shim never loads',()=>{
 const d=document(false);d.dispatch(1,'open');for(let i=0;i<160;i++)d.tick();assert.equal(d.timers.length,0);assert.deepEqual(d.actions,[]);
});
