'use strict';

// Uses the existing Launcher same-origin allowlist and Container profile manager.
// No Windows registry writes or local profile persistence in the UI itself.
function createGameProfileClient(fetcher) {
  const prefix='/Duluka/v1/gpu/';
  const pathKey=v=>String(v||'').trim().replace(/\//g,'\\').toLowerCase();
  const validExe=v=>typeof v==='string'&&/^[a-z]:[\\/][^\0]+\.exe$/i.test(v)&&v.length<=512;
  const validPackage=v=>typeof v==='string'&&v.length<=512&&/^[A-Za-z0-9][A-Za-z0-9._-]*_[A-Za-z0-9]+![A-Za-z0-9][A-Za-z0-9._-]*$/.test(v);
  const fileName=v=>String(v||'').split(/[\\/]/).pop().replace(/\.exe$/i,'').slice(0,128);
  const safeIcon=v=>typeof v==='string'&&v.length<=1024*1024&&/^data:image\/(?:png|jpeg);base64,[A-Za-z0-9+/=]+$/.test(v);
  const controllers=new Set();let generation=0;
  function cancel(){generation++;for(const c of controllers)c.abort();controllers.clear()}
  async function call(route,body,timeout=20000){
    const controller=new AbortController();controllers.add(controller);
    const timer=setTimeout(()=>controller.abort(),timeout);
    try {
      const headers={'X-NEXT-Game-Profile':'1'};
      const options={method:body===undefined?'GET':'POST',headers,cache:'no-store',signal:controller.signal};
      if(body!==undefined){headers['Content-Type']='application/json';options.body=JSON.stringify(body)}
      const response=await fetcher(prefix+route,options);
      const json=await response.json().catch(()=>null);
      if(!response.ok||!json||typeof json!=='object'||json.error)throw Error(json?.error||('HTTP '+response.status));
      return json;
    }finally{clearTimeout(timer);controllers.delete(controller)}
  }
  function requireFlag(data,flag){if(data[flag]!==true)throw Error('Unverified '+flag+' response');return data}
  function managerModel(data){
    if(!Array.isArray(data.profiles)||!Array.isArray(data.windowsApps)||!Array.isArray(data.adapters))throw Error('Invalid manager response');
    const ids=new Set(),adapters=[];
    for(const a of data.adapters)if(typeof a?.adapterId==='string'&&a.adapterId&&typeof a.name==='string'&&a.name&&!ids.has(pathKey(a.adapterId))){ids.add(pathKey(a.adapterId));adapters.push(a)}
    const findGpu=id=>adapters.find(a=>pathKey(a.adapterId)===pathKey(id));
    function actual(w){
      const parts=new Map(String(w.windowsPreference||'').split(';').filter(s=>s.includes('=')).map(s=>{const i=s.indexOf('=');return [s.slice(0,i).trim().toLowerCase(),s.slice(i+1).trim()]}));
      if(parts.get('specificadapter')){const gpu=findGpu(w.selectedAdapterId);return gpu?{id:gpu.adapterId,kind:'specific'}:{id:'__windows_unavailable_specific__',kind:'unknown'}}
      if(parts.has('gpupreference')){
        const mode=parts.get('gpupreference');
        return mode==='0'?{id:'',kind:'default'}:mode==='1'?{id:'__windows_policy_1__',kind:'powerSaving'}:mode==='2'?{id:'__windows_policy_2__',kind:'highPerformance'}:{id:'__windows_unknown_policy__',kind:'unknown'};
      }
      const gpu=findGpu(w.selectedAdapterId);
      return gpu?{id:gpu.adapterId,kind:'specific'}:w.selectedAdapterId||w.windowsPreference?{id:'__windows_unknown_policy__',kind:'unknown'}:{id:'',kind:'default'};
    }
    const rows=new Map();
    for(const p of data.profiles)if(validExe(p?.exePath)&&!rows.has(pathKey(p.exePath)))rows.set(pathKey(p.exePath),{...p,name:p.name||fileName(p.exePath),iconDataUri:safeIcon(p.iconDataUri)?p.iconDataUri:'',nextExePath:p.exePath,selectedAdapterId:p.selectedAdapterId||'',currentAdapterId:'',windowsPreferenceKind:'default',hasWindowsPreference:false,windowsOnly:false,readOnly:false});
    for(const w of data.windowsApps){
      if(!validExe(w?.exePath)&&!validPackage(w?.exePath))continue;
      const key=pathKey(w.exePath),prior=rows.get(key),packaged=validPackage(w.exePath),mode=actual(w);
      const conflict=!!prior&&((prior.windowsExePath&&prior.windowsExePath.toLowerCase()!==w.exePath.toLowerCase())||(prior.nextExePath&&prior.nextExePath.toLowerCase()!==w.exePath.toLowerCase()));
      const readOnly=packaged||conflict||prior?.readOnly===true||(w.registryValueKind!==undefined&&w.registryValueKind!=='String');
      rows.set(key,{...prior,...(prior?{}:w),exePath:w.exePath,name:prior?.name||w.name||fileName(w.exePath),windowsExePath:w.exePath,iconDataUri:safeIcon(w.iconDataUri)?w.iconDataUri:prior?.iconDataUri||'',selectedAdapterId:mode.id,currentAdapterId:mode.id,windowsPreferenceKind:mode.kind,hasWindowsPreference:true,windowsOnly:prior?prior.windowsOnly:true,readOnly});
    }
    return {profiles:[...rows.values()].sort((a,b)=>Number(a.readOnly)-Number(b.readOnly)||String(a.name).localeCompare(String(b.name))||pathKey(a.exePath).localeCompare(pathKey(b.exePath))),adapters};
  }
  async function manager(){return managerModel(await call('manager'))}
  async function running(){
    const data=await call('running-games');
    if(!Array.isArray(data.games))throw Error('Invalid running-games response');
    const seen=new Set();
    return data.games.filter(g=>validExe(g?.exePath)&&!seen.has(pathKey(g.exePath))&&seen.add(pathKey(g.exePath))).map(g=>({...g,name:g.name||fileName(g.exePath),iconDataUri:safeIcon(g.iconDataUri)?g.iconDataUri:''})).sort((a,b)=>String(a.name).localeCompare(String(b.name)));
  }
  async function pick(){
    const r=await call('file-picker/executable',undefined,125000);
    if(r.cancelled===true)return null;
    if(r.cancelled!==false||!validExe(r.exePath))throw Error('Invalid executable picker response');
    return {exePath:r.exePath,name:fileName(r.exePath),iconDataUri:safeIcon(r.iconDataUri)?r.iconDataUri:''};
  }
  function writable(profile){if(!validExe(profile?.exePath)||profile.readOnly)throw Error('Program is read-only or invalid')}
  async function checkNew(profile){
    writable(profile);const result=await call('profiles');
    if(!Array.isArray(result.profiles))throw Error('Invalid profiles response');
    if(result.profiles.some(p=>pathKey(p.exePath)===pathKey(profile.exePath)))throw Error('Program already exists. Return to the list and select it.');
  }
  async function save(profile,adapterId){
    writable(profile);
    const name=String(profile.name||'').trim();if(!name||name.length>128)throw Error('Invalid profile name');
    if(String(adapterId||'').startsWith('__windows_'))throw Error('This Windows mode is unavailable through the Launcher bridge');
    return requireFlag(await call('profiles/save',{exePath:profile.exePath,name,selectedAdapterId:adapterId||''}),'saved');
  }
  async function addRunning(game){writable(game);return requireFlag(await call('profiles/add',{exePath:game.exePath}),'added')}
  async function apply(profile,adapterId){
    const token=generation;await save(profile,adapterId);
    try{
      if(token!==generation)throw Error('Profile saved; page was closed');
      const data=adapterId?requireFlag(await call('preference/apply',{exePath:profile.exePath,selectedAdapterId:adapterId}),'applied'):requireFlag(await call('preference/remove',{exePath:profile.exePath}),'removed');
      return {notificationPublished:data.preferenceEventPublished===true};
    }catch(e){e.profileSaved=true;throw e}
  }
  async function remove(profile){
    writable(profile);
    const data=requireFlag(await call(profile.windowsOnly?'preference/remove':'profiles/remove',{exePath:profile.exePath}),'removed');
    return {notificationPublished:data.preferenceEventPublished===true};
  }
  return {manager,running,pick,save,addRunning,apply,remove,checkNew,pathKey,cancel};
}
module.exports=createGameProfileClient;
