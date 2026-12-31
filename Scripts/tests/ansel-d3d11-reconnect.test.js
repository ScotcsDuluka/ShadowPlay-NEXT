'use strict';
// Lifecycle test: ONE NodeAPI server, TWO successive TEST-OWNED ReShade D3D11 processes.
// Never injects a game, modifies deployed Runtime or records desktop/audio.
const assert=require('node:assert/strict');
const path=require('node:path'),fs=require('node:fs'),os=require('node:os'),http=require('node:http');
const {spawn}=require('node:child_process');
const dir=path.resolve(process.argv[2]||'');
if(!process.argv[2]||!dir.includes('SPN_AnselD3D11_E2E'))throw new Error('Fixture directory must be an isolated SPN_AnselD3D11_E2E sandbox');
const frames=Number(process.argv[3]||650);
if(!Number.isInteger(frames)||frames<300||frames>2500)throw new Error('Invalid fixture frame count');
const repo=path.resolve(__dirname,'../..');
const nodeRoot=path.join(repo,'Project','_BUILD','Overlay On-Screen Control','NEXT ShadowPlay');
const express=require(path.join(nodeRoot,'node_modules','express'));
const mount=require(path.join(nodeRoot,'shims','game-filter-route'));
const settingsPath=path.join(os.tmpdir(),'spn-ansel-reconnect-'+process.pid+'.json');
const exe=path.join(dir,'D3D11 Ansel Live Fixture.exe');
const dll=path.join(dir,'Ansel Adapter.dll');
const sleep=ms=>new Promise(resolve=>setTimeout(resolve,ms));
let liveChildren=[];
function startFixture(){
  const child=spawn(exe,['system',dll,String(frames)],{cwd:dir,windowsHide:false,stdio:['ignore','pipe','pipe']});
  let output='',errors='';
  child.stdout.on('data',chunk=>{output=(output+String(chunk)).slice(-30000)});
  child.stderr.on('data',chunk=>{errors=(errors+String(chunk)).slice(-30000)});
  const exited=new Promise((resolve,reject)=>{
    child.once('error',reject);
    child.once('exit',(code,signal)=>resolve({code,signal}));
  });
  child.exited=exited;
  child.getLogs=()=>({output,errors});
  liveChildren.push(child);
  return child;
}
async function expectExit(child){
  let alarm;
  let outcome;
  try{
    outcome=await Promise.race([child.exited,new Promise((resolve,reject)=>{
      alarm=setTimeout(()=>reject(new Error('Fixture did not exit (test-owned PID '+child.pid+')')),70000);
    })]);
  }finally{if(alarm)clearTimeout(alarm)}
  assert.equal(outcome.code,0,'Fixture nonzero exit: '+JSON.stringify(outcome)+' '+JSON.stringify(child.getLogs()));
  console.log('PASS TEST_OWNED_D3D11_FIXTURE_EXIT_0 pid='+child.pid);
}
async function main(){
  const emitted=[];
  const app=express();
  const route=mount(app,{emit:(topic,data)=>emitted.push({topic,data})},{poll:false,settingsPath});
  let server;
  try{
    server=await new Promise(resolve=>{const s=app.listen(0,'127.0.0.1',()=>resolve(s))});
    function req(method,url,pid,body){
      const payload=body===undefined?null:JSON.stringify(body);
      return new Promise((resolve,reject)=>{
        const headers=Object.assign({},pid?{'x-ansel-game-pid':String(pid)}:{},
          payload?{'Content-Type':'application/json','Content-Length':Buffer.byteLength(payload)}:{});
        const request=http.request({hostname:'127.0.0.1',port:server.address().port,method,path:url,headers},
          response=>{let raw='';response.on('data',chunk=>raw+=chunk);
            response.on('end',()=>{try{resolve({status:response.statusCode,data:JSON.parse(raw)})}catch(error){reject(error)}})});
        request.setTimeout(4500,()=>request.destroy(new Error('HTTP timed out')));
        request.on('error',reject);request.end(payload);
      });
    }
    async function waitConnected(pid){
      const until=Date.now()+15000;
      let last;
      while(Date.now()<until){
        try{
          const reply=await req('GET','/Duluka/v.1.0/GameFilter/State?refresh=1',pid);
          if(reply.status===200&&reply.data.connected&&reply.data.pid===pid&&reply.data.filters.length>0)return reply.data;
          last=JSON.stringify(reply);
        }catch(error){last=error.message}
        await sleep(200);
      }
      throw new Error('No responding test fixture '+pid+' last='+last);
    }
    const first=startFixture();
    console.log('FIRST_FIXTURE_PID='+first.pid);
    const firstState=await waitConnected(first.pid);
    assert.equal(firstState.api,'D3D11');
    assert.equal(firstState.protocol,1);
    assert.ok(firstState.session);
    console.log('PASS FIRST_SESSION_CONNECTED session='+firstState.session);
    const editing=await req('POST','/NvCamera/v.1.0/Capture/Control',first.pid,{capture:true});
    assert.equal(editing.status,200,'Start editing failed: '+JSON.stringify(editing.data));
    console.log('PASS FIRST_EDITOR_SESSION_ESTABLISHED');
    await expectExit(first);
    const gone=await req('GET','/Duluka/v.1.0/GameFilter/State?refresh=1',first.pid);
    assert.equal(gone.status,503,JSON.stringify(gone.data));
    assert.equal(gone.data.code,'ANSEL_UNAVAILABLE');
    assert.equal(gone.data.connected,false);
    assert.ok(emitted.some(e=>e.data&&e.data.type==='anselState'&&e.data.connected===false&&e.data.processId===first.pid));
    console.log('PASS EXISTING_ROUTE_DETECTS_DISCONNECT_AND_EMITS_OSC_EVENT');

    const second=startFixture();
    console.log('SECOND_FIXTURE_PID='+second.pid);
    const secondState=await waitConnected(second.pid);
    assert.equal(secondState.api,'D3D11');
    assert.notEqual(secondState.session,firstState.session,'Native session was reused across process lifetime');
    assert.ok(emitted.filter(e=>e.data&&e.data.type==='anselState'&&e.data.connected===true).length>=2,
      'OSC was not notified when the second runtime connected');
    console.log('PASS SECOND_SESSION_AUTO_RECONNECT_NEW_IDENTITY');
    const id=secondState.filters[0].id;
    const stale=await req('POST','/NvCamera/v.1.0/Filter',null,{type:id,stackIdx:0});
    assert.equal(stale.status,409,'Unscoped stale editor was allowed: '+JSON.stringify(stale.data));
    assert.equal(stale.data.codeText,'STALE_SESSION');
    console.log('PASS OLD_EDITOR_MUTATION_REJECTED_UNTIL_EXPLICIT_REOPEN');
    const newEditor=await req('POST','/NvCamera/v.1.0/Capture/Control',second.pid,{capture:true});
    assert.equal(newEditor.status,200,'New editor failed to open: '+JSON.stringify(newEditor.data));
    const select=await req('POST','/NvCamera/v.1.0/Filter',second.pid,{type:id,stackIdx:0});
    assert.equal(select.status,200,'New editor select failed: '+JSON.stringify(select.data));
    const active=await req('GET','/Duluka/v.1.0/GameFilter/State?refresh=1',second.pid);
    assert.equal(active.status,200);
    assert.ok(active.data.stack.includes(id));
    console.log('PASS REOPENED_EDITOR_CONTROLS_NEW_RUNTIME');
    await expectExit(second);
    const goneAgain=await req('GET','/Duluka/v.1.0/GameFilter/State?refresh=1',second.pid);
    assert.equal(goneAgain.status,503);
    assert.equal(goneAgain.data.code,'ANSEL_UNAVAILABLE');
    console.log('PASS SECOND_DISCONNECT_CLEARS_NATIVE_AND_HTTP_STATE');
    console.log('PASS ONE_PERSISTENT_NODEAPI_ROUTE_TWO_REAL_RESHADE_RUNTIMES_RECONNECTED');
  }finally{
    route.close();
    if(server)await new Promise(resolve=>server.close(resolve));
    try{fs.unlinkSync(settingsPath)}catch(_){}
    // No child is killed; owned fixtures are finite and naturally exit.
    await Promise.allSettled(liveChildren.map(c=>c.exited));
  }
}
main().catch(error=>{console.error('FAIL D3D11 RECONNECT LIFECYCLE:',error.stack||error);process.exitCode=1});
