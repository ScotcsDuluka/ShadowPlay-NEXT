/* Persist only OBS notification selection preferences through revisioned OverlayData. */
(function(global){
'use strict';
if(global.__nextObsPreferences)return;
const keys=Object.freeze(['RECORD_STARTED','RECORD_STOPPED','RECORD_PAUSED','RECORD_RESUMED','INSTANT_REPLAY_STARTED','INSTANT_REPLAY_STOPPED','INSTANT_REPLAY_SAVED','BROADCAST_STARTED','BROADCAST_STOPPED']);
const defaults=()=>({enabled:true,events:Object.fromEntries(keys.map(k=>[k,true]))});
function normalize(input){
    const value=defaults();
    if(typeof input?.enabled==='boolean')value.enabled=input.enabled;
    for(const k of keys)if(typeof input?.events?.[k]==='boolean')value.events[k]=input.events[k];
    return value;
}
let prefs=defaults(),loaded=false,loadWork=null,sequence=Promise.resolve();
const listeners=new Set(),pending=new Map();
const snapshot=()=>normalize(prefs);
function publish(value){prefs=normalize(value);loaded=true;listeners.forEach(cb=>{try{cb(snapshot())}catch(_){}});}
async function read(){
    const res=await global.fetch('/api/overlay-data',{cache:'no-store'});
    if(!res.ok)throw Error('Preference store unavailable');
    const doc=await res.json();
    if(!Number.isSafeInteger(doc.revision)||!doc.values||typeof doc.values!=='object')throw Error('Invalid preference store');
    return doc;
}
function ensureLoaded(){
    if(loaded)return Promise.resolve(true);
    if(!loadWork)loadWork=read().then(doc=>{publish(doc.values.obsNotifications);return true},()=>false).finally(()=>loadWork=null);
    return loadWork;
}
async function write(change){
    for(let attempt=0;attempt<3;attempt++){
        const doc=await read(),value=normalize(doc.values.obsNotifications);
        if(change.key===null)value.enabled=change.enabled;else value.events[change.key]=change.enabled;
        const reply=await global.fetch('/api/overlay-data',{method:'PATCH',headers:{'Content-Type':'application/json'},body:JSON.stringify({expectedRevision:doc.revision,patch:{obsNotifications:value}})});
        if(reply.status===409)continue;
        if(!reply.ok)throw Error('Unable to save notification preferences');
        const saved=await reply.json();
        if(!saved.values||typeof saved.values.obsNotifications!=='object')throw Error('Invalid preference response');
        publish(saved.values.obsNotifications);return snapshot();
    }
    throw Error('Preference revision conflicted');
}
function set(key,enabled){
    if(key!==null&&!keys.includes(key)||typeof enabled!=='boolean')return Promise.reject(Error('Invalid preference'));
    const change={key,enabled};
    pending.set(key,change);
    const task=sequence.then(()=>write(change)).finally(()=>{if(pending.get(key)===change)pending.delete(key)});
    sequence=task.catch(()=>{});
    return task;
}
global.__nextObsPreferences=Object.freeze({keys,ensureLoaded,get:snapshot,isLoaded:()=>loaded,allows:key=>loaded&&(pending.get(null)?.enabled??prefs.enabled)&&(pending.get(key)?.enabled??prefs.events[key])===true,set,subscribe(cb){listeners.add(cb);if(loaded)cb(snapshot());return ()=>listeners.delete(cb)}});
ensureLoaded();
})(window);