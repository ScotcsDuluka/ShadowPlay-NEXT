'use strict';
// Disposable Windows TEST package only. Uses production handlers, sandboxed state,
// loopback ports selected by Windows and the OSC JavaScript in fresh VM contexts.
const assert = require('node:assert/strict');
const fs = require('node:fs');
const {join, resolve, isAbsolute} = require('node:path');
const {spawn} = require('node:child_process');
const {once} = require('node:events');
const {setTimeout: sleep} = require('node:timers/promises');
const vm = require('node:vm');
const cefFixture = process.env.NEXT_P15_CEF_FIXTURE;
const cefRunner = cefFixture ? require('./cef-runner.cjs') : null;

const [pkg, evidence, container, backend, helper] = process.argv.slice(2);
assert.ok([pkg, evidence, container, backend, helper].every(p => p && isAbsolute(p)));
assert.ok(pkg.endsWith('-TEST'));
const run = fs.mkdtempSync(join(evidence, 'bridge-'));
const root = join(run, 'Capture-TEST');
const data = join(run, 'data');
const bin = join(root, 'NEXT Capture');
const gatewayBin = join(root, 'NEXT Container', 'NEXT Container User.exe');
const osc = resolve(__dirname, '../../../Overlay On-Screen Control/OSC/NEXT Overlay/Backend/src');
// Mirror just the Helper's layout check and the one disk-served shim.
const overlay = join(run, 'ShadowPlay NEXT', 'Overlay On-Screen Control', 'OSC', 'NEXT Overlay');
const shims = join(overlay, 'Backend', 'src', 'Base', 'Shims');
fs.mkdirSync(shims, {recursive: true});
fs.copyFileSync(join(osc, 'Base/Shims/crimson-shim.js'), join(shims, 'crimson-shim.js'));
if (cefRunner) cefRunner.stageAssets(overlay, resolve(osc, '../..'));
const scripts = [];
async function loadScripts(port) {
    for (const [name, source] of [
        ['config.js', null],
        ['crimson-shim.js', 'Base/Shims/crimson-shim.js'],
        ['sdk-statistics.js', 'Module/NativeUI/dev-playground.js']
    ]) {
        const res = await fetch(origin(port) + '/__crimson/' + name, {redirect: 'error'});
        assert.equal(res.status, 200, name);
        const body = await res.text();
        if (source) assert.ok(body === fs.readFileSync(join(osc, source), 'utf8'), 'Rebuild Helper: ' + name);
        scripts.push(new vm.Script(body, {filename: name}));
    }
}
for (const dir of [data, bin, join(root, 'NEXT Container')]) fs.mkdirSync(dir, {recursive: true});
for (const file of ['NEXT Capture.exe', 'Duluka-Capture-Worker.exe']) {
    fs.copyFileSync(join(pkg, 'NEXT Capture', file), join(bin, file), fs.constants.COPYFILE_EXCL);
}
fs.copyFileSync(container, gatewayBin, fs.constants.COPYFILE_EXCL);
const fixture = join(run, 'fixture.txt');
fs.writeFileSync(fixture, 'a'.repeat(64), {flag: 'wx'}); // Same disposable value as test_state().
const env = {...process.env, SHADOWPLAY_NEXT_DATA: data, NEXT_OVERLAY_CONTROL_TOKEN_FILE: fixture};
const children = [];
const renderers = new Set();
const origin = port => 'http://127.0.0.1:' + port;

async function until(read, description, ms = 8000) {
    const end = Date.now() + ms;
    do {
        const result = read();
        if (result) return result;
        for (const child of children) {
            if (child.exitCode !== null || child.error) throw Error(child.output + (child.error || ' exited'));
        }
        await sleep(10);
    } while (Date.now() < end);
    throw Error('Timeout: ' + description + '\n' + children.map(c => c.output).join('\n'));
}

function launch(file, args, extra = {}) {
    const child = spawn(file, args, {env: {...env, ...extra}, cwd: run, windowsHide: true});
    children.push(child);
    child.output = '';
    child.on('error', err => child.error = err);
    child.stdin.on('error', err => child.error = err);
    for (const stream of [child.stdout, child.stderr]) {
        stream.setEncoding('utf8').on('data', text => child.output += text);
    }
    return child;
}
function host(file, name, extra = {}) {
    const prefix = name === 'gateway' ? 'core::api::capture_gateway::tests::' : 'tests::';
    const args = ['--exact', prefix + 'p15_' + name + '_host', '--ignored', '--nocapture'];
    return launch(file, args, {...extra, NEXT_P15_HOST: name});
}
async function portOf(child, key) {
    const match = await until(() => child.output.match(new RegExp('P15_' + key + '=(\\d+)\\r?\\n')), key);
    const port = Number(match[1]);
    assert.ok(port > 0 && port < 65536 && ![59012, 59014, 59015].includes(port));
    return port;
}
function renderer(port) {
    const events = [], requests = [], galleryEvents = [];
    const base = origin(port);
    const abort = new AbortController();
    const ctx = vm.createContext({
        setTimeout, clearTimeout,
        fetch: async (path, options = {}) => {
            assert.ok(path.startsWith('/__crimson/'));
            requests.push(path);
            return fetch(base + path, {...options, signal: abort.signal, redirect: 'error',
                headers: {...options.headers, Origin: base, Referer: base + '/next-overlay/osc/'}});
        }
    });
    ctx.window = ctx;
    for (const script of scripts) script.runInContext(ctx);
    assert.equal(ctx.__CRIMSON_CONFIG__.nativeStorageReal, true);
    assert.equal(ctx.__CRIMSON_CONFIG__.nativeUiPlayground, true);
    assert.equal(ctx.__CRIMSON_CONFIG__.nativeSdkStatistics, true);
    const request = (module, method, payload) =>
        JSON.stringify({command: 'QUERY_IPC_EXTENSION_MESSAGE', module, method, payload});
    const subscription = ctx.cefQuery({
        persistent: true, request: request('ShareServer', 'RegisterCaptureStateChangeNotifications', {}),
        onSuccess: text => events.push(JSON.parse(text)),
        onFailure: (code, msg) => console.error('Subscription:', code, msg)
    });
    const gallerySubscription = process.env.NEXT_CAPTURE_GALLERY_TEST === '1' ? ctx.cefQuery({
        persistent: true, request: request('Gallery','GalleryNotifications',{}),
        onSuccess: text => { const e=JSON.parse(text); if(e.captureSaved?.unannounced===false)galleryEvents.push(e); },
        onFailure: (code,msg)=>console.error('Gallery subscription:',code,msg)
    }) : null;
    function call(module, method, payload = {}) {
        return new Promise((resolve, reject) => ctx.cefQuery({
            request: request(module, method, payload),
            onSuccess: text => resolve(JSON.parse(text)),
            onFailure: (code, msg) => reject(Error(method + ' ' + code + ' ' + msg))
        }));
    }
    const ui = {call, events, requests, galleryEvents,
        snapshot: () => call('Duluka', 'GetCaptureSnapshot'),
        close: () => {
            ctx.cefQueryCancel(subscription);
            if(gallerySubscription!==null)ctx.cefQueryCancel(gallerySubscription);
            abort.abort();
            renderers.delete(ui);
        }
    };
    renderers.add(ui);
    return ui;
}

// Exercise the real TEST Gateway settings contract before the UI sends Start.
// No live source/audio provider is enabled; the sandbox owns every path.
async function checkCaptureSettings(port, runtimeId) {
    let seq = 0;
    async function request(command, body = {}) {
        const response = await fetch(origin(port) + '/v1/capture/request', {
            method: 'POST', headers: {'Content-Type': 'application/json'}, redirect: 'error',
            body: JSON.stringify({requestId: `p15-settings-${++seq}`, command, body})
        });
        assert.equal(response.status, 200, command);
        const reply = await response.json();
        assert.equal(reply.runtimeId, runtimeId, command);
        return reply;
    }
    const capabilities = await request('GetCapabilities');
    assert.equal(capabilities.status, 'Ok');
    assert.equal(capabilities.data.selectedEngineId, 'duluka');
    assert.equal(capabilities.data.selectedEncoder, 'nvenc');
    const provider = capabilities.data.engines.find(engine => engine.engineId === 'duluka');
    assert.equal(provider.source, 'Synthetic');
    assert.ok(provider.features.includes('ManualRecording'));
    const before = await request('GetConfig');
    assert.equal(before.status, 'Ok');
    const {schemaVersion, configRevision, ...settings} = before.data;
    assert.equal(schemaVersion, 1);
    assert.ok(Number.isSafeInteger(configRevision) && configRevision > 0);
    assert.equal(settings.source, 'Synthetic');
    assert.equal(settings.systemAudio, false);
    assert.equal(settings.microphone, false);
    const rejected = [];
    for (const [changes, code] of [
        [{runtimeId: 'retired-runtime'}, 'stale_runtime'],
        [{expectedConfigRevision: configRevision + 1}, 'config_conflict'],
        [{settings: {...settings, systemAudio: true}}, 'unsupported_plan'],
        [{settings: {...settings, microphone: true}}, 'unsupported_plan'],
        [{settings: {...settings, outputFolder: '../outside'}}, 'invalid_output_folder']
    ]) {
        const reply = await request('UpdateConfig', {runtimeId, expectedConfigRevision: configRevision, settings, ...changes});
        assert.equal(reply.status, 'Rejected');
        assert.equal(reply.error.code, code);
        rejected.push(code);
        assert.deepEqual((await request('GetConfig')).data, before.data, 'Rejected change must not mutate settings');
    }
    const outputFolder = 'P15-Settings-Verified';
    const after = await request('UpdateConfig', {runtimeId, expectedConfigRevision: configRevision,
        settings: {...settings, outputFolder}});
    assert.equal(after.status, 'Ok');
    assert.deepEqual(after.data, {...before.data, configRevision: configRevision + 1, outputFolder});
    assert.deepEqual((await request('GetConfig')).data, after.data);
    console.log('PASS: TEST settings readback, five rejected changes and exact revision increment');
    return {before: before.data, after: after.data, rejected, outputFolder};
}
async function exercise() {
    const owner = launch(join(bin, 'NEXT Capture.exe'), ['--synthetic-engine']);
    const initial = JSON.parse(await until(() => owner.output.match(/^\{[^\n]*\}\r?\n/m)?.[0], 'owner'));
    assert.equal(initial.channel, 'TEST');
    assert.equal(initial.canStart, true);
    assert.equal(initial.recordingState, 'Idle');
    const galleryTest = process.env.NEXT_CAPTURE_GALLERY_TEST === '1';
    const providerLocal=join(run,'provider-local');
    if(galleryTest)fs.mkdirSync(providerLocal,{recursive:true});
    const server = host(backend, 'backend', {NEXT_CAPTURE_GALLERY_TEST: galleryTest ? '1' : '0',
        ...(galleryTest?{LOCALAPPDATA:providerLocal}:{})});
    const bp = await portOf(server, 'BACKEND');
    const link = {NEXT_P15_BACKEND_PORT: String(bp), NEXT_P15_RUNTIME: initial.runtimeId};
    const gateway = host(gatewayBin, 'gateway', link);
    const gp = await portOf(gateway, 'GATEWAY');
    server.stdin.write(gp + '\n');
    await until(() => server.output.includes('P15_LINKED=1'), 'backend link');
    const hp = await portOf(host(helper, 'helper', link), 'HELPER');
    console.log('TEST ready', initial.runtimeId, {gp, bp, hp});
    const settingsProof = await checkCaptureSettings(gp, initial.runtimeId);
    const diskConfig = JSON.parse(fs.readFileSync(join(data, 'Local', 'ShadowPlay NEXT TEST',
        'NEXT Capture', 'Sessions', String(initial.windowsSessionId), 'config.json'), 'utf8'));
    assert.deepEqual(diskConfig, settingsProof.after, 'Persisted configuration must match the owner readback');
    settingsProof.persisted = diskConfig;
    // Gallery owns an independent destination. In the optional combined TEST,
    // point the disposable Gallery at the folder the operator will type in CEF.
    const editFolder=cefRunner && process.env.NEXT_P15_CEF_MODE==='settings-controls';
    const galleryRoot = join(data, 'Local', 'ShadowPlay NEXT TEST', 'NEXT Capture', 'Sessions',
        String(initial.windowsSessionId), 'Output', editFolder?cefRunner.settingsOutputFolder:settingsProof.outputFolder);
    if(galleryTest && editFolder)fs.mkdirSync(galleryRoot,{recursive:true});
    // The TEST Backend owns both actions. Keep fixture credentials and the
    // command path in the coordinator, outside the CEF proxy and renderer.
    const hotkey={
        async state(){
            const r=await fetch(origin(bp)+'/Backend/v.1.0/OpenShare',{redirect:'error',signal:AbortSignal.timeout(1500)});
            assert.equal(r.status,200);
            const state=await r.text();
            assert.ok(['open','closed'].includes(state));
            return state;
        },
        async fire(action){
            assert.ok(['RecordToggle','OpenShare'].includes(action));
            const config=await fetch(origin(bp)+'/Backend/v.1.0/HotkeyConfig',{redirect:'error',signal:AbortSignal.timeout(1500)});
            assert.equal(config.status,200);
            const {enabled,cursor}=await config.json();
            assert.equal(enabled,true);
            assert.match(cursor,/^[a-f0-9]{16}-[0-9]{1,15}$/);
            const r=await fetch(origin(bp)+'/?hk='+action+'&cursor='+cursor,{method:'POST',redirect:'error',
                headers:{'X-SPN-Overlay-Control':'a'.repeat(64)},signal:AbortSignal.timeout(3500)});
            const text=await r.text();
            if(action==='RecordToggle'){
                assert.equal(r.status,200,text);
                assert.equal(JSON.parse(text),true);
            }else{
                assert.equal(r.status,202,text);
                assert.deepEqual(JSON.parse(text),{ok:true,queued:true,action});
            }
        }
    };
    const gallery = async (method, body) => {
        const res = await fetch(origin(bp)+'/v1/internal/gallery/'+method,{method:'POST',
            headers:{'Content-Type':'application/json','X-SPN-Overlay-Control':'a'.repeat(64)},body:JSON.stringify(body)});
        assert.equal(res.status,200,method);
        return res.json();
    };
    if(galleryTest){
        assert.ok(fs.existsSync(galleryRoot));
        const configured=await gallery('SetSettings',{settings:{path:galleryRoot}});
        assert.equal(configured.saved,true);
        assert.deepEqual((await gallery('GetRecentUGC',{count:10})).recents,[]);
    }
    if (cefRunner) {
        const result = await cefRunner.runCefUi({fixture:cefFixture,helperPort:hp,hotkey,gatewayPort:gp,expectedFolder:settingsProof.outputFolder,expectedConfig:settingsProof.after,run,launch,galleryRoot:galleryTest?galleryRoot:null});
        fs.writeFileSync(join(run,'cef-proof.json'), JSON.stringify({settings:settingsProof,...result},null,2));
        return;
    }
    await loadScripts(hp);
    const first = renderer(hp);
    const idle = await first.snapshot();
    assert.equal(idle.runtimeId, initial.runtimeId);
    assert.equal(idle.commandReady, true);
    assert.equal(idle.recordingState, 'Idle');
    await until(() => first.requests.filter(p => p.includes('/events?')).length >= 2, 'first event baseline');
    assert.equal(await first.call('ShareServer', 'EnableRecord', {enable: true}), true);
    const started = await until(() => first.events[0], 'Recording via event stream', 15000);
    assert.equal(started.recordingState, 'started');
    assert.equal(started.source, 'Synthetic');
    assert.equal(started.runtimeId, initial.runtimeId);
    assert.ok(started.jobId && started.sessionId && started.startedAt);
    assert.ok(Number.isSafeInteger(started.elapsedMs) && started.elapsedMs >= 0);
    first.close();

    // Nothing in either UI teardown or rehydration may send a recording command.
    await sleep(80);
    const second = renderer(hp);
    const resumed = await until(() => second.events[0], 'recreated renderer');
    for (const key of ['runtimeId', 'jobId', 'sessionId', 'source', 'startedAt', 'recordingState']) {
        assert.equal(resumed[key], started[key], key);
    }
    assert.ok(resumed.elapsedMs > started.elapsedMs, JSON.stringify({started, resumed}));
    const active = await second.snapshot();
    assert.equal(active.recordingState, 'Recording');
    assert.equal(active.activeJob.jobId, started.jobId);
    assert.equal(active.activeJob.sessionId, started.sessionId);
    assert.equal(active.activeJob.stopRequested, false);
    console.log('Reopened', resumed.jobId, resumed.sessionId, started.elapsedMs, '->', resumed.elapsedMs, 'ms');
    if(galleryTest)assert.deepEqual((await gallery('GetRecentUGC',{count:10})).recents,[],'Unverified in-progress clip cannot appear');

    // Enter through the independent Backend hotkey handler. No OS keystroke.
    await hotkey.fire('RecordToggle');
    const saved = await until(() => second.events[1], 'verified terminal event', 15000);
    assert.equal(saved.recordingState, 'available');
    assert.equal(saved.verifiedSaved, true);
    for (const key of ['runtimeId', 'jobId', 'sessionId', 'source']) assert.equal(saved[key], started[key]);
    assert.equal(saved.relativePath, started.jobId + '/recording.mp4');
    const final = await second.snapshot();
    assert.equal(final.recordingState, 'Idle');
    assert.equal(final.activeJob, null);
    assert.equal(final.lastResultJobId, started.jobId);
    const lookup = await fetch(origin(gp) + '/v1/capture/request', {
        method: 'POST', headers: {'Content-Type': 'application/json'}, redirect: 'error',
        body: JSON.stringify({requestId: 'p15-proof', command: 'GetResult', body: {jobId: started.jobId}})
    });
    assert.equal(lookup.status, 200);
    const result = await lookup.json();
    assert.equal(result.status, 'Ok');
    assert.equal(result.runtimeId, started.runtimeId);
    assert.equal(result.data.sessionId, started.sessionId);
    assert.equal(result.data.jobId, started.jobId);
    assert.equal(result.data.outcome, 'Saved');
    assert.equal(result.data.source, 'Synthetic');
    const proof = result.data.verification;
    assert.equal(proof.level, 'FullDecode');
    assert.equal(proof.passed, true);
    assert.equal(proof.audioTracks, 0);
    assert.equal(proof.expectedFrames, proof.decodedFrames);
    assert.ok(proof.decodedFrames > 0 && proof.decodedFrames < 60, 'Stop must precede auto-completion');
    assert.equal(saved.decodedFrames, proof.decodedFrames);
    assert.equal(saved.durationMs, result.data.outputs[0].durationMs);
    assert.ok(saved.durationMs > 0);
    const output = join(data, 'Local', 'ShadowPlay NEXT TEST', 'NEXT Capture', 'Sessions',
        String(initial.windowsSessionId), 'Output', settingsProof.outputFolder);
    assert.deepEqual(fs.readdirSync(output), [started.jobId]);
    const media = join(output, saved.relativePath);
    assert.ok(fs.statSync(media).size > 0);
    await sleep(350);
    assert.deepEqual(second.events.map(e => e.recordingState), ['started', 'available']);
    if(galleryTest)await until(()=>second.galleryEvents.length===1,'Gallery native subscription notification',8000);
    second.close();
    const third = renderer(hp);
    assert.equal((await third.snapshot()).recordingState, 'Idle');
    await until(() => third.requests.filter(p => p.includes('/events?')).length >= 2, 'Idle event baseline');
    await sleep(350);
    assert.deepEqual(third.events, []);
    if(galleryTest){
        const eventList=async()=>{const res=await fetch(origin(bp)+'/events?since=0');assert.equal(res.status,200);return res.json();};
        const announced=async()=> (await eventList()).filter(e=>e.module==='Gallery'&&e.method==='GalleryNotifications')
            .map(e=>JSON.parse(e.text)).filter(e=>e.captureSaved?.unannounced===false);
        let notices=[];
        const untilMs=Date.now()+8000;
        while(Date.now()<untilMs){notices=await announced();if(notices.length)break;await sleep(100);}
        assert.equal(notices.length,1);
        const ugc=notices[0].captureSaved.ugc;
        assert.equal(ugc.path.toLowerCase(),media.toLowerCase());
        assert.equal(ugc.fileSubType,'Manual');
        assert.equal(ugc.fileType,'video');
        const recent=(await gallery('GetRecentUGC',{count:10})).recents;
        assert.equal(recent.length,1);assert.equal(recent[0].id,ugc.id);
        const metadata=await gallery('GetFileMetadata',{file:media});
        assert.equal(metadata.id,ugc.id);
        await sleep(2200);
        assert.equal((await announced()).length,1,'No duplicate final notification');
        assert.equal(second.galleryEvents.length,1,'Exactly one notification through original shim');
        assert.equal(third.galleryEvents.length,0,'No replay on a recreated renderer');
        let thumbnailProof=null;
        if(process.env.NEXT_CAPTURE_GALLERY_THUMB_TEST==='1'){
            const thumb=await gallery('GetThumbnail',{file:media,width:70,height:70});
            assert.equal(thumb.id,ugc.id);
            assert.ok(thumb.thumbnail?.startsWith('data:image/png;base64,'),'Original OSC Gallery provider did not return PNG');
            const png=Buffer.from(thumb.thumbnail.split(',')[1],'base64');
            assert.equal(png.subarray(0,8).toString('hex'),'89504e470d0a1a0a');
            assert.equal(png.readUInt32BE(16),70);assert.equal(png.readUInt32BE(20),70);
            assert.equal(thumb.thumbnailCache,'generated');
            const cached=await gallery('GetThumbnail',{file:media,width:70,height:70});
            assert.equal(cached.thumbnail,thumb.thumbnail);assert.equal(cached.thumbnailCache,'memory');
            fs.writeFileSync(join(run,'gallery-native-70.png'),png);
            thumbnailProof={width:70,height:70,bytes:png.length,cache:cached.thumbnailCache};
        }
        fs.writeFileSync(join(run,'gallery-proof.json'),JSON.stringify({notices,recent,metadata,rendererEvents:second.galleryEvents,recreatedEvents:third.galleryEvents,thumbnailProof},null,2));
        console.log('PASS: verified native gallery event, exact file, one Recent card, no duplicate');
    }
    const requests = [first, second, third].flatMap(ui => ui.requests);
    assert.equal(requests.filter(p => p.endsWith('/EnableRecord')).length, 1);
    assert.equal(requests.filter(p => p.endsWith('/GetCaptureResult')).length, 1);
    assert.equal(first.events.length, 1);
    assert.equal(first.requests.filter(p => p.endsWith('/EnableRecord')).length, 1);
    assert.equal(second.requests.filter(p => p.endsWith('/GetCaptureResult')).length, 1);
    assert.ok(!third.requests.some(p => p.endsWith('/GetCaptureResult')));
    fs.writeFileSync(join(run, 'proof.json'), JSON.stringify({started, resumed, saved, final, result,
        media, requests, settings: settingsProof, afterReopen: third.events}, null, 2));
    console.log('PASS: one Start, restored job, Backend toggle Stop, one Saved, no replay',
        proof.decodedFrames, 'frames', saved.durationMs, 'ms', media);
}

async function main() {
    console.log('Evidence', run);
    const watchdog = setTimeout(() => {
        for (const child of children) child.kill();
        console.error('P15 bridge timeout');
        process.exit(1);
    }, 60000);
    try {
        await exercise();
    } finally {
        for (const ui of renderers) ui.close();
        for (const child of children.slice(1)) child.stdin.end('\n');
        const exits = children.slice(1).map(c => c.exitCode !== null ? Promise.resolve() : once(c, 'exit'));
        await Promise.race([Promise.allSettled(exits), sleep(5000, null, {ref: false})]);
        for (const child of children) {
            if (child.exitCode === null && child.pid) {
                const closed = once(child, 'close');
                child.kill();
                await closed;
            }
        }
        fs.writeFileSync(join(run, 'hosts.log'), children.map(c => c.output).join('\n'));
        fs.unlinkSync(fixture);
        clearTimeout(watchdog);
    }
    for (const child of children.slice(1)) assert.equal(child.exitCode, 0, child.output);
}
main().catch(err => { console.error(err); process.exitCode = 1; });
