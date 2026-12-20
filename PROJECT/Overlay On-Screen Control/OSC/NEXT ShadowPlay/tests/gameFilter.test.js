'use strict';
const assert = require('assert');
const http = require('http');
const path = require('path');
const fs = require('fs');
const settingsPath = path.join(require('os').tmpdir(), 'duluka-filter-settings-' + process.pid + '.json');
const { spawn } = require('child_process');
const express = require('express');
const mount = require('../../Backend/shims/game-filter-route');
const { AnselClient } = require('../../Backend/shims/ansel-client');

async function main() {
  const executable = path.resolve(__dirname, '../../../NVIDIA Adapter/Ansel Adapter/ReShade Ansel/tests/bin/x64/Release/Ansel Session Tests.exe');
  const child = spawn(executable, ['--serve'], { windowsHide: true, stdio: ['ignore','pipe','pipe'] });
  let server, route;
  try {
    const pid = await new Promise((resolve, reject) => {
      const timer = setTimeout(() => reject(new Error('Native test pipe did not start')), 5000);
      child.once('error', reject);
      child.once('exit', code => reject(new Error('Native test process exited: ' + code)));
      child.stdout.on('data', data => {
        const match = String(data).match(/READY (\d+)/);
        if (match) { clearTimeout(timer); resolve(Number(match[1])); }
      });
    });
    const client = new AnselClient({ list: async () => ['NVIDIAAnsel.' + pid + '.1'] });
    let exchanges = 0;
    const exchange = client.exchange.bind(client);
    client.exchange = (...args) => { exchanges++; return exchange(...args); };
    const discovered = await new AnselClient().state(pid);
    assert.strictEqual(discovered.state.pid, pid, 'Windows named-pipe runtime discovery failed');
    const events = [];
    const app = express();
    route = mount(app, { emit: (channel, data) => events.push({ channel, data }) }, { client, poll: false, settingsPath });
    app.use((req, res) => res.status(404).json({ unhandled: true }));
    server = await new Promise(resolve => { const instance = app.listen(0, '127.0.0.1', () => resolve(instance)); });
    function call(method, endpoint, body, headers) {
      return new Promise((resolve, reject) => {
        const payload = body === undefined ? undefined : JSON.stringify(body);
        const req = http.request({ hostname:'127.0.0.1', port:server.address().port, method,
          path:endpoint, headers:Object.assign(payload ? {'Content-Type':'application/json','Content-Length':Buffer.byteLength(payload)} : {}, headers || {}) }, res => {
          let raw = ''; res.on('data', c => raw += c); res.on('end', () => resolve({status:res.statusCode, body:JSON.parse(raw)}));
        });
        req.on('error', reject); req.end(payload);
      });
    }
    const base = '/NvCamera/v.1.0';
    let focusResult = await call('POST', '/Duluka/v.1.0/GameFilter/Focus', {pid:123,executable:'explorer',title:'Desktop'});
    assert.strictEqual(focusResult.body.message,'Desktop: explorer');
    assert(events.some(e => e.channel === '/Duluka/v1/OverlayGameEntry' && e.data.pid === 123));
    focusResult = await call('POST', '/Duluka/v.1.0/GameFilter/Focus', {pid:'bad'});
    assert.strictEqual(focusResult.status,400);
    let result = await call('POST', base + '/GetAvailable', {});
    assert.strictEqual(result.body.available, true);
    assert(events.some(e => e.channel === base + '/Notifications' && e.data.type === 'available' && e.data.features.includes('mods')));
    const beforeOpenProbes = exchanges;
    await call('POST', base + '/GetAvailable', {});
    await call('POST', base + '/Capture/Control', {capture:true});
    assert.strictEqual(exchanges,beforeOpenProbes,
      'opening the editor enumerated the full catalog more than once');
    const beforeProbes = exchanges;
    await Promise.all(Array.from({length: 12}, () => call('GET', '/Duluka/v.1.0/GameFilter/State')));
    await route.poll();
    assert.strictEqual(exchanges, beforeProbes, 'availability probes or idle polling enumerated the native catalog');
    await call('GET', '/Duluka/v.1.0/GameFilter/State?refresh=1');
    assert.strictEqual(exchanges, beforeProbes + 1, 'explicit refresh must read the live runtime');
    await call('POST', base + '/Capture/Control', {capture:false});
    const configUrl = '/Duluka/v.1.0/GameFilter/Settings';
    const enabledConfig = {mode:'reshade',allowConnection:true,connectionManager:true};
    for (const config of [Object.assign({},enabledConfig,{allowConnection:false}),Object.assign({},enabledConfig,{connectionManager:false}),Object.assign({},enabledConfig,{mode:'nvidia'})]) {
      result = await call('POST', configUrl, config);
      assert.strictEqual(result.body.bridgeEnabled,false);
      const beforeDisabled = exchanges;
      result = await call('GET', '/Duluka/v.1.0/GameFilter/State');
      assert.strictEqual(result.body.code,'BRIDGE_DISABLED');
      result = await call('POST',base+'/Filter',{type:'test/filter-a',stackIdx:0});
      assert.strictEqual(result.status,503);
      await route.poll();
      assert.strictEqual(exchanges,beforeDisabled,'disabled connection still touched the native runtime');
      assert.deepStrictEqual(JSON.parse(fs.readFileSync(settingsPath,'utf8')),config);
    }
    result = await call('POST',configUrl,{mode:'invalid',allowConnection:true,connectionManager:true});
    assert.strictEqual(result.status,400);
    await call('POST',configUrl,enabledConfig);
    result = await call('POST', base + '/GetFilters', {});
    assert.deepStrictEqual(result.body.filters.map(f => f.id), ['test/filter-a','test/filter-b']);
    assert(events.some(e => e.data.type === 'filters' && e.data.filters.length === 2));
    result = await call('POST', base + '/Filter', { type:'test/filter-a', stackIdx:0 });
    assert.strictEqual(result.status, 200);
    result = await call('POST', base + '/Filter', { type:'test/filter-b', stackIdx:1 });
    assert.strictEqual(result.status, 200, 'second filter was rejected: ' + JSON.stringify(result.body));
    result = await call('GET', '/Duluka/v.1.0/GameFilter/State');
    assert.deepStrictEqual(result.body.stack,['test/filter-a','test/filter-b'],
      'two filters were not preserved in one preset stack');
    result = await call('POST', base + '/Filter/Remove', { stackIdx:1 });
    assert.strictEqual(result.status, 200, 'second filter removal was rejected');
    result = await call('GET', '/Duluka/v.1.0/GameFilter/State');
    assert.deepStrictEqual(result.body.stack,['test/filter-a'],
      'removing the second filter damaged the first');
    result = await call('POST', '/NvCamera/v.1.1/Filter/' + encodeURIComponent('test/filter-a') + '/Attribute',
      {controlId:'Strength',value:[0.8],stackIdx:0});
    assert.strictEqual(result.status, 200);
    result = await call('POST', base + '/Filter/GetInfo', {stackIdx:0});
    assert.strictEqual(result.body.controls[0].currentValue[0], 0.8000000000000000);
    const beforePanelReads = exchanges;
    await Promise.all(Array.from({length: 6}, () => call('POST', base + '/Filter/GetInfo', {stackIdx:0})));
    await call('POST', base + '/GetFilters', {});
    assert.strictEqual(exchanges, beforePanelReads, 'panel reads queued redundant native snapshots after a verified write');
    assert(events.some(e => e.data.type === 'currentFilter' && e.data.controls[0] && e.data.controls[0].currentValue[0] === 0.8));
    result = await call('POST', base + '/Filter/' + encodeURIComponent('test/filter-a') + '/Attribute',
      {controlId:'Strength',value:[2],stackIdx:0});
    assert.strictEqual(result.status, 400);
    assert.strictEqual(result.body.codeText, 'OUT_OF_RANGE');
    result = await call('POST', base + '/Filter/GetInfo', {stackIdx:0});
    assert.strictEqual(result.body.controls[0].currentValue[0], 0.8, 'rejected write changed effect value');
    result = await call('POST', base + '/EnableMods', {globalEnable:false});
    assert.strictEqual(result.status, 200);
    result = await call('GET', '/Duluka/v.1.0/GameFilter/State');
    assert.strictEqual(result.body.filters[0].enabled, false);
    result = await call('POST', base + '/EnableMods', {globalEnable:true});
    assert.strictEqual(result.status, 200);
    result = await call('POST', base + '/Capture/Control', {capture:true});
    assert.strictEqual(result.status, 200);
    assert(events.some(e => e.data.type === 'captureControlChange' && e.data.capture === 1));
    result = await call('GET', base + '/GetProcessInfo');
    assert.strictEqual(result.body.procId, pid);
    assert.strictEqual(result.body.procPath, 'test-only-fake-runtime.exe');
    result = await call('GET', base + '/ReshadeSupported'); assert.strictEqual(result.body.reshadeSupported, true);
    result = await call('GET', base + '/SetMultipleFilterAPISupport'); assert.strictEqual(result.body.isSetMultipleFilterAPISupported, true);
    result = await call('POST', base + '/Filter/setMultipleFiltersAndAttributes', {filters:[
      {id:'test/filter-b',stackIdx:0,controls:[]},
      {id:'test/filter-a',stackIdx:1,controls:[{id:'Strength',value:[0.3]}]}
    ]});
    assert.strictEqual(result.status, 200);
    result = await call('GET', '/Duluka/v.1.0/GameFilter/State');
    assert.deepStrictEqual(result.body.stack, ['test/filter-b','test/filter-a']);
    assert(events.some(e => e.data.type === 'multipleSetFilterAndAttributes' && e.data.status === 1), 'OSC preset completion notification is missing');
    assert.strictEqual(result.body.filters[0].controls[0].currentValue[0], 0.3);
    const staleTarget = await client.state();
    await client.exchange(staleTarget.name, {op:'testReload'});
    await assert.rejects(client.command(staleTarget,'clear',{}), error => error.status === 409 && error.code === 'STALE_SESSION');
    await assert.rejects(client.exchange(staleTarget.name, {op:'clear',deadline:1}), error => error.code === 'EXPIRED_COMMAND');
    await client.exchange(staleTarget.name, {op:'testEnablePresets'});
    result = await call('GET', '/Duluka/v.1.0/GameFilter/State?refresh=1');
    assert.strictEqual(result.body.preset.supported,true,'ReShade preset mode was not exposed by the backend');
    await call('POST', base + '/Capture/Control', {capture:true});
    result = await call('POST', '/Duluka/v.1.0/GameFilter/Preset/Select', {slot:9});
    assert.strictEqual(result.status,400,'invalid INI slot was accepted');
    result = await call('POST', '/Duluka/v.1.0/GameFilter/Preset/Select', {slot:2});
    assert.strictEqual(result.status,200,'selecting game-local INI preset 2 failed');
    assert.strictEqual(result.body.preset.activeSlot,2,'preset selection was not read back from the runtime');
    assert.strictEqual(result.body.connected,true,'successful preset response did not certify a responding native runtime');
    assert.strictEqual(result.body.applied,true,'successful preset response did not certify native application');
    result = await call('POST', '/Duluka/v.1.0/GameFilter/Preset/Save', {});
    assert.strictEqual(result.status,200,'ReShade INI preset save failed');
    result = await call('POST', '/Duluka/v.1.0/GameFilter/Preset/Toggle', {enabled:false});
    assert.strictEqual(result.status,200,'preset Off toggle failed');
    assert.strictEqual(result.body.state.enabled,false,'preset Off left the effects globally enabled');
    assert(result.body.state.stack.length > 0,'preset Off erased enabled effect techniques: '+JSON.stringify(result.body.state));
    result = await call('POST', '/Duluka/v.1.0/GameFilter/Preset/Select', {slot:2});
    assert.strictEqual(result.status,200,'reselecting active INI preset failed');
    assert.strictEqual(result.body.state.enabled,true,'reselecting an INI preset did not restore effects');
    result = await call('POST', base + '/EnableMods', {globalEnable:false});
    assert.strictEqual(result.status,200,'legacy global toggle failed in ReShade preset mode');
    assert.strictEqual(result.body.enabled,false,'legacy global toggle did not disable ReShade effects');
    const offState = await call('GET', '/Duluka/v.1.0/GameFilter/State');
    assert(offState.body.stack.length > 0,
      'legacy enable/disable operation erased the INI preset technique stack');
    result = await call('POST', base + '/EnableMods', {globalEnable:true});
    assert.strictEqual(result.status,200,'legacy global toggle failed to restore ReShade effects');
    result = await call('POST', '/Duluka/v.1.0/GameFilter/Preset/Select', {slot:1});
    assert.strictEqual(result.status,200,'switching back to INI preset 1 failed');
    // A direct ReShade/native edit bypasses the Node route. Refreshing the
    // editor must read that external stack and clear every removed pane.
    const externalTarget = await client.state();
    await client.command(externalTarget, 'clear', {});
    result = await call('GET', '/Duluka/v.1.0/GameFilter/State?refresh=1');
    assert.strictEqual(result.status, 200, 'external ReShade edit failed to refresh');
    assert.deepStrictEqual(result.body.stack, [], 'OSC still displays the old native filter stack');
    assert(events.some(e => e.data.type === 'currentFilter' && e.data.stackIdx === 1 &&
      e.data.id === 'None'), 'removing a native filter left its old OSC pane active');
    result = await call('POST', base + '/UnknownAction', {}); assert.strictEqual(result.status, 501);
    result = await call('GET', base + '/Filter'); assert.strictEqual(result.status, 405);
    result = await call('GET', base + '/GetFilters', undefined, {'x-ansel-game-pid':'invalid'}); assert.strictEqual(result.status, 400);
    result = await call('POST', base + '/GetFilters', {padding:'x'.repeat(66000)}); assert.strictEqual(result.status, 413);
    // A previously open editor can still hold the old session after the game
    // loses its pipe. A stale cached editor must never report preset success.
    const originalList = client.list;
    client.list = async () => [];
    const dropped = await call('POST', '/Duluka/v.1.0/GameFilter/Preset/Select', {slot:2});
    assert.strictEqual(dropped.status,503,'stale editor accepted a preset without a native pipe');
    assert.strictEqual(dropped.body.codeText,'ANSEL_UNAVAILABLE');
    assert.strictEqual(dropped.body.connected,false);
    assert.strictEqual(dropped.body.applied,false);
    client.list = originalList;
    const exit = new Promise(resolve => child.once('exit', resolve)); child.kill(); await exit;
    // The injected discovery stub must mirror the OS removing the closed pipe.
    client.list = async () => [];
    result = await call('POST', base + '/GetAvailable', {}); assert.strictEqual(result.body.available, false);
    assert(events.some(e => e.data.type === 'anselState' && e.data.connected === false));
    result = await call('POST', base + '/Filter', {type:'test/filter-a',stackIdx:0}); assert.strictEqual(result.status, 503);
    for (const suffix of ['/Select','/Save','/Toggle']) {
      const payload = suffix === '/Select' ? {slot:2} : suffix === '/Toggle' ? {enabled:true} : {};
      const denied = await call('POST', '/Duluka/v.1.0/GameFilter/Preset' + suffix, payload);
      assert.strictEqual(denied.status,503,'disconnected ReShade preset mutation was acknowledged: '+suffix);
      assert.strictEqual(denied.body.codeText,'ANSEL_UNAVAILABLE','disconnected preset did not explain unavailable runtime');
      assert.strictEqual(denied.body.connected,false);
      assert.strictEqual(denied.body.applied,false);
      assert.strictEqual(denied.body.success,false);
    }
    result = await call('GET', base + '/ReshadeSupported'); assert.strictEqual(result.body.reshadeSupported, false);
    result = await call('POST', base + '/EnableMods', {globalEnable:false});
    assert.strictEqual(result.body.applied, false, 'preference save must not claim live application without a game');
    console.log('PASS: OSC HTTP + real native named pipe + explicitly fake effects: catalog, slider/readback, events, toggles, presets, reload, expiry, errors and disconnect');
  } finally {
    if (fs.existsSync(settingsPath)) fs.unlinkSync(settingsPath);
    if (route) route.close();
    if (server) await new Promise(resolve => server.close(resolve));
    if (!child.killed) child.kill();
  }
}
main().catch(error => { console.error(error); process.exitCode = 1; });
