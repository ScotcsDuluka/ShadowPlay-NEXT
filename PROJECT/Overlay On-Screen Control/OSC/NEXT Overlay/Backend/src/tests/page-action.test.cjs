'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');
const source = fs.readFileSync(path.join(__dirname, '../Base/Shims/crimson-shim.js'), 'utf8');

function boot(native = false) {
    const timer = [];
    const events = [];
    const window = native ? {__nativecefQuery() { return 99; }} : {};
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
    return {page, reg, flush, events, deliver: window.__crimsonShim.deliver, cancel: window.cefQueryCancel};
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
test('native OSC host commands pass through the crimson shim unchanged', () => {
    const calls = [];
    const replies = [];
    const window = {
        __nativecefQuery(opts) {
            calls.push(JSON.parse(opts.request));
            opts.onSuccess('{"fps":105,"cefFps":105,"min":15,"max":240,"scope":"desktop"}');
            return 73;
        }
    };
    vm.runInNewContext(source, {window, setTimeout(fn) { fn(); }, fetch: async () => ({status: 200, text: async () => 'null'})});

    const getId = window.cefQuery({
        request: JSON.stringify({command: 'QUERY_OSC_GET_FPS'}),
        persistent: false,
        onSuccess: raw => replies.push(JSON.parse(raw))
    });
    const setId = window.cefQuery({
        request: JSON.stringify({command: 'QUERY_OSC_SET_FPS', fps: 105}),
        persistent: false,
        onSuccess: raw => replies.push(JSON.parse(raw))
    });

    assert.equal(getId, 73);
    assert.equal(setId, 73);
    assert.deepEqual(calls, [
        {command: 'QUERY_OSC_GET_FPS'},
        {command: 'QUERY_OSC_SET_FPS', fps: 105}
    ]);
    assert.deepEqual(replies.map(value => value.fps), [105, 105]);
});

function backendState(x, id, message, open) {
    const state = {windowMsg: message};
    if (typeof open === 'boolean') state.open = open;
    x.deliver({id, module: 'ShareServer', method: 'RegisterWindowStateChangeNotifications', text: JSON.stringify(state)});
}

test('native Host-first mirrored Backend toggle never closes an open UI', () => {
    const x = boot(true);
    x.reg();
    x.page('open');
    backendState(x, 1, 'overlayToggle', true);
    x.flush();
    assert.deepEqual(x.events, ['overlayToggle']);
    x.page('close');
    backendState(x, 2, 'close', false);
    x.page('open');
    assert.deepEqual(x.events, ['overlayToggle', 'dismiss', 'overlayToggle']);
});

test('native Backend-first and late stale events cannot compete with Host', () => {
    const x = boot(true);
    x.reg();
    backendState(x, 1, 'open', true);
    x.page('open');
    x.page('close');
    backendState(x, 2, 'open', true);
    backendState(x, 2, 'overlayToggle', true);
    assert.deepEqual(x.events, ['overlayToggle', 'dismiss']);
});

test('browser harness applies absolute Backend state once, ignoring replayed IDs', () => {
    const x = boot();
    x.reg();
    backendState(x, 1, 'open', true);
    backendState(x, 1, 'overlayToggle');
    backendState(x, 2, 'open', true);
    backendState(x, 3, 'close', false);
    backendState(x, 4, 'close', false);
    assert.deepEqual(x.events, ['overlayToggle', 'dismiss']);
});