'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');

const shimPath = path.join(__dirname, '../Base/Shims/crimson-shim.js');
const shimSource = fs.readFileSync(shimPath, 'utf8');

test('persistent Crimson IPC receives Helper event records and cancels cleanly', async () => {
    const requests = [];
    const received = [];
    const event = {
        id: 1,
        module: 'ShareServer',
        method: 'RegisterWindowStateChangeNotifications',
        text: JSON.stringify({windowMsg: 'open'})
    };

    const fetch = (url, options = {}) => {
        requests.push({url, options});
        if (url === '/__crimson/ShareServer/RegisterWindowStateChangeNotifications') {
            return Promise.resolve({
                status: 200,
                text: async () => 'null'
            });
        }
        if (url === '/__crimson/events?since=0') {
            return Promise.resolve({
                headers: {get: () => null},
                json: async () => [event]
            });
        }
        return Promise.reject(new Error('Unexpected Helper request: ' + url));
    };

    const window = {
        __CRIMSON_CONFIG__: {endpoint: '/__crimson', push: 'poll'}
    };

    vm.runInNewContext(shimSource, {
        window,
        fetch,
        setTimeout(callback) {
            callback();
            return 1;
        }
    });

    let registrationId = 0;
    registrationId = window.cefQuery({
        request: JSON.stringify({
            command: 'QUERY_IPC_EXTENSION_MESSAGE',
            module: 'ShareServer',
            method: 'RegisterWindowStateChangeNotifications'
        }),
        persistent: true,
        onSuccess(raw) {
            received.push(JSON.parse(raw));
            window.cefQueryCancel(registrationId);
        },
        onFailure(code, message) {
            throw new Error('Shim IPC failed (' + code + '): ' + message);
        }
    });

    await new Promise(resolve => setImmediate(resolve));

    assert.ok(registrationId > 0);
    assert.deepEqual(received, [{windowMsg: 'overlayToggle'}]);

    const registration = requests.find(item =>
        item.url === '/__crimson/ShareServer/RegisterWindowStateChangeNotifications'
    );
    assert.ok(registration);
    assert.equal(registration.options.method, 'POST');
    assert.equal(registration.options.headers['X-Crimson-Persistent'], '1');

    const poll = requests.find(item => item.url === '/__crimson/events?since=0');
    assert.ok(poll);
    assert.equal(poll.options.headers['X-Crimson-Wait'], undefined);
    assert.equal(requests.filter(item => item.url.startsWith('/__crimson/events?')).length, 1);
});

test('native locale snapshot gates stale events and forwards only the latest confirmed revision', async()=>{
    let pendingGet,pendingSub;const events=[],initial=[];
    const fetch=(url)=>{
        if(url.endsWith('/GetUserPreferredLanguage'))return new Promise(resolve=>pendingGet=resolve);
        if(url.endsWith('/UserPreferredLanguageChangeNotification'))return new Promise(resolve=>pendingSub=resolve);
        throw Error(url);
    };
    const window={__CRIMSON_CONFIG__:{endpoint:'/__crimson',push:'none'}};
    vm.runInNewContext(shimSource,{window,fetch,setTimeout});
    const query=(method,persistent,output)=>window.cefQuery({request:JSON.stringify({command:'QUERY_IPC_EXTENSION_MESSAGE',module:'GraphicsSetting',method}),persistent,onSuccess:raw=>output.push(JSON.parse(raw)),onFailure:()=>assert.fail('IPC failure')});
    query('GetUserPreferredLanguage',false,initial);
    const id=query('UserPreferredLanguageChangeNotification',true,events);
    const event=(id,languageCode,revision)=>window.__crimsonShim.deliver({id,module:'GraphicsSetting',method:'UserPreferredLanguageChangeNotification',text:JSON.stringify({languageCode,revision})});
    event(1,'en-US',3);event(2,'th-TH',5);assert.deepEqual(events,[]);
    pendingSub({status:200,text:async()=>JSON.stringify({languageCode:'ru-RU',revision:4})});
    await new Promise(r=>setImmediate(r));assert.deepEqual(events,[{languageCode:'th-TH',revision:5}]);
    pendingGet({status:200,text:async()=>JSON.stringify({languageCode:'en-US',revision:3})});
    await new Promise(r=>setImmediate(r));assert.deepEqual(initial,[{languageCode:'th-TH',revision:5}]);
    event(3,'en-US',4);event(4,'ru-RU',6);event(5,'ru-RU',6);
    assert.deepEqual(events,[{languageCode:'th-TH',revision:5},{languageCode:'ru-RU',revision:6}]);
    window.cefQueryCancel(id);event(6,'en-US',7);assert.equal(events.length,2);
});

test('native theme event stream gates startup backlog and same-revision System effective changes',async()=>{
    let pendingGet,pendingSub;const events=[],initial=[];
    const fetch=url=>{if(url.endsWith('/Read'))return new Promise(r=>pendingGet=r);if(url.endsWith('/Notification'))return new Promise(r=>pendingSub=r);throw Error(url)};
    const window={__CRIMSON_CONFIG__:{endpoint:'/__crimson',push:'none'}};
    vm.runInNewContext(shimSource,{window,fetch,setTimeout});
    const query=(method,persistent,out)=>window.cefQuery({request:JSON.stringify({command:'QUERY_IPC_EXTENSION_MESSAGE',module:'NvKVStorage',method,payload:{key:'userThemePreference'}}),persistent,onSuccess:raw=>out.push(JSON.parse(raw)),onFailure:()=>assert.fail('IPC failed')});
    query('Read',false,initial);const id=query('Notification',true,events);
    const value=(theme,effectiveTheme,revision,themeSeq)=>({key:'userThemePreference',value:theme,effectiveTheme,revision,themeSeq});
    const event=(id,payload)=>window.__crimsonShim.deliver({id,module:'NvKVStorage',method:'Notification',text:JSON.stringify(payload)});
    event(1,value('dark','dark',2,1));event(2,value('system','light',3,2));
    assert.deepEqual(events,[]);
    pendingSub({status:200,text:async()=>JSON.stringify(value('dark','dark',2,1))});
    await new Promise(r=>setImmediate(r));assert.deepEqual(events,[value('system','light',3,2)]);
    pendingGet({status:200,text:async()=>JSON.stringify(value('dark','dark',2,1))});
    await new Promise(r=>setImmediate(r));assert.deepEqual(initial,[value('system','light',3,2)]);
    event(3,value('system','dark',3,3));event(4,value('system','light',3,2));event(5,value('system','dark',3,3));event(6,value('light','light',4,4));
    assert.deepEqual(events,[value('system','light',3,2),value('system','dark',3,3),value('light','light',4,4)]);
    window.cefQueryCancel(id);event(7,value('dark','dark',5,5));assert.equal(events.length,3);
});

test('initial and reset backlog never replays record or HUD hotkeys; fresh events delivered',async()=>{
 const received=[],requests=[];let resolveNext;let count=0;
 const event=(id,hotkey)=>({id,module:'ShareServer',method:'RegisterHotkeyNotifications',text:JSON.stringify({hotkey})});
 const fetch=(url,options={})=>{
  if(url.endsWith('/RegisterHotkeyNotifications'))return Promise.resolve({status:200,text:async()=> 'null'});
  if(url.includes('/events?')){requests.push({url,options});count++;if(count===1)return Promise.resolve({status:200,headers:{get:()=>null},json:async()=>[event(10,'RecordToggle'),event(11,'PMOCOverlay')]});
   if(count===2)return new Promise(r=>resolveNext=r);
   return new Promise(()=>{});
  }throw Error(url);
 };
 const window={__CRIMSON_CONFIG__:{endpoint:'/__crimson',push:'poll'}};
 vm.runInNewContext(shimSource,{window,fetch,setTimeout});
 window.cefQuery({request:JSON.stringify({command:'QUERY_IPC_EXTENSION_MESSAGE',module:'ShareServer',method:'RegisterHotkeyNotifications'}),persistent:true,onSuccess:raw=>received.push(JSON.parse(raw)),onFailure:()=>assert.fail('IPC failure')});
 await new Promise(r=>setImmediate(r));assert.deepEqual(received,[]);assert.equal(requests[1].url,'/__crimson/events?since=11');assert.equal(requests[1].options.headers['X-Crimson-Wait'],'1');
 resolveNext({status:200,headers:{get:()=>null},json:async()=>[event(12,'PMOCOverlay')]});await new Promise(r=>setImmediate(r));assert.deepEqual(received,[{hotkey:'PMOCOverlay'}]);
});
test('Capture reconnect with a retained cursor reads current state and skips historical jobs', async () => {
    const pending = [], received = [];
    const window = {__CRIMSON_CONFIG__: {endpoint: '/__crimson', push: 'poll'}};
    const fetch = url => url.startsWith('/__crimson/events?')
        ? new Promise((resolve, reject) => pending.push({url, resolve, reject}))
        : Promise.resolve({status: 200, text: async () => 'null'});
    vm.runInNewContext(shimSource, {window, fetch, setTimeout: fn => setImmediate(fn)});
    const sub = window.cefQuery({
        persistent: true,
        request: JSON.stringify({command: 'QUERY_IPC_EXTENSION_MESSAGE', module: 'Duluka', method: 'CaptureSnapshot'}),
        onSuccess: text => received.push(JSON.parse(text))
    });
    const event = (id, recordingState) => ({
        id, module: 'Duluka', method: 'CaptureSnapshot', text: JSON.stringify({recordingState})
    });
    const tick = () => new Promise(resolve => setImmediate(resolve));
    const deliver = async events => {
        pending.shift().resolve({status: 200, headers: {get: () => null}, json: async () => events});
        await tick();
    };
    await deliver([event(1, 'Idle')]);
    assert.deepEqual(received, [{resync: true}]);
    pending.shift().reject(new Error('disconnected'));
    await tick();
    await tick();
    assert.equal(pending[0].url, '/__crimson/events?since=1');
    await deliver([event(2, 'Recording'), event(3, 'Idle')]);
    assert.deepEqual(received, [{resync: true}, {recordingKnown: false, recordingState: 'Unknown'}, {resync: true}]);
    assert.equal(pending[0].url, '/__crimson/events?since=3');
    await deliver([event(4, 'Recording')]);
    assert.deepEqual(received.at(-1), {recordingState: 'Recording'});
    window.cefQueryCancel(sub);
    await deliver([]);
});

test('Capture keeps the poll subscription after a lost Helper acknowledgement, but honors denial', async () => {
    for (const code of [0, 503, 403]) {
        const window = {__CRIMSON_CONFIG__: {endpoint: '/__crimson', push: 'poll'}};
        const received = [], failed = [];
        let resolvePoll;
        const fetch = async url => {
            if (url.startsWith('/__crimson/events?')) return new Promise(resolve => { resolvePoll = resolve; });
            if (!code) throw Error('temporary disconnect');
            return {status: code, text: async () => ''};
        };
        vm.runInNewContext(shimSource, {window, fetch, setTimeout});
        const sub = window.cefQuery({
            persistent: true,
            request: JSON.stringify({command: 'QUERY_IPC_EXTENSION_MESSAGE', module: 'Duluka', method: 'CaptureSnapshot'}),
            onSuccess: text => received.push(JSON.parse(text)),
            onFailure: status => failed.push(status)
        });
        await new Promise(resolve => setImmediate(resolve));
        const deliver = async events => {
            resolvePoll({status: 200, headers: {get: () => null}, json: async () => events});
            await new Promise(resolve => setImmediate(resolve));
        };
        await deliver([]);
        if (code === 403) {
            assert.deepEqual(failed, [403]);
            assert.deepEqual(received, []);
        } else {
            await deliver([{id: 1, module: 'Duluka', method: 'CaptureSnapshot', text: '{"revision":3}'}]);
            assert.deepEqual(failed, []);
            assert.deepEqual(received, [{resync: true}, {revision: 3}]);
            window.cefQueryCancel(sub);
            await deliver([]);
        }
    }
});
