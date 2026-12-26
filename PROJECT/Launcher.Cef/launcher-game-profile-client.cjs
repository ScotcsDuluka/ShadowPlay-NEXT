'use strict';

// Shared NEXT Container contract; no browser-local profile state or direct registry access.
function createGameProfileClient(fetcher) {
  const prefix='/Duluka/v1/gpu/';
  const pathKey=v=>String(v||'').toLowerCase();
  const validExe=v=>typeof v==='string' && /^[a-z]:[\\/][^\0]+\.exe$/i.test(v) && v.length<=512;
  const fileName=v=>String(v||'').split(/[\\/]/).pop().replace(/\.exe$/i,'');
  async function call(route,body,timeout=20000){
    const controller=new AbortController();
    const timer=setTimeout(()=>controller.abort(),timeout);
    try {
      const headers={'X-NEXT-Game-Profile':'1'};
      const options={method:body===undefined?'GET':'POST',headers,cache:'no-store',signal:controller.signal};
      if(body!==undefined){headers['Content-Type']='application/json';options.body=JSON.stringify(body);}
      const response=await fetcher(prefix+route,options);
      const json=await response.json().catch(()=>null);
      if(!response.ok||!json||typeof json!=='object'||json.error)
        throw Error(json?.error||('HTTP '+response.status));
      return json;
    }finally{clearTimeout(timer)}
  }
  function requireFlag(data,flag){if(data[flag]!==true)throw Error('Unverified '+flag+' response');return data}
  function managerModel(data){
    if(!Array.isArray(data.profiles)||!Array.isArray(data.windowsApps)||!Array.isArray(data.adapters))
      throw Error('Invalid manager response');
    const profiles=new Map(),windows=new Map();
    for(const a of data.windowsApps)if(validExe(a?.exePath))windows.set(pathKey(a.exePath),a);
    for(const p of data.profiles)if(validExe(p?.exePath)){
      const w=windows.get(pathKey(p.exePath));
      profiles.set(pathKey(p.exePath),{...p,name:p.name||fileName(p.exePath),iconDataUri:p.iconDataUri||w?.iconDataUri||'',
        currentAdapterId:w?.selectedAdapterId||'',hasWindowsPreference:!!w,windowsOnly:false});
    }
    for(const [key,w] of windows)if(!profiles.has(key))profiles.set(key,{...w,name:w.name||fileName(w.exePath),
      currentAdapterId:w.selectedAdapterId||'',hasWindowsPreference:true,windowsOnly:true});
    const ids=new Set(),adapters=[];
    for(const a of data.adapters)if(typeof a?.adapterId==='string'&&a.adapterId&&typeof a.name==='string'&&a.name&&!ids.has(pathKey(a.adapterId))){
      ids.add(pathKey(a.adapterId));adapters.push(a);
    }
    return {profiles:[...profiles.values()].sort((a,b)=>String(a.name).localeCompare(String(b.name))),adapters};
  }
  async function manager(){return managerModel(await call('manager'))}
  async function running(){
    const data=await call('running-games');
    if(!Array.isArray(data.games))throw Error('Invalid running-games response');
    return data.games.filter(g=>validExe(g?.exePath)).map(g=>({...g,name:g.name||fileName(g.exePath)}));
  }
  async function pick(){
    const r=await call('file-picker/executable',undefined,125000);
    if(r.cancelled===true)return null;
    if(r.cancelled!==false||!validExe(r.exePath))throw Error('Invalid executable picker response');
    return {exePath:r.exePath,name:fileName(r.exePath)};
  }
  async function save(profile,adapterId){
    if(!validExe(profile?.exePath))throw Error('Invalid executable path');
    return requireFlag(await call('profiles/save',{exePath:profile.exePath,name:String(profile.name||fileName(profile.exePath)).slice(0,128),selectedAdapterId:adapterId||''}),'saved');
  }
  async function addRunning(game){
    if(!validExe(game?.exePath))throw Error('Invalid executable path');
    return requireFlag(await call('profiles/add',{exePath:game.exePath}),'added');
  }
  async function apply(profile,adapterId){
    await save(profile,adapterId);
    try {
      const data=adapterId?requireFlag(await call('preference/apply',{exePath:profile.exePath,selectedAdapterId:adapterId}),'applied'):
        requireFlag(await call('preference/remove',{exePath:profile.exePath}),'removed');
      return {notificationPublished:data.preferenceEventPublished===true};
    }catch(e){e.profileSaved=true;throw e}
  }
  async function remove(profile){
    if(!validExe(profile?.exePath))throw Error('Invalid executable path');
    const data=requireFlag(await call('profiles/remove',{exePath:profile.exePath}),'removed');
    return {notificationPublished:data.preferenceEventPublished===true};
  }
  return {manager,running,pick,save,addRunning,apply,remove,pathKey};
}
module.exports=createGameProfileClient;
