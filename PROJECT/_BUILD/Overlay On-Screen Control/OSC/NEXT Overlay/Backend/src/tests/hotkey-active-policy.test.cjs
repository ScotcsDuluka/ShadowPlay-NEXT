'use strict';
const {test}=require('node:test');
const assert=require('node:assert/strict');
const fs=require('node:fs');
const path=require('node:path');
const backend=path.resolve(__dirname,'../../NEXT Backend/src');
const production=path.resolve(backend,'../../../../../../..');
const helper=path.join(production,'PROJECT/_BUILD/NEXT SPHelper/src');
const vendor=path.resolve(__dirname,'../../../Frontend/osc/main.497d57969ef1c036.js');
const hotkeys=fs.readFileSync(path.join(backend,'hotkeys.rs'),'utf8');
const main=fs.readFileSync(path.join(backend,'main.rs'),'utf8');
const registrar=fs.readFileSync(path.join(helper,'main.rs'),'utf8');
const common=path.join(production,'Common/next_hotkey_policy.rs');
const policy=fs.readFileSync(common,'utf8');
const csv=text=>[...text.matchAll(/"([A-Za-z0-9]+)"/g)].map(m=>m[1]);
const active=csv(policy.match(/ACTIVE_ACTIONS: &\[&str\] = &\[([\s\S]*?)\];/)[1]);
const known=csv(main.match(/HOTKEY_NAMES: &\[&str\] = &\[([\s\S]*?)\];/)[1]);
test('Backend and sole Windows registrar resolve the very same active action policy',()=>{
    for(const [source,dir] of [[hotkeys,backend],[registrar,helper]]){
        const name=source.match(/#\[path = "([^"]*next_hotkey_policy\.rs)"\]\s*mod policy;/)[1];
        assert.equal(path.resolve(dir,name),common);
    }
    assert.equal(new Set(active).size,active.length);
    for(const name of active)assert.ok(known.includes(name));
    assert.match(registrar,/const NAMES: &\[&str\] = policy::ACTIVE_ACTIONS/);
    assert.match(registrar,/!policy::is_active\(action\) \|\| !claimed\.insert\(action\)/);
});
test('the policy matches actual native local GFE row names and excludes dormant no-provider rows',()=>{
    const raw=fs.readFileSync(vendor,'utf8');
    const end=raw.indexOf('selectors:[["igo-shortcuts"]]');
    const start=raw.lastIndexOf('this.hotkeys=[',end);
    const rows=raw.slice(start,raw.indexOf('],super.bar("settings.KeyboardShortcuts")',start));
    assert.ok(start>0&&end>start);
    const aliased={OpenIGO:'OpenShare',PMOCOverlay:'FPS',DVRSave:'RecordSave',OpenFreestyle:'ModsUI',
        FreeStyleToggleStyle1:'ModsPreset1',FreeStyleToggleStyle2:'ModsPreset2',FreeStyleToggleStyle3:'ModsPreset3',
        OpenAnsel:'NvCameraUI'};
    const names=[...rows.matchAll(/name:Bn\.(\w+)/g)].map(m=>aliased[m[1]]||m[1]);
    const supported=names.filter(row=>known.includes(row)&&row!=='PTT');
    assert.deepEqual([...active].sort(),supported.sort());
    for(const dormant of ['ModsToggle','InstantReplayToggle','BroadcastToggle','BroadcastPauseToggle','CameraToggle',
        'CommentsToggle','OverlayASwitch','OverlayBSwitch','OverlayCSwitch','OcToolUIToggle','OverlayFocus','PTT'])
        assert.ok(!active.includes(dormant),dormant);
});
test('stored settings remain compatible; active reservation, plan and provider dispatch share the filter',()=>{
    assert.match(hotkeys,/fn event_name\([^\n]*\{\s*if !is_active\(action\) \{\s*return None/);
    assert.match(hotkeys,/&& is_active\(action\)\s*&& policy::ACTIVE_ACTIONS\.iter\(\)\.any/);
    assert.match(hotkeys,/\.map\(\|a\| effective_keys\(&rt, a\)\)/);
    assert.match(hotkeys,/rt\.store\.patch\(rev, json!\(\{"hotkeys":\{\}\}\)\)/);
    assert.match(main,/if !hotkeys::is_active\(name\) \{\s*hotkeys\.insert\(name\.to_ascii_lowercase\(\), json!\(\[\]\)\);\s*continue;/);
    assert.match(main,/let Some\(native_action\) = hotkeys::event_name\(action\)/);
    assert.match(main,/dormant_default_and_saved_chords_do_not_reserve_or_dispatch/);
    assert.match(registrar,/dormant_defaults_and_overrides_never_claim_physical_chords/);
});
