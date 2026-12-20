'use strict';

// Preserve UI-facing response shapes without a state machine or engine calls.
module.exports = function registerDisabledRecord(app) {
  app.use(function (req, res, next) {
    const path = req.path.toLowerCase().replace(/\/+$/, '');
    const legacy = '/shadowplay/v.1.0/record/';
    if (req.method === 'GET' || req.method === 'HEAD') {
      if (path === legacy + 'enable') return res.json({status:false, available:false});
      if (path === legacy + 'running') return res.json({running:false, available:false});
    }
    if (/^(?:\/shadowplay\/v\.1\.0\/record\/(?:enable|running|start|stop|save)|\/dulukacapture\/v\.1\.0\/record(?:\/.*)?)$/.test(path)) {
      return res.status(410).json({type:'Error', code:-1, codeText:'RECORD_DISABLED'});
    }
    next();
  });
};