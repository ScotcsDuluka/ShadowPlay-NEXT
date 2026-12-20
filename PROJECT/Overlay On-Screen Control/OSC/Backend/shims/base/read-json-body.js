'use strict';
function readBody(req, done) {
  let raw = '';
  req.on('data', function (c) { raw += c; if (raw.length > 256 * 1024) req.destroy(); });
  req.on('end', function () {
    try { done(raw ? JSON.parse(raw) : null); } catch (e) { done(null); }
  });
}
module.exports = readBody;
