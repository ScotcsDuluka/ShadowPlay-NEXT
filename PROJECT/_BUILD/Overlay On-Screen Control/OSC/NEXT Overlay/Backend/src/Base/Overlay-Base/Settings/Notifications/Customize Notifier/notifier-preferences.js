/* Native Notifier appearance preferences: revisioned, narrowly scoped DataOverlay. */
(function(global){
'use strict';
if(global.__nextNotifierPreferences)return;
const colorKeys=Object.freeze(['primary','secondary','normal','on','off','text']);
const defaults=()=>({slots:3,animation:'slide',colors:Object.fromEntries(colorKeys.map(k=>[k,null]))});
const validColor=v=>v===null||typeof v==='string'&&/^#[0-9a-fA-F]{6}$/.test(v);
const canonicalColor=v=>v===null?null:v.toUpperCase();
function normalize(value){
    const out=defaults();
    if(Number.isInteger(value?.slots)&&value.slots>=1&&value.slots<=3)out.slots=value.slots;
    if(value?.animation==='slide'||value?.animation==='switch')out.animation=value.animation;
    for(const k of colorKeys)if(validColor(value?.colors?.[k]))out.colors[k]=canonicalColor(value.colors[k]);
    return out;
}
function validatePatch(patch){
    if(!patch||typeof patch!=='object'||Array.isArray(patch)||Object.keys(patch).some(k=>!['slots','animation','colors'].includes(k)))throw Error('Invalid Notifier setting');
    const out={};
    if(Object.hasOwn(patch,'slots')){
        if(!Number.isInteger(patch.slots)||patch.slots<1||patch.slots>3)throw Error('Choose 1-3 slots');
        out.slots=patch.slots;
    }
    if(Object.hasOwn(patch,'animation')){
        if(!['slide','switch'].includes(patch.animation))throw Error('Invalid update animation');
        out.animation=patch.animation;
    }
    if(Object.hasOwn(patch,'colors')){
        if(!patch.colors||typeof patch.colors!=='object'||Array.isArray(patch.colors))throw Error('Invalid Notifier colors');
        out.colors={};
        for(const [k,v] of Object.entries(patch.colors)){
            if(!colorKeys.includes(k)||!validColor(v))throw Error('Use a 6-digit hex color or Native default');
            out.colors[k]=canonicalColor(v);
        }
    }
    return out;
}
let prefs=defaults(),loaded=false,loadWork=null,sequence=Promise.resolve();
const listeners=new Set();
const get=()=>normalize(prefs);
function publish(value){prefs=normalize(value);loaded=true;for(const fn of listeners){try{fn(get())}catch(_){}}}
async function read(){
    const res=await global.fetch('/api/overlay-data',{cache:'no-store'});
    if(!res.ok)throw Error('Notifier preferences unavailable');
    const doc=await res.json();
    if(!Number.isSafeInteger(doc.revision)||!doc.values||typeof doc.values!=='object')throw Error('Invalid preference store');
    return doc;
}
function ensureLoaded(){
    if(loaded)return Promise.resolve(true);
    if(!loadWork)loadWork=read().then(doc=>{publish(doc.values.notifierAppearance);return true},()=>false).finally(()=>loadWork=null);
    return loadWork;
}
async function write(patch){
    for(let attempt=0;attempt<3;attempt++){
        const doc=await read(),value=normalize(doc.values.notifierAppearance);
        const next={...value,...patch,colors:{...value.colors,...patch.colors}};
        const res=await global.fetch('/api/overlay-data',{method:'PATCH',headers:{'Content-Type':'application/json'},body:JSON.stringify({expectedRevision:doc.revision,patch:{notifierAppearance:next}})});
        if(res.status===409)continue;
        if(!res.ok)throw Error('Unable to save Notifier preferences');
        const saved=await res.json();
        if(!saved.values?.notifierAppearance||!Number.isSafeInteger(saved.revision))throw Error('Invalid preference response');
        publish(saved.values.notifierAppearance);return get();
    }
    throw Error('Preference changed; try saving again');
}
function set(patch){
    let safe;try{safe=validatePatch(patch)}catch(err){return Promise.reject(err)}
    const task=sequence.then(()=>write(safe));sequence=task.catch(()=>{});return task;
}
global.__nextNotifierPreferences=Object.freeze({defaults,get,ensureLoaded,isLoaded:()=>loaded,set,subscribe(fn){listeners.add(fn);if(loaded)fn(get());return()=>listeners.delete(fn)}});
ensureLoaded();
})(window);