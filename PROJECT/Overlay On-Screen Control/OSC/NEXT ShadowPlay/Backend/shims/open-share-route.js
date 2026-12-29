'use strict';
// Open Share owns logical state, not native window visibility.
 const crypto = require('crypto');
 const fs = require('fs');
 const dataPaths = require('./data-paths');
function createOpenShare(monitor) {
 let opened=false;
 return {
  get:()=>opened,
  change(mode) {
   if (mode==='toggle') {
    if (monitor.hotkeyMonitor!==true) return false;
    opened=!opened;
   } else if (typeof mode==='boolean') opened=mode;
   else return false;
   return true;
  }
 };
}
function register(app) {
 const monitor=require('./osc-runtime-state');
 const revision=require('./hotkey-config-revision');
 const state=createOpenShare(monitor);
 const route='/Backend/v.1.0/OpenShare';
 let token='';
 try {
  // The same token file the container service forwards with; it sits in the
  // shared data folder, where the service can read it too.
  const file=dataPaths.sharedFile('OverlayControl.token');
  const trial=fs.readFileSync(file,'utf8').trim();
  if (/^[0-9a-f]{64}$/.test(trial)) token=trial;
 } catch (_) {}
 // Only the last real OpenShare state controls the presenter. Clients that
 // already have it may wait briefly for the opposite state; ordinary GETs
 // keep their existing plain-text reply and return immediately.
 const watchers=new Set();
 const text=()=>state.get()?'open':'closed';
 function flush() {
  for (const wake of Array.from(watchers)) wake();
 }
 app.get(route,function(req,res) {
  res.setHeader('Cache-Control','no-store');
  res.setHeader('X-SPN-OpenShare-Watch','1');
  const known=req.headers['x-spn-openshare-wait'];
  if (known!==text() || watchers.size>=16) return res.type('text/plain').send(text());
  let finished=false, timer;
  function cleanup() {
   if (finished) return false;
   finished=true;
   clearTimeout(timer);
   watchers.delete(wake);
   return true;
  }
  function wake() {
   if (cleanup()) res.type('text/plain').send(text());
  }
  watchers.add(wake);
  timer=setTimeout(wake,225);
  res.once('close',cleanup);
 });
 app.post(route,function(req,res) {
  res.setHeader('Cache-Control','no-store');
  const supplied=req.headers['x-spn-overlay-control'];
  if (!token || typeof supplied!=='string' || !/^[0-9a-f]{64}$/.test(supplied) ||
      !crypto.timingSafeEqual(Buffer.from(token),Buffer.from(supplied))) return res.sendStatus(403);
  if (req.headers['content-type']!=='application/json') return res.sendStatus(415);
  let bytes=0, body='', invalid=false;
  req.on('data',function(chunk) {
   bytes+=chunk.length;
   if (bytes>96) {invalid=true; return;}
   body+=chunk.toString('utf8');
  });
  req.on('end',function() {
   try {
    const data=JSON.parse(body);
    if (invalid || !data || ![1,2].includes(Object.keys(data).length) ||
        (typeof data.mode!=='boolean' && data.mode!=='toggle')) return res.sendStatus(400);
    if (Object.keys(data).length===2 && (data.mode!=='toggle'||typeof data.cursor!=='string')) return res.sendStatus(400);
    if (Object.keys(data).length===2 && (data.cursor!==revision.current()||monitor.hotkeyMonitor!==true)) return res.sendStatus(409);
    const before=state.get();
    if (!state.change(data.mode)) return res.sendStatus(409);
    if (state.get()!==before) flush();
    return res.json({ok:true,open:state.get()});
   } catch (_) { return res.sendStatus(400); }
  });
 });
}
module.exports={register,createOpenShare};

