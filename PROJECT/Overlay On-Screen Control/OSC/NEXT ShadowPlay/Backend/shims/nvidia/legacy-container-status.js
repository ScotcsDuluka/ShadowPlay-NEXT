'use strict';
const http = require('http');
function containerControlPort() {
  const port = Number(process.env.NV_CONTAINER_CONTROL_API_PORT);
  return Number.isInteger(port) && port > 0 && port <= 65535 ? port : 59012;
}

function containerTestStatus(callback) {
  const port = containerControlPort();
  const request = http.get({ hostname: '127.0.0.1', port: port, path: '/v1/status', timeout: 1500 }, function (response) {
    let raw = '';
    response.setEncoding('utf8');
    response.on('data', function (chunk) { raw += chunk; });
    response.on('end', function () {
      try {
        const status = JSON.parse(raw);
        if (response.statusCode !== 200 || typeof status.testMode !== 'boolean') {
          return callback(new Error('NvContainer returned an invalid test-mode status'));
        }
        if (process.env.NV_CONTAINER_TEST_MODE === '1' && status.testMode !== true) {
          return callback(new Error('NvContainer test-mode configuration does not match NvNode'));
        }
        callback(null, status);
      } catch (e) {
        callback(new Error('NvContainer returned invalid test-mode status'));
      }
    });
  });
  request.on('timeout', function () { request.destroy(new Error('NvContainer test-mode status timed out')); });
  request.on('error', callback);
}
module.exports = { containerControlPort, containerTestStatus };
