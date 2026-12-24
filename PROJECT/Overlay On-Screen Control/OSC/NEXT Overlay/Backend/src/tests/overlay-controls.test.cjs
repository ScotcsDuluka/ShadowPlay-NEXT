'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');

const overlayRoot = path.resolve(__dirname, '../../..');
const srcRoot = path.join(overlayRoot, 'Backend', 'src');
const shimSource = fs.readFileSync(path.join(srcRoot, 'Base', 'Shims', 'crimson-shim.js'), 'utf8');
const controlsSource = fs.readFileSync(path.join(srcRoot, 'Base', 'Overlay-Base', 'overlay-controls.js'), 'utf8');
const helperSource = fs.readFileSync(path.join(overlayRoot, 'NEXT Helper', 'src', 'main.rs'), 'utf8');

function bootPage() {
    const timers = [];
    const handlers = {};
    const events = [];
    const window = {
        addEventListener(name, callback) { handlers[name] = callback; },
        setTimeout(callback) { timers.push(callback); }
    };
    vm.runInNewContext(shimSource, {
        window,
        setTimeout(callback) { timers.push(callback); },
        fetch: async () => ({status: 200, text: async () => 'null'})
    });
    vm.runInNewContext(controlsSource, {window});
    window.cefQuery({
        request: JSON.stringify({command: 'QUERY_IPC_EXTENSION_MESSAGE', module: 'ShareServer', method: 'RegisterWindowStateChangeNotifications'}),
        persistent: true,
        onSuccess: text => events.push(JSON.parse(text).windowMsg)
    });
    while (timers.length) timers.shift()();
    return {window, handlers, events};
}

function key(targetTag = 'BODY', extra = {}) {
    let prevented = false, stopped = false;
    const event = Object.assign({
        key: 'x', altKey: true, ctrlKey: false, metaKey: false, repeat: false,
        target: {tagName: targetTag},
        preventDefault() { prevented = true; },
        stopPropagation() { stopped = true; }
    }, extra);
    return {event, prevented: () => prevented, stopped: () => stopped};
}

test('web page automatically opens after the persistent window-state listener registers', () => {
    const page = bootPage();
    assert.deepEqual(page.events, ['overlayToggle']);
});

test('Alt+X toggles the web overlay through the existing window-state channel', () => {
    const page = bootPage();
    const close = key();
    page.handlers.keydown(close.event);
    assert.equal(close.prevented(), true);
    assert.equal(close.stopped(), true);
    assert.deepEqual(page.events, ['overlayToggle', 'dismiss']);

    const open = key();
    page.handlers.keydown(open.event);
    assert.deepEqual(page.events, ['overlayToggle', 'dismiss', 'overlayToggle']);
});

test('Alt+X does not steal keystrokes from editable controls or repeated keydown', () => {
    const page = bootPage();
    const input = key('INPUT');
    page.handlers.keydown(input.event);
    const repeated = key('BODY', {repeat: true});
    page.handlers.keydown(repeated.event);
    assert.equal(input.prevented(), false);
    assert.equal(repeated.prevented(), false);
    assert.deepEqual(page.events, ['overlayToggle']);
});

test('NEXT Helper injects Base UI scripts in the required order and serves Overlay-Base controls', () => {
    const config = helperSource.indexOf('/__crimson/config.js');
    const shim = helperSource.indexOf('/__crimson/crimson-shim.js');
    const controls = helperSource.indexOf('/__crimson/overlay-controls.js');
    const settings = helperSource.indexOf('/next-overlay/www/assets/overlay-settings-ui.js');
    assert.ok(config >= 0 && shim > config && controls > shim && settings > controls);
    assert.match(helperSource, /\.join\("Shims"\)/);
    assert.match(helperSource, /\.join\("Overlay-Base"\)/);
    assert.match(controlsSource, /pageAction\('toggle'\)/);
});