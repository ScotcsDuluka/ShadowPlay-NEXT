'use strict';
const fs=require('fs'),crypto=require('crypto');
const revision=require('./hotkey-config-revision');
const monitor=require('./osc-runtime-state');
const dataPaths=require('./data-paths');
// Hotkey fire keeps the legacy helper contract: POST /?hk=<Name> only.
// The action name is mandatory, and GET is never registered, so a plain GET /
// (for example when the static page is missing) cannot fire a default action.
function fireRoute(current) {
 return function(req,res) {
  const m=(req.url||'').match(/^\/\?hk=([A-Za-z0-9_]+)(?:&cursor=([a-f0-9]{16}-[0-9]{1,15}))?$/);
  if (!m) {res.writeHead(400,{'Content-Type':'text/plain'});return res.end('missing hk');}
  const name=m[1];
  const authenticated=!!m[2];
  if(authenticated){let token='';try{token=fs.readFileSync(dataPaths.sharedFile('OverlayControl.token'),'utf8').trim()}catch(_){}
   const supplied=req.headers['x-spn-overlay-control'];
   if(!/^[0-9a-f]{64}$/.test(token)||typeof supplied!=='string'||!/^[0-9a-f]{64}$/.test(supplied)||!crypto.timingSafeEqual(Buffer.from(token),Buffer.from(supplied)))return res.sendStatus(403);
   if(m[2]!==revision.current()||monitor.hotkeyMonitor!==true)return res.sendStatus(409);
  }
  const fire=current();
  if (typeof fire==='function') {
   Promise.resolve().then(function(){return fire(name);}).then(function(ok){
    res.writeHead(ok===true?(authenticated?202:200):503,{'Content-Type':'text/plain'});
    res.end(ok===true?'fired '+name:'hotkey callback is not ready');
   }).catch(function(){
    res.writeHead(503,{'Content-Type':'text/plain'});
    res.end('hotkey callback is unavailable');
   });
  } else {
   res.writeHead(503,{'Content-Type':'text/plain'});
   res.end('fire not ready');
  }
 };
}
function register(app) {
 app.post('/',fireRoute(function(){return typeof global.__nvFire==='function'?global.__nvFire:undefined;}));
}
module.exports={register,fireRoute};
