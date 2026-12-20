'use strict';
const state = require('./osc-runtime-state');
const revision = require('./hotkey-config-revision');
const store = require('./capture-quality-store');
const defaults = require('./data-floor').HOTKEY_DEFAULTS;
const allowed = new Set([
 'openshare','ptt','fps','screenshot','recordsave','recordtoggle',
 'broadcasttoggle','broadcastpausetoggle','cameratoggle','mictoggle','dvrtoggle',
 'instantreplaytoggle','commentstoggle','overlayaswitch','overlaybswitch','overlaycswitch',
 'modsui','modstoggle','modspreset1','modspreset2','modspreset3','nvcameraui','octooluitoggle','overlayfocus'
]);
module.exports = function registerHotkeyConfig(app) {
 app.get('/Backend/v.1.0/HotkeyConfig', function (req, res) {
  res.setHeader('Cache-Control','no-store');
  const after=req.query && req.query.after;
  if (after!==undefined && (typeof after!=='string' || !/^[a-f0-9]{16}-[0-9]{1,15}$/.test(after)))
   return res.sendStatus(400);
  function sendSnapshot() {
  try {
   const raw=store.loadSettings({}).hotkeys || {};
   if (typeof raw !== 'object' || Array.isArray(raw)) return res.status(503).json({ok:false});
   const hotkeys=Object.create(null);
   for (const k of allowed) {
    const override=Object.keys(raw).find(function(key){return key.toLowerCase()===k;});
    const keys=override===undefined ? defaults[k] : raw[override];
    if (keys===undefined) continue;
    if (!Array.isArray(keys) || keys.length>6 || keys.some(function(x){return !Number.isInteger(x)||x<0||x>255;})) {
     // Invalid custom bindings stay disabled, never quietly restore a default.
     hotkeys[k]=[];
    } else hotkeys[k]=keys;
   }
   res.json({cursor:revision.current(),enabled:state.hotkeyMonitor===true,generation:state.hotkeyMonitorGeneration||0,hotkeys:hotkeys});
  } catch (_) { res.status(503).json({ok:false}); }
  }
  if (!after || after!==revision.current()) return sendSnapshot();
  if (revision.waiters.size>=16) return res.sendStatus(503);
  let timer;
  function clean(){clearTimeout(timer);revision.waiters.delete(wake);}
  function wake(){clean();if(!res.finished)sendSnapshot();}
  revision.waiters.add(wake);
  res.once('close',clean);
  timer=setTimeout(function(){clean();if(!res.finished)res.status(204).end();},3000);
 });
};

