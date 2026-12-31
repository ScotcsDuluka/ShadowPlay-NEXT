'use strict';
// Test-owned ReShade + Ansel Pipe + NodeAPI HTTP contract.
const assert=require('node:assert/strict');
const path=require('node:path'),fs=require('node:fs'),os=require('node:os'),http=require('node:http');
const pid=Number(process.argv[2]);
if(!Number.isInteger(pid)||pid<=0)throw new Error('Expected positive fixture PID');
const repo=path.resolve(__dirname,'../..');
const nodeRoot=path.join(repo,'Project','_BUILD','Overlay On-Screen Control','NEXT ShadowPlay');
const express=require(path.join(nodeRoot,'node_modules','express'));
const {AnselClient}=require(path.join(nodeRoot,'shims','ansel-client'));
const mount=require(path.join(nodeRoot,'shims','game-filter-route'));
const sleep=ms=>new Promise(resolve=>setTimeout(resolve,ms));
const settingsPath=path.join(os.tmpdir(),'spn-ansel-d3d11-'+process.pid+'.json');
async function main(){
  let target,reason;
  const client=new AnselClient({timeout:2300});
  if(process.argv.includes('--expect-disconnected')){
    let disconnected;
    try{await client.state(pid)}catch(error){disconnected=error}
    assert.ok(disconnected,'Old native pipe must disappear after fixture exit');
    assert.equal(disconnected.code,'ANSEL_UNAVAILABLE');
    console.log('PASS NATIVE_PIPE_DISCONNECTED pid='+pid+' code='+disconnected.code);
    const app=express();
    const route=mount(app,null,{poll:false,settingsPath});
    let server;
    try{
      server=await new Promise(resolve=>{const s=app.listen(0,'127.0.0.1',()=>resolve(s))});
      const response=await new Promise((resolve,reject)=>{
        const req=http.get({hostname:'127.0.0.1',port:server.address().port,
          path:'/Duluka/v.1.0/GameFilter/State?refresh=1',headers:{'x-ansel-game-pid':String(pid)}},res=>{
          let raw='';res.on('data',chunk=>raw+=chunk);
          res.on('end',()=>{try{resolve({status:res.statusCode,body:JSON.parse(raw)})}catch(e){reject(e)}});
        });req.on('error',reject);
      });
      assert.equal(response.status,503);assert.equal(response.body.code,'ANSEL_UNAVAILABLE');
      assert.equal(response.body.connected,false);
      console.log('PASS NODEAPI_HTTP_DISCONNECTED status=503 code=ANSEL_UNAVAILABLE');
    }finally{
      route.close();
      if(server)await new Promise(resolve=>server.close(resolve));
      try{fs.unlinkSync(settingsPath)}catch(_){}
    }
    return;
  }
  const deadline=Date.now()+12000;
  while(Date.now()<deadline){
    try{target=await client.state(pid);break}
    catch(error){reason=error;await sleep(180)}
  }
  if(!target)throw new Error('No responding fixture pipe: '+(reason&&reason.message));
  const expectFilter=process.argv.includes('--expect-filter');
  if(expectFilter){
    const effectsDeadline=Date.now()+12000;
    while(!target.state.filters.length && Date.now()<effectsDeadline){
      await sleep(300);
      target=await client.state(pid);
    }
    assert.ok(target.state.filters.length>0,'ReShade did not expose any compiled test shader');
    console.log('PASS REAL_RESHADE_CATALOG count='+target.state.filters.length);
  }
  assert.equal(target.state.pid,pid);assert.equal(target.state.api,'D3D11');
  assert.equal(target.state.protocol,1);assert.ok(target.state.session);
  assert.ok(target.state.generation>=1);
  console.log('PASS REAL_NATIVE_PIPE pid='+pid+' generation='+target.state.generation+' filters='+target.state.filters.length);
  const app=express(),events=[];
  const route=mount(app,{emit:(topic,data)=>events.push({topic,data})},
    {client:new AnselClient({timeout:2300}),poll:false,settingsPath});
  let server;
  try{
    server=await new Promise(resolve=>{const s=app.listen(0,'127.0.0.1',()=>resolve(s))});
    function request(method,endpoint,data){
      const payload=data===undefined?null:JSON.stringify(data);
      return new Promise((resolve,reject)=>{
        const req=http.request({hostname:'127.0.0.1',port:server.address().port,method,path:endpoint,
          headers:Object.assign({'x-ansel-game-pid':String(pid)},payload?
            {'Content-Type':'application/json','Content-Length':Buffer.byteLength(payload)}:{})},
          res=>{let raw='';res.on('data',c=>raw+=c);res.on('end',()=>{
            try{resolve({status:res.statusCode,body:JSON.parse(raw)})}catch(error){reject(error)}
          })});
        req.setTimeout(4000,()=>req.destroy(new Error('HTTP timeout')));
        req.on('error',reject);req.end(payload);
      });
    }
    const state=await request('GET','/Duluka/v.1.0/GameFilter/State?refresh=1');
    assert.equal(state.status,200,JSON.stringify(state.body));assert.equal(state.body.connected,true);
    assert.equal(state.body.pid,pid);assert.equal(state.body.api,'D3D11');
    assert.equal(state.body.session,target.state.session);
    console.log('PASS REAL_NODEAPI_HTTP_STATE status=200 connected=true');
    const available=await request('POST','/NvCamera/v.1.0/GetAvailable',{});
    assert.equal(available.status,200);assert.equal(available.body.available,true);
    const filters=await request('POST','/NvCamera/v.1.0/GetFilters',{});
    assert.equal(filters.status,200);assert.ok(Array.isArray(filters.body.filters));
    console.log('PASS REAL_NVCAMERA_API filters='+filters.body.filters.length);
    if(expectFilter){
      assert.ok(filters.body.filters.length>=1,'NodeAPI filtered away ReShade shader');
      const filterId=target.state.filters[0].id;
      const selected=await request('POST','/NvCamera/v.1.0/Filter',{type:filterId,stackIdx:0});
      assert.equal(selected.status,200,'select failed: '+JSON.stringify(selected.body));
      const current=await request('GET','/Duluka/v.1.0/GameFilter/State?refresh=1');
      assert.equal(current.status,200);
      assert.ok(current.body.stack.includes(filterId),'selected technique not enabled');
      console.log('PASS REAL_NATIVE_FILTER_SELECT stack='+current.body.stack.length);
      const controls=current.body.filters.find(filter=>filter.id===filterId).controls;
      const strength=controls.find(control=>control.id==='Strength'||control.name==='Strength');
      assert.ok(strength,'ReShade shader Strength uniform not found: '+JSON.stringify(controls));
      const changed=await request('POST','/NvCamera/v.1.1/Filter/'+encodeURIComponent(filterId)+'/Attribute',
        {controlId:'Strength',value:[0.7],stackIdx:0});
      assert.equal(changed.status,200,'uniform write failed: '+JSON.stringify(changed.body));
      const readback=await request('GET','/Duluka/v.1.0/GameFilter/State?refresh=1');
      assert.equal(readback.status,200);
      const readControl=readback.body.filters.find(filter=>filter.id===filterId).controls.find(control=>control.id==='Strength'||control.name==='Strength');
      assert.ok(readControl && Array.isArray(readControl.currentValue));
      assert.ok(Math.abs(readControl.currentValue[0]-0.7)<0.001,'uniform readback differs');
      console.log('PASS REAL_RESHADE_UNIFORM_WRITE_READBACK value='+readControl.currentValue[0]);
      let staleFailure;
      try{
        await client.exchange(target.name,{
          op:'attribute',
          session:readback.body.session,
          generation:readback.body.generation+1,
          body:{id:filterId,controlId:'Strength',value:[0.4],stackIdx:0}
        });
      }catch(error){staleFailure=error}
      assert.ok(staleFailure,'Native adapter accepted a stale effect generation');
      assert.equal(staleFailure.status,409);
      assert.equal(staleFailure.code,'STALE_SESSION');
      const afterStale=await request('GET','/Duluka/v.1.0/GameFilter/State?refresh=1');
      const staleControl=afterStale.body.filters.find(f=>f.id===filterId).controls.find(c=>c.id==='Strength'||c.name==='Strength');
      assert.ok(Math.abs(staleControl.currentValue[0]-0.7)<0.001,'Stale native mutation affected ReShade uniform');
      console.log('PASS NATIVE_STALE_GENERATION_GUARD 409_STALE_SESSION_UNIFORM_UNCHANGED');
      const rejected=await request('POST','/NvCamera/v.1.1/Filter/'+encodeURIComponent(filterId)+'/Attribute',
        {controlId:'Strength',value:[1.5],stackIdx:0});
      assert.equal(rejected.status,400,'Out-of-range change was accepted');
      assert.equal(rejected.body.codeText,'OUT_OF_RANGE');
      const afterReject=await request('GET','/Duluka/v.1.0/GameFilter/State?refresh=1');
      const unchanged=afterReject.body.filters.find(filter=>filter.id===filterId).controls.find(control=>control.id==='Strength'||control.name==='Strength');
      assert.ok(Math.abs(unchanged.currentValue[0]-0.7)<0.001,'Rejected write changed native value');
      console.log('PASS REAL_RESHADE_RANGE_GUARD oldUniformPreserved');
      const disabled=await request('POST','/NvCamera/v.1.0/EnableMods',{globalEnable:false});
      assert.equal(disabled.status,200,'effects disable failed: '+JSON.stringify(disabled.body));
      const off=await request('GET','/Duluka/v.1.0/GameFilter/State?refresh=1');
      assert.equal(off.body.enabled,false,'native effects did not disable');
      const enabled=await request('POST','/NvCamera/v.1.0/EnableMods',{globalEnable:true});
      assert.equal(enabled.status,200,'effects enable failed: '+JSON.stringify(enabled.body));
      const on=await request('GET','/Duluka/v.1.0/GameFilter/State?refresh=1');
      assert.equal(on.body.enabled,true,'native effects did not re-enable');
      console.log('PASS REAL_RESHADE_EFFECTS_DISABLE_ENABLE');
      if(process.argv.includes('--expect-preset')){
        const presetBefore=await request('GET','/Duluka/v.1.0/GameFilter/State?refresh=1');
        const info=presetBefore.body.preset;
        assert.ok(info&&info.supported===true&&typeof info.directory==='string');
        const allowed=path.resolve(repo,'build_test','SPN_AnselD3D11_E2E').toLowerCase()+path.sep;
        const actual=path.resolve(info.directory).toLowerCase();
        assert.ok(actual.startsWith(allowed),'Preset target escapes test-owned sandbox: '+actual);
        const selectedPreset=await request('POST','/Duluka/v.1.0/GameFilter/Preset/Select',{slot:1});
        assert.equal(selectedPreset.status,200,'Preset Select failed: '+JSON.stringify(selectedPreset.body));
        const ini=path.join(info.directory,'NVIDIA-GameFilter-Preset1.ini');
        assert.ok(fs.existsSync(ini),'Native did not create test-owned Preset 1 file');
        const afterPreset=await request('GET','/Duluka/v.1.0/GameFilter/State?refresh=1');
        assert.equal(afterPreset.status,200);
        assert.equal(afterPreset.body.preset.activeSlot,1,'ReShade did not activate Preset 1');
        console.log('PASS REAL_RESHADE_PRESET_SELECT_AND_INI_PERSISTENCE');
      }
    }
    assert.ok(events.some(event=>event.data&&event.data.type==='anselState'),'Missing OSC anselState event');
    console.log('PASS OSC_NOTIFICATION_FROM_REAL_RUNTIME');
    console.log('PASS REAL D3D11 RESHADE -> ANSEL PIPE -> NODEAPI HTTP -> OSC NOTIFICATION');
  }finally{
    route.close();
    if(server)await new Promise(resolve=>server.close(resolve));
    try{fs.unlinkSync(settingsPath)}catch(_){}
  }
}
main().catch(error=>{console.error('FAIL LIVE PIPE/HTTP:',error.stack||error);process.exitCode=1});
