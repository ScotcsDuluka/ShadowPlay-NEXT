'use strict';
const test=require('node:test'),assert=require('node:assert/strict'),fs=require('node:fs'),path=require('node:path');
const createClient=require('../launcher-game-profile-client.cjs'),localeRows=require('../launcher-game-profile-locales.cjs');
const base='/Duluka/v1/gpu/',exe='C:\\Games\\RealGame.exe',gpu='PCI\\VEN_10DE&DEV_2206';
function harness(responses){
  const requests=[];
  const client=createClient(async(url,opts)=>{
    assert.equal(opts.headers['X-NEXT-Game-Profile'],'1');
    const route=url.slice(base.length);assert.ok(url.startsWith(base));
    const request={route,method:opts.method,body:opts.body&&JSON.parse(opts.body)};
    requests.push(request);
    if(opts.method==='POST')assert.equal(opts.headers['Content-Type'],'application/json');
    else assert.equal(opts.body,undefined);
    assert.ok(opts.signal);
    assert.ok(Object.hasOwn(responses,route),'Unexpected '+route);
    const x=responses[route];return {ok:!(x.error),status:x.error?503:200,json:async()=>x};
  });
  return {client,requests};
}
test('manager uses real profiles and Windows entries without duplicating path or adapter IDs',async()=>{
  const {client,requests}=harness({manager:{profiles:[{name:'Game',exePath:exe,selectedAdapterId:gpu}],
    windowsApps:[{exePath:exe.toLowerCase(),selectedAdapterId:gpu},{exePath:'C:\\Apps\\Other.exe'},{exePath:'uwp!App'}],
    adapters:[{adapterId:gpu,name:'GPU'},{adapterId:gpu.toLowerCase(),name:'Duplicate'}]}});
  assert.deepEqual(requests,[]);
  const result=await client.manager();
  assert.equal(result.profiles.length,2);
  assert.equal(result.profiles[0].name,'Game');
  assert.equal(result.profiles[0].currentAdapterId,gpu);
  assert.equal(result.profiles[1].windowsOnly,true);
  assert.equal(result.adapters.length,1);
  assert.deepEqual(requests,[{route:'manager',method:'GET',body:undefined}]);
});
test('native picker cancellation never saves; actual picker and running game operations use real endpoints',async()=>{
  const cancelled=harness({'file-picker/executable':{cancelled:true}});
  assert.equal(await cancelled.client.pick(),null);
  const h=harness({'file-picker/executable':{cancelled:false,exePath:exe},'profiles/save':{saved:true},'running-games':{games:[{name:'Game',exePath:exe}]},'profiles/add':{added:true}});
  const picked=await h.client.pick();assert.equal(picked.name,'RealGame');
  await h.client.save(picked,'');
  const [running]=await h.client.running();await h.client.addRunning(running);
  assert.deepEqual(h.requests.map(x=>x.route),['file-picker/executable','profiles/save','running-games','profiles/add']);
  assert.equal(h.requests[1].body.selectedAdapterId,'');
  assert.deepEqual(h.requests[3].body,{exePath:exe});
});
test('GPU apply and restore require a verified backend acknowledgement, partial failure is not claimed applied',async()=>{
  const profile={name:'Game',exePath:exe};
  const h=harness({'profiles/save':{saved:true},'preference/apply':{applied:true,preferenceEventPublished:true},'preference/remove':{removed:true,preferenceEventPublished:false},'profiles/remove':{removed:true,preferenceEventPublished:true}});
  assert.deepEqual(await h.client.apply(profile,gpu),{notificationPublished:true});
  assert.deepEqual(await h.client.apply(profile,''),{notificationPublished:false});
  assert.deepEqual(await h.client.remove(profile),{notificationPublished:true});
  assert.deepEqual(h.requests.map(x=>x.route),['profiles/save','preference/apply','profiles/save','preference/remove','profiles/remove']);
  assert.deepEqual(h.requests[1].body,{exePath:exe,selectedAdapterId:gpu});
  const bad=harness({'profiles/save':{saved:true},'preference/apply':{error:'Unavailable'}});
  await assert.rejects(()=>bad.client.apply(profile,gpu),e=>e.profileSaved===true&&/Unavailable/.test(e.message));
  const falseSave=harness({'profiles/save':{saved:false}});
  await assert.rejects(()=>falseSave.client.apply(profile,gpu),/Unverified saved/);
  assert.equal(falseSave.requests.length,1);
});
test('game profiles labels cover the same 28 locales and native action catalog entries',()=>{
 const codes=Object.keys(require('../launcher-locales.cjs'));
 assert.equal(codes.length,28);assert.deepEqual(Object.keys(localeRows).sort(),codes.sort());
 const keys=Object.keys(localeRows.en_US);
 for(const lang of codes){
   assert.deepEqual(Object.keys(localeRows[lang]),keys);
   for(const key of keys)assert.ok(localeRows[lang][key].length);
   const native=JSON.parse(fs.readFileSync(path.join(__dirname,'../www/assets/i18n',lang+'.json'),'utf8'));
   for(const key of ['common.apply','common.refresh','common.default','common.custom','common.add','common.remove','common.ok','common.cancel','common.notAvailable','common.somethingWentWrong','manage3dSettings.addProgram','manage3dSettings.restoreProgram.buttonText','manage3dSettings.programSettings','manage3dSettings.current','manage3dSettings.scan.gamesAndApps','manage3dSettings.scan.noProgramsFound'])
     assert.equal(typeof key.split('.').reduce((v,k)=>v?.[k],native),'string',lang+': '+key);
 }
});
test('packaging integrates real program route and has no profile-specific background scan',()=>{
  const pack=fs.readFileSync(path.join(__dirname,'../package-desktop-native-review.cjs'),'utf8'),ui=fs.readFileSync(path.join(__dirname,'../launcher-game-profiles.cjs'),'utf8');
  assert.match(pack,/mountGameProfiles\(\{app,ng,req,icons,t,prefModel,adapt,nativeTheme/);
  assert.match(pack,/selected===4&&profileTab===0/);
  assert.match(pack,/data\.nextLauncherGpu=gameProfileLocales/);
  assert.doesNotMatch(ui,/setInterval|requestAnimationFrame|MutationObserver|localStorage/);
  assert.match(ui,/adapt\(nativeTheme\.ɵcmp,Selector/);
});


test('Overlay manager semantics keep Windows-only UWP read-only and show actual GPU policy',async()=>{
 const os='C:\\Games\\WindowsOnly.exe',store='Microsoft.Game_abcd!App',named='C:\\Games\\Saved.exe';
 const h=harness({manager:{profiles:[{name:'Saved',exePath:named,selectedAdapterId:gpu}],windowsApps:[{name:'OS',exePath:os,windowsPreference:'GpuPreference=1;',registryValueKind:'String'},{name:'Store',exePath:store,windowsPreference:'GpuPreference=2;',registryValueKind:'String'}],adapters:[{adapterId:gpu,name:'GPU'}]},'preference/remove':{removed:true}});
 const r=await h.client.manager(),a=r.profiles.find(x=>x.exePath===os),b=r.profiles.find(x=>x.exePath===store),c=r.profiles.find(x=>x.exePath===named);
 assert.equal(a.currentAdapterId,'__windows_policy_1__');assert.equal(a.windowsOnly,true);
 assert.equal(b.readOnly,true);assert.equal(b.windowsPreferenceKind,'highPerformance');
 assert.equal(c.currentAdapterId,'');assert.equal(c.selectedAdapterId,gpu);
 await assert.rejects(()=>h.client.remove(b),/read-only/);
 await assert.rejects(()=>h.client.apply(a,'__windows_policy_1__'),/unavailable/);
 await h.client.remove(a);assert.equal(h.requests.at(-1).route,'preference/remove');
});
test('browse draft duplicate check is read-only and blocks case/slash aliases',async()=>{
 const h=harness({profiles:{profiles:[{name:'Existing',exePath:'C:/Games/RealGame.exe'}]}});
 await assert.rejects(()=>h.client.checkNew({exePath:exe,name:'Draft'}),/already exists/);
 assert.deepEqual(h.requests.map(r=>r.method),['GET']);
});
test('leaving view after save cannot send second preference write',async()=>{
 let resume,requests=[];const c=createClient(async(url,options)=>{requests.push(url);await new Promise(r=>resume=r);return {ok:true,json:async()=>({saved:true})}});
 const pending=c.apply({name:'Game',exePath:exe},gpu);await new Promise(r=>setImmediate(r));c.cancel();resume();
 await assert.rejects(()=>pending,e=>e.profileSaved===true&&/page was closed/.test(e.message));
 assert.equal(requests.length,1);
});