/* Native Keyboard Shortcuts lifecycle: real Backend lease, no keyboard capture or actions here. */
(function(global){
'use strict';
if(global.__nextHotkeyMonitor || typeof global.cefQuery!=='function')return;
const query=global.cefQuery;
const leaseId=global.crypto?.randomUUID?.()||('hotkey-'+Date.now().toString(36)+'-'+Math.random().toString(36).slice(2));
let timer=null,active=false,epoch=0,sequence=0;
const url='/__crimson/ShareServer/SetHotkeyMonitoring';
function send(enable){return global.fetch?.(url,{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify({enable,leaseId,leaseSeq:++sequence}),keepalive:true}).catch(()=>{});}
function stop(release){epoch++;const was=active;active=false;if(timer!==null){global.clearInterval(timer);timer=null;}if(release&&was)send(true);}
function start(){if(active)return;active=true;timer=global.setInterval(()=>{if(!active)return;if(global.document&&!global.document.querySelector('igo-shortcuts')){stop(true);return;}send(false);},4000);}
global.cefQuery=function(opts){let command;try{command=JSON.parse(opts.request);}catch(e){return query(opts);}
 if(command.command!=='QUERY_IPC_EXTENSION_MESSAGE'||command.module!=='ShareServer')return query(opts);
 if(!['SetHotkeyMonitoring','SetHotkeyShortcut','ResetHotkeysToDefault'].includes(command.method))return query(opts);
 const payload={...(command.payload||{}),leaseId};command.payload=payload;
 if(command.method!=='SetHotkeyMonitoring'){payload.editSeq=++sequence;return query({...opts,request:JSON.stringify(command)});}
 payload.leaseSeq=++sequence;
 if(payload.enable===true){stop(false);return query({...opts,request:JSON.stringify(command)});}
 if(payload.enable!==false)return query({...opts,request:JSON.stringify(command)});
 const token=++epoch;
 return query({...opts,request:JSON.stringify(command),onSuccess:raw=>{try{const data=JSON.parse(raw);if(token===epoch&&data?._return_internal===0)start();}catch(e){}opts.onSuccess?.(raw);}});
};
global.addEventListener?.('pagehide',()=>stop(true));
global.addEventListener?.('beforeunload',()=>stop(true));
global.__nextHotkeyMonitor=Object.freeze({release:()=>stop(true)});
})(typeof window!=='undefined'?window:globalThis);
