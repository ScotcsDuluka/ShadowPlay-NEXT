'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');
const source = fs.readFileSync(path.join(__dirname, '../shims/crimson-shim.js'), 'utf8');

function boot() {
    const timer = [];
    const events = [];
    const window = {};
    vm.runInNewContext(source, {
        window,
        setTimeout(fn) { timer.push(fn); },
        fetch: async () => ({status: 200, text: async () => 'null'})
    });
    const page = action => window.__crimsonShim.pageAction(action);
    const reg = (method = 'RegisterWindowStateChangeNotifications') => window.cefQuery({
        request: JSON.stringify({command: 'QUERY_IPC_EXTENSION_MESSAGE', module: 'ShareServer', method}),
        persistent: true,
        onSuccess: text => events.push(JSON.parse(text).windowMsg)
    });
    const flush = () => { while (timer.length) timer.shift()(); };
    return {page, reg, flush, events, cancel: window.cefQueryCancel};
}

test('first open survives a late window-state listener', () => {
    const x = boot();
    x.page('open');
    x.reg('RegisterHotkeyNotifications');
    x.flush();
    assert.deepEqual(x.events, []);
    x.reg();
    x.flush();
    assert.deepEqual(x.events, ['overlayToggle']);
});

test('the newest pending intent wins, and close cancels a pending open', () => {
    const x = boot();
    x.page('open');
    x.page('close');
    x.reg();
    x.flush();
    assert.deepEqual(x.events, ['dismiss']);
});

test('duplicate host state cannot toggle an already open UI closed', () => {
    const x = boot();
    x.reg();
    x.page('open');
    x.page('open');
    x.flush();
    x.page('close');
    x.page('close');
    x.page('open');
    assert.deepEqual(x.events, ['overlayToggle', 'dismiss', 'overlayToggle']);
});

test('a cancelled registration does not receive a queued event', () => {
    const x = boot();
    const id = x.reg();
    x.cancel(id);
    x.page('open');
    x.flush();
    assert.deepEqual(x.events, []);
    x.reg();
    x.flush();
    assert.deepEqual(x.events, ['overlayToggle']);
});