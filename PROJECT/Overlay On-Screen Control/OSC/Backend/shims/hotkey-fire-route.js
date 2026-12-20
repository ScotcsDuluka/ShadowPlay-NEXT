'use strict';
// Hotkey fire keeps the legacy helper contract: POST /?hk=<Name> only.
// The action name is mandatory, and GET is never registered, so a plain GET /
// (for example when the static page is missing) cannot fire a default action.
function fireRoute(current) {
 return function(req,res) {
  const m=(req.url||'').match(/^\/\?hk=([A-Za-z0-9_]+)$/);
  if (!m) {res.writeHead(400,{'Content-Type':'text/plain'});return res.end('missing hk');}
  const name=m[1];
  const fire=current();
  if (typeof fire==='function') {
   Promise.resolve().then(function(){return fire(name);}).then(function(ok){
    res.writeHead(ok===true?200:503,{'Content-Type':'text/plain'});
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
