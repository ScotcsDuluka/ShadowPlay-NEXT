'use strict';
const {test}=require('node:test'),assert=require('node:assert/strict'),fs=require('node:fs'),vm=require('node:vm'),path=require('node:path');
const runtime=fs.readFileSync(path.join(__dirname,'../Base/Overlay-Base/!Notifier/native-notifier-runtime.js'),'utf8');
const prefScript=fs.readFileSync(path.join(__dirname,'../Base/Overlay-Base/Settings/Notifications/obs-notification-preferences.js'),'utf8');
const manifest=require('../Module/NativeUI/native-overlay-edits.json');
const flush=()=>new Promise(r=>setImmediate(r));
function harness(slots=3,animation="slide",fontFixture=null){
    let apply;const appearance={slots,animation,colors:{}};
    let now=0,seq=0;const clock=new Map(),opened=[],closed=[],flips=[],rects=[],slides=[],entryGeometry=[];
    let obsHandler,nativeHandler,resizeHandler,cancelled=0,gameIcon=null;const gamePayloads=[];const gpuHandlers={},gpuDoc={revision:1,values:{gpuNotifications:true}},gpuProfile={name:"Test Game",exePath:"C:\\Games\\test.exe",iconDataUri:"data:image/png;base64,iVBORw0KGgoAAAA"};const allowed=new Set(Object.keys({RECORD_STARTED:1,RECORD_STOPPED:1,RECORD_PAUSED:1,RECORD_RESUMED:1,INSTANT_REPLAY_STARTED:1,INSTANT_REPLAY_STOPPED:1,INSTANT_REPLAY_SAVED:1,BROADCAST_STARTED:1,BROADCAST_STOPPED:1}));
    const old={module:'Duluka',method:'OBSNotification',text:JSON.stringify({selection:'RECORD_STARTED',eventId:'old'})};
    const saved=new Map();const win={localStorage:{getItem:k=>saved.get(k)??null,setItem:(k,v)=>saved.set(k,String(v))},__nextNotifierPreferences:{get:()=>appearance,subscribe:fn=>apply=fn,ensureLoaded:async()=>true},innerWidth:1920,innerHeight:1080,getComputedStyle(){return {boxShadow:'rgba(0, 0, 0, 0.2) 0px 3px 5px -1px'}},setTimeout(fn,ms){const id=++seq;clock.set(id,{fn,time:now+ms});return id},clearTimeout(id){clock.delete(id)},addEventListener(name,fn){if(name==='resize')resizeHandler=fn},
        fetch:async(url,options={})=>{if(url==="/api/ontology/icon")return {ok:true,json:async()=>gameIcon};if(url==="/Backend/v.1.0/HotkeyConfig")return {ok:true,json:async()=>({hotkeys:{openshare:[18,88]}})};if(url==="/api/overlay-data"){if(options.method==="PATCH"){const patch=JSON.parse(options.body).patch;gpuDoc.values={...gpuDoc.values,...patch};gpuDoc.revision++}return {ok:true,json:async()=>gpuDoc}}if(url==="/Duluka/v1/gpu/profiles")return {ok:true,json:async()=>({profiles:[gpuProfile]})};return {ok:true,json:async()=>[old]}},
        __nextObsPreferences:{isLoaded:()=>true,ensureLoaded:async()=>true,allows:k=>allowed.has(k)},
        cefQuery(o){const req=JSON.parse(o.request);if(req.module==='Duluka'){if(req.method==='OBSNotification'){obsHandler=o.onSuccess;return 44}gpuHandlers[req.method]=o.onSuccess;return req.method==='GpuPreferenceApplied'?46:47}if(req.command==='QUERY_OSC_SET_NOTIFIER_RECTS'){rects.push(req.displayRects);o.onSuccess?.('{}');return 45}},
        cefQueryCancel(){cancelled++}};
    if(fontFixture)win.document=fontFixture.document;
    const ctx={window:win,Date:{now:()=>now,parse:Date.parse}};
    vm.runInNewContext(runtime,ctx);
    const r=win.__nextNativeNotifier;
    const stat={start:0,stop:0,open:0,close:0};
    function slot(){
        const geometryReads={width:0,height:0},offsetWrites=[];const classes=new Set(),props=new Map(),transitionHandlers=new Set(),cardProps=new Map(),contentProps=new Map();const style=m=>({setProperty(k,v){m.set(k,v)},removeProperty(k){m.delete(k)}});const rider={style:style(contentProps)};const card={style:style(cardProps),get offsetWidth(){geometryReads.width++;return classes.has('next-notifier-gpu')?parseInt(props.get('--next-gpu-width')):classes.has('notifier-large')?330:300},get offsetHeight(){geometryReads.height++;return classes.has('notifier-large')?124:90},addEventListener(type,fn){if(type==='transitionend')transitionHandlers.add(fn)},removeEventListener(type,fn){transitionHandlers.delete(fn)},getBoundingClientRect(){const y=105+(parseInt(props.get('--next-notifier-offset'))||0);return {left:1620,right:1920,top:y,bottom:y+90}}};
        const e={classList:{contains:k=>classes.has(k)},style:{setProperty(k,v){props.set(k,v);if(k==='--next-notifier-offset')offsetWrites.push(v)},removeProperty(k){props.delete(k)}},querySelector:q=>q==='.notifier-black'?card:rider};
        const c={el:{nativeElement:e},renderer:{addClass(_,k){classes.add(k);if(k==="notifier-open")slides.push({op:"enter",time:now})},removeClass(_,k){if(classes.delete(k)&&k==="notifier-open")slides.push({op:"exit",time:now})}},
            oscNotificationService:{getOscEvents:()=>({subscribe(fn){nativeHandler=fn;return {unsubscribe(){cancelled++}}}})},
            oscDisplayService:{getIsUIAllowed:()=>true,setNotificationStart(){stat.start++},openNonInteractiveOSC(){stat.open++},setNotificationStop(){stat.stop++},closeNonInteractiveOSC(){stat.close++}},
            nextZone:{run:fn=>fn()},countDownStart:5,isRTLLayout:false,tvMode:false,
            setupNotifier(ev){
                if(ev.flip){this.flipToIcon='icon'+ev.selection;this.flipToMessage=String(ev.selection);flips.push(ev.selection)}
                else{opened.push(ev.selection);if(ev.nextGameDetected)gamePayloads.push(ev);this.notifierMessage=String(ev.selection);this.nextGpuCard=!!ev.nextGpu;this.nextGpuSubtext=ev.nextGpuAdapter||'';this.isOpen=true;if(!r.reuseSlot(this)){this.oscDisplayService.setNotificationStart();this.oscDisplayService.openNonInteractiveOSC()}r.prepareOpen(this);entryGeometry.push({selection:ev.selection,offset:props.get("--next-notifier-offset"),wasVisible:classes.has("notifier-open")});this.renderer.addClass(e,"notifier-open");r.opened(this,false)}
            },
            flip(){},getWidthOfText(){return 120},changeClass(){}};
        const sub=r.register(c);return {c,sub,props,classes,cardProps,contentProps,geometryReads,offsetWrites,endTransition(propertyName){for(const fn of [...transitionHandlers])fn({target:card,propertyName})}};
    }
    const cells=[slot(),slot(),slot()];
    function advance(ms){const end=now+ms;while(true){let best=null;for(const [id,t] of clock)if(t.time<=end&&(!best||t.time<best.t.time))best={id,t};if(!best)break;clock.delete(best.id);now=best.t.time;best.t.fn()}now=end}
    return {resize:(width)=>{if(width)win.innerWidth=width;resizeHandler?.()},apply:patch=>apply({...appearance,...patch}),r,cells,stat,opened,closed,flips,rects,slides,entryGeometry,advance,gamePayloads,gameState:(event,icon)=>{gameIcon=icon;gpuHandlers.OntologyForegroundState(JSON.stringify(event))},ontology:(event)=>gpuHandlers.OntologyCatalogUpdated(JSON.stringify(event)),obs:(id,selection,extra={})=>obsHandler(JSON.stringify({eventId:id,selection,...extra})),native:selection=>nativeHandler({selection,thumb:'',alternateNotificationData:{useAlternativeMessage:0}}),gpu:(method,event)=>gpuHandlers[method](JSON.stringify({schemaVersion:1,exePath:gpuProfile.exePath,appliedUtc:new Date(now).toISOString(),windowStartUtc:new Date(now).toISOString(),...event})),allowed,stop:()=>cells.forEach(c=>c.sub.unsubscribe()),cancelled:()=>cancelled};
}
test('real OBS events are deduplicated, gated, and routed to actual native three slots with semantic updates',async()=>{
    const h=harness();h.obs('old','RECORD_STARTED');await flush();
    assert.equal(h.r.snapshot().baselineReady,true);
    h.obs('old','RECORD_STARTED');assert.deepEqual(h.opened,[]);
    h.obs('1','RECORD_STARTED');h.obs('2','INSTANT_REPLAY_STARTED');h.obs('3','BROADCAST_STARTED');
    assert.deepEqual(h.opened,[7,3,103]);assert.equal(h.r.snapshot().active.length,3);
    assert.equal(h.stat.start,3);assert.equal(h.stat.open,3);
    h.obs('1','RECORD_STARTED');h.obs('4','RECORD_PAUSED');h.obs('5','RECORD_RESUMED');
    h.advance(1000);
    assert.equal(h.r.snapshot().active[0].state,'updating-out');
        assert.equal(h.cells[0].classes.has('notifier-open'),true,'native open class stays parked');
    assert.equal(h.cells[0].classes.has('next-notifier-dance'),true,'accent remains parked behind black');
    assert.equal(h.cells[0].cardProps.get('right'),'-330px');
    assert.equal(h.cells[0].cardProps.get('transition'),'right 300ms cubic-bezier(0.215,0.61,0.355,1),top 250ms cubic-bezier(0,0,.2,1)');
    assert.equal(h.cells[0].contentProps.get('opacity'),'0');
    assert.equal(h.cells[0].c.notifierMessage,'7','outgoing data stays unchanged until fully hidden');
    assert.deepEqual(h.opened,[7,3,103]);assert.equal(h.stat.stop,0);
    h.advance(200);h.obs('5b','RECORD_STOPPED');
    h.advance(99);assert.equal(h.cells[0].c.notifierMessage,'7');
    h.advance(1);assert.equal(h.cells[0].c.notifierMessage,'9','latest pending state enters, not superseded pause/resume');
    assert.equal(h.r.snapshot().active[0].state,'updating-in');
    assert.equal(h.cells[0].cardProps.get('right'),'0px');
    assert.equal(h.cells[0].contentProps.get('opacity'),'0');
    h.advance(299);assert.equal(h.cells[0].contentProps.get('opacity'),'0');
    h.advance(1);assert.equal(h.r.snapshot().active[0].state,'updating-fade');
    assert.equal(h.cells[0].contentProps.get('transition'),'opacity 200ms');
    assert.equal(h.cells[0].contentProps.get('opacity'),'1');
    h.advance(200);
    assert.equal(h.r.snapshot().active[0].state,'active');
    assert.equal(h.cells[0].classes.has('notifier-open'),true);
    assert.equal(h.cells[0].classes.has('next-notifier-dance'),false);
    assert.equal(h.cells[0].cardProps.size,0);assert.equal(h.cells[0].contentProps.size,0);
    assert.deepEqual(h.opened,[7,3,103,9]);assert.deepEqual(h.flips,[]);
    assert.ok(!h.slides.some(x=>x.op==='exit'));
assert.equal(h.stat.start,3,'updating a slot never increments display ownership');
    assert.equal(h.stat.stop,0,'updating a slot never releases display ownership');
    h.allowed.delete('INSTANT_REPLAY_SAVED');h.obs('6','INSTANT_REPLAY_SAVED',{arg1:0,arg2:2});h.advance(1000);assert.deepEqual(h.opened,[7,3,103,9]);
    h.allowed.add('INSTANT_REPLAY_SAVED');h.obs('7','INSTANT_REPLAY_SAVED',{durationUnavailable:true});h.advance(1100);assert.ok(h.opened.includes(105));
    assert.deepEqual(h.flips,[]);
    assert.equal(h.r.snapshot().active.length,3);
    h.native(10);assert.equal(h.r.snapshot().queued,0);assert.equal(h.r.snapshot().active[2].group,"native-screenshot");
    h.advance(14000);assert.ok(h.opened.includes(10));h.advance(9000);
    assert.equal(h.stat.start,h.stat.stop);assert.equal(h.stat.open,h.stat.close);
    assert.equal(h.r.snapshot().active.length,0);
    assert.ok(h.rects.some(x=>x.length===3));assert.deepEqual(Array.from(h.rects.at(-1)),[]);
    h.stop();assert.equal(h.cancelled(),7);
});
test('OBS preference patch retries conflict using fresh revision and never sends hotkeys',async()=>{
    const calls=[];let doc={revision:10,values:{hotkeys:{OpenShare:[18,90]}}},conflict=true;
    const win={async fetch(url,options){
        calls.push({url,method:options.method,body:options.body&&JSON.parse(options.body)});
        if(!options.method)return {ok:true,json:async()=>structuredClone(doc)};
        const p=JSON.parse(options.body);if(conflict){conflict=false;doc={revision:11,values:{hotkeys:{OpenShare:[18,88]}}};return {status:409,ok:false}}
        assert.equal(p.expectedRevision,11);doc={revision:12,values:{...doc.values,...p.patch}};
        return {ok:true,json:async()=>structuredClone(doc)};
    }};
    vm.runInNewContext(prefScript,{window:win});
    const p=win.__nextObsPreferences;assert.equal(await p.ensureLoaded(),true);
    assert.equal(p.allows('RECORD_STARTED'),true);
    await p.set('RECORD_STARTED',false);assert.equal(p.allows('RECORD_STARTED'),false);assert.equal(p.allows('RECORD_STOPPED'),true);
    assert.deepEqual(doc.values.hotkeys.OpenShare,[18,88]);
    for(const c of calls.filter(c=>c.method==='PATCH'))assert.deepEqual(Object.keys(c.body.patch),['obsNotifications']);
});
test('manual recording uses ordinary grouped motion once per state and releases the slot styles',async()=>{
    const h=harness(1);await flush();
    h.native(7);h.advance(90);
    assert.equal(h.cells[0].classes.has('next-record-now'),false);
    h.native(8);
    assert.deepEqual(h.opened,[7]);
    h.advance(1900);
    assert.deepEqual(h.opened,[7,8]);assert.equal(h.stat.start,1);
    h.native(9);h.advance(1900);
    assert.deepEqual(h.opened,[7,8,9]);assert.equal(h.stat.start,1);
    assert.equal(h.cells[0].classes.has('next-notifier-dance'),false);
    assert.equal(h.cells[0].cardProps.size,0);
    assert.equal(h.cells[0].contentProps.size,0);
    h.stop();
});
test('Statistics restore defaults OFF and restores saved ON through native tracking',()=>{
    const edit=manifest.edits.find(e=>e.label==='Statistics HUD restores saved visibility; defaults OFF');
    for(const visible of [false,true]){
        let armed=0,toggled=0,emitted=[];const state={__nextArmPerfHotkey(){armed++},perfmonData:{isPerfOverlayVisible:true},perfOverlayVisibilityChanged$:{next:value=>emitted.push(value)},togglePerfOverlay(value){toggled++;this.perfmonData.isPerfOverlayVisible=value}};
        const source=edit.replacement.slice(0,edit.replacement.lastIndexOf(',setTimeout'));
        const f=vm.runInNewContext('(function(){return '+source+'})',{window:{__nextStatsUi:{restoreVisible:()=>visible}}});f.call(state);
        assert.equal(armed,1);assert.equal(state.perfmonData.isPerfOverlayVisible,visible);assert.equal(toggled,visible?1:0);if(!visible)assert.deepEqual(emitted,[false]);
    }
    assert.ok(manifest.edits.some(e=>e.label==='local main menu performance visibility'));
});
test('grouped update uses legacy black-only dance with native parked accent, never flip',()=>{
    const main=fs.readFileSync(path.join(__dirname,'../../../Frontend/osc/main.497d57969ef1c036.js'),'utf8');
    assert.ok(main.includes('right:-100%;transition:right .25s cubic-bezier(.4,0,1,1) .25s,border-left-width .25s cubic-bezier(.4,0,1,1) 0s'));
    assert.ok(main.includes('transition:right .25s cubic-bezier(0,0,.2,1) 0s,border-left-width .25s cubic-bezier(0,0,.2,1) .25s;right:0;border-left-width:5px'));
    assert.ok(manifest.edits.some(e=>e.label==='native grouped slide reuses display ownership without duplicate open'));
    assert.ok(!runtime.includes('c.flip()'));
    assert.ok(manifest.edits.some(e=>e.label==='legacy native notifier update parked accent behind black panel'&&e.replacement.includes('background-color:var(--next-notifier-secondary,var(--accent-500))')));
});

test('first fresh toast after prior slots exit is laid out in visual slot one before entry',async()=>{
    const h=harness();await flush();
    h.obs('a','RECORD_STARTED');h.obs('b','INSTANT_REPLAY_STARTED');h.obs('c','BROADCAST_STARTED');
    assert.deepEqual(h.entryGeometry.map(e=>e.offset),['0px','102px','204px']);
    assert.ok(h.entryGeometry.every(e=>e.wasVisible===false));
    h.native(0); // all cards begin the native exit
    h.advance(550); // already slid offscreen, but native display ownership remains until 1s
    h.obs('d','RECORD_PAUSED');h.obs('e','RECORD_RESUMED');
    assert.equal(h.r.snapshot().queued,1);
    assert.deepEqual(h.opened,[7,3,103]);
    h.advance(449);assert.deepEqual(h.opened,[7,3,103]);
    h.advance(1);
    assert.deepEqual(h.opened,[7,3,103,102]);
    assert.equal(h.r.snapshot().active.length,1);
    assert.deepEqual(h.entryGeometry.at(-1),{selection:102,offset:'0px',wasVisible:false});
    assert.equal(h.stat.start,4);assert.equal(h.stat.stop,3);
    // Same-slot update also starts in the same prepared visual position.
    h.obs('f','RECORD_STOPPED');h.advance(1300);
    assert.deepEqual(h.entryGeometry.at(-1),{selection:9,offset:'0px',wasVisible:true});
    assert.equal(h.stat.start,4);assert.equal(h.stat.stop,3);
    h.advance(9000);assert.equal(h.stat.start,h.stat.stop);
    h.stop();
});

test('disabled pending OBS update releases hidden card at exit completion without phantom rect',async()=>{
    const h=harness();await flush();
    h.obs('a','RECORD_STARTED');h.obs('b','RECORD_PAUSED');h.advance(1000);
    assert.equal(h.r.snapshot().active[0].state,'updating-out');
    h.allowed.delete('RECORD_PAUSED');h.advance(300);h.advance(1001);
    assert.deepEqual(h.opened,[7]);assert.equal(h.r.snapshot().active.length,0);
    assert.equal(h.stat.start,1);assert.equal(h.stat.stop,1);
    assert.deepEqual(Array.from(h.rects.at(-1)),[]);
    h.stop();
});

test('rapid incoming updates paint latest hidden data immediately without restarting return',async()=>{
    const h=harness();await flush();h.obs('a','RECORD_STARTED');h.obs('b','RECORD_PAUSED');
    h.advance(1300);assert.equal(h.cells[0].c.notifierMessage,'101');
    assert.equal(h.r.snapshot().active[0].state,'updating-in');
    h.obs('c','RECORD_RESUMED');assert.equal(h.cells[0].c.notifierMessage,'102');
    h.advance(150);h.obs('d','RECORD_STOPPED');assert.equal(h.cells[0].c.notifierMessage,'9');
    assert.equal(h.cells[0].contentProps.get('opacity'),'0');
    assert.equal(h.cells[0].cardProps.get('right'),'0px','return motion never restarts');
    h.advance(149);assert.equal(h.cells[0].contentProps.get('opacity'),'0');
    h.advance(1);assert.equal(h.r.snapshot().active[0].state,'updating-wait');
    h.advance(50);assert.equal(h.r.snapshot().active[0].state,'updating-fade');
    assert.equal(h.cells[0].c.notifierMessage,'9');
    h.advance(200);assert.equal(h.r.snapshot().active[0].state,'active');
    assert.deepEqual(h.opened,[7,101,102,9]);assert.equal(h.stat.start,1);
    assert.equal(h.cells[0].classes.has('next-notifier-dance'),false);
    assert.equal(h.r.snapshot().queued,0);
    h.stop();assert.equal(h.stat.start,h.stat.stop);
});
test('events during rider fade suppress stale reveal then repeat uninterrupted black dance',async()=>{
    const h=harness();await flush();h.obs('a','RECORD_STARTED');h.obs('b','RECORD_PAUSED');
    h.advance(1600);assert.equal(h.r.snapshot().active[0].state,'updating-fade');
    h.advance(10);h.obs('c','RECORD_RESUMED');h.obs('d','RECORD_STOPPED');h.advance(0);
    assert.equal(h.r.snapshot().active[0].state,'updating-out');
    assert.equal(h.cells[0].contentProps.get('opacity'),'0');
    h.advance(299);assert.equal(h.cells[0].c.notifierMessage,'101');
    h.advance(1);assert.equal(h.cells[0].c.notifierMessage,'9');
    h.advance(500);assert.deepEqual(h.opened,[7,101,9]);assert.equal(h.stat.start,1);
    assert.equal(h.r.snapshot().active[0].state,'active');
    h.stop();assert.equal(h.stat.start,h.stat.stop);
});
test('continuous incoming spam keeps rider hidden and starts another black cycle when return completes',async()=>{
    const h=harness();await flush();h.obs('a','RECORD_STARTED');h.obs('b','RECORD_PAUSED');h.advance(1500);
    h.obs('c','RECORD_RESUMED');h.advance(100);
    assert.equal(h.r.snapshot().active[0].state,'updating-wait');
    assert.equal(h.cells[0].contentProps.get('opacity'),'0');
    h.obs('d','RECORD_STOPPED');h.advance(0);
    assert.equal(h.r.snapshot().active[0].state,'updating-out');assert.equal(h.cells[0].contentProps.get('opacity'),'0');
    h.advance(300);assert.equal(h.cells[0].c.notifierMessage,'9');
    h.advance(300);assert.equal(h.r.snapshot().active[0].state,'updating-fade');
    h.advance(200);assert.equal(h.r.snapshot().active[0].state,'active');assert.equal(h.r.snapshot().queued,0);
    h.stop();assert.equal(h.stat.start,h.stat.stop);
});
test('FIFO mixed static and toggles: screenshot slot 1, replay 2, record 3; only slot 1 is displaced',async()=>{
    const h=harness();await flush();
    h.native(10);h.obs('r-on','INSTANT_REPLAY_STARTED');h.obs('c-on','RECORD_STARTED');
    assert.deepEqual(Array.from(h.r.snapshot().active,v=>v.group),['native-screenshot','obs-replay','obs-recording']);
    assert.deepEqual(h.entryGeometry.map(v=>v.offset),['0px','102px','204px']);
    h.advance(1000);
    h.obs('r-off','INSTANT_REPLAY_STOPPED');h.obs('c-off','RECORD_STOPPED');h.advance(800);
    assert.deepEqual(h.cells.map(v=>v.c.notifierMessage),['10','4','9']);
    h.obs('r-save','INSTANT_REPLAY_SAVED',{durationUnavailable:true});h.native(10);
    h.advance(800);
    assert.deepEqual(h.cells.map(v=>v.c.notifierMessage),['10','105','9']);
    h.obs('b-on','BROADCAST_STARTED');h.advance(0);
    assert.deepEqual(Array.from(h.r.snapshot().active,v=>v.group),['obs-broadcast','obs-replay','obs-recording']);
    assert.equal(h.cells[0].c.notifierMessage,'10');assert.equal(h.cells[0].classes.has('next-notifier-dance'),true);
    h.obs('b-off','BROADCAST_STOPPED');h.advance(800);
    assert.deepEqual(h.cells.map(v=>v.c.notifierMessage),['104','105','9']);
    assert.equal(h.stat.start,3);assert.equal(h.stat.stop,0);assert.equal(h.r.snapshot().queued,0);
    h.stop();assert.equal(h.stat.start,h.stat.stop);
});
test('new groups queue behind entering static and replace oldest settled static, not a toggle or a younger static',async()=>{
    const h=harness();await flush();h.native(10);h.advance(100);h.obs('r-on','INSTANT_REPLAY_STARTED');
    h.advance(100);h.native(11);h.obs('c-on','RECORD_STARTED');
    assert.equal(h.r.snapshot().queued,1);assert.deepEqual(h.opened,[10,3,11]);
    h.advance(799);assert.equal(h.r.snapshot().queued,1);
    h.advance(1);assert.equal(h.r.snapshot().queued,0);
    assert.deepEqual(Array.from(h.r.snapshot().active,v=>v.group),['obs-recording','obs-replay','native-11']);
    h.advance(800);assert.deepEqual(h.cells.map(v=>v.c.notifierMessage),['7','3','11']);
    h.native(19);h.advance(800);
    assert.deepEqual(h.cells.map(v=>v.c.notifierMessage),['7','3','19']);
    assert.equal(h.stat.start,3);assert.equal(h.stat.stop,0);
    h.stop();assert.equal(h.stat.start,h.stat.stop);
});
for(const limit of [1,2,3])test('all toggles replace only the bottom slot at limit '+limit,async()=>{
    const h=harness(limit);await flush();
    const selections=['INSTANT_REPLAY_STARTED','RECORD_STARTED','BROADCAST_STARTED'];
    selections.slice(0,limit).forEach((k,i)=>h.obs(String(i),k));
    h.advance(1000);h.native(10);h.native(11);h.native(10);
    assert.equal(h.r.snapshot().queued,0);h.advance(800);
    assert.deepEqual(h.cells.slice(0,limit).map(v=>v.c.notifierMessage),['3','7'].slice(0,limit-1).concat('10'));
    assert.equal(h.stat.start,limit);assert.equal(h.stat.stop,0);h.stop();
});
test('real OBS and native event families keep independent ownership, including Replay saved',async()=>{
    const h=harness();await flush();h.native(3);h.obs('r-on','INSTANT_REPLAY_STARTED');h.native(7);
    h.advance(1000);h.native(6);h.obs('r-save','INSTANT_REPLAY_SAVED',{durationUnavailable:true});h.native(9);
    h.advance(800);assert.deepEqual(Array.from(h.r.snapshot().active,v=>v.group),['native-replay','obs-replay','native-record']);
    assert.deepEqual(h.cells.map(v=>v.c.notifierMessage),['6','105','9']);
    assert.equal(h.stat.start,3);assert.equal(h.stat.stop,0);
    h.stop();assert.equal(h.stat.start,h.stat.stop);
});
test('bounded FIFO does not evict the oldest admitted one-shot when many different types arrive',async()=>{
    const h=harness();await flush();h.obs('r','INSTANT_REPLAY_STARTED');h.obs('c','RECORD_STARTED');h.native(48);
    // Existing native enum one-shot selections, not live provider actions.
    for(let selection=10;selection<=47;selection++)h.native(selection);
    assert.equal(h.r.snapshot().queued,32);
    h.native(10);assert.equal(h.r.snapshot().queued,32);
    h.advance(1300);
    assert.equal(h.cells[2].c.notifierMessage,'10');
    assert.equal(h.r.snapshot().queued,31);
    h.stop();assert.equal(h.stat.start,h.stat.stop);
});
test('parked green mask shares exact black displacement, direction and duration; native computed shadow is preserved on composite during dance',async()=>{
    const h=harness();await flush();h.obs('a','RECORD_STARTED');h.obs('b','RECORD_PAUSED');
    h.advance(1000);const v=h.cells[0];
    assert.equal(v.props.get('--next-dance-displacement'),'330px');
    assert.equal(v.props.get('--next-dance-mask-right'),'calc(100% - var(--next-dance-displacement,0px) - 1px)');
    assert.equal(v.props.get('--next-dance-mask-left'),'0px');
    assert.equal(v.props.get('--next-dance-mask-transition'),'clip-path 300ms cubic-bezier(0.215,0.61,0.355,1),top 250ms cubic-bezier(0,0,.2,1)');
    assert.equal(v.classes.has('next-notifier-black-motion'),true);assert.equal(v.props.get('--next-dance-shadow'),'rgba(0, 0, 0, 0.2) 0px 3px 5px -1px');
    h.advance(300);assert.equal(v.props.get('--next-dance-displacement'),'0px');assert.equal(v.classes.has('next-notifier-black-motion'),true);assert.equal(v.props.get('--next-dance-shadow'),'rgba(0, 0, 0, 0.2) 0px 3px 5px -1px');
    h.advance(300);assert.equal(v.classes.has('next-notifier-black-motion'),false,'native shadow is restored before rider fade');
    h.advance(200);assert.equal(v.props.has('--next-dance-displacement'),false);
    assert.equal(v.classes.has('next-notifier-dance'),false);h.stop();
    const css=manifest.edits.find(e=>e.label==='legacy native notifier update parked accent behind black panel').replacement;
    assert.ok(css.includes('clip-path:inset(-1px var(--next-dance-mask-right,100%) -1px var(--next-dance-mask-left,0px))'));
    assert.ok(css.includes('transition:var(--next-dance-mask-transition,top .25s cubic-bezier(0,0,.2,1))'));
    assert.ok(css.includes('.next-notifier-black-motion[_nghost-%COMP%]::after{'));
    assert.ok(css.includes('box-shadow:var(--next-dance-shadow,none)'));
    assert.ok(css.includes('.next-notifier-black-motion[_nghost-%COMP%] > .notifier-black[_ngcontent-%COMP%]{box-shadow:none}'));
    assert.ok(!css.includes('background-color:var(--osc-notifier-bg-color)'),'black background is not overridden');
});
test('Switch waits for entry and an in-flight slide, coalesces, then switches directly',async()=>{
    const h=harness(1);await flush();h.native(7);h.native(9);h.advance(1120);
    h.apply({animation:'switch'});h.native(8);h.advance(300);h.native(7);
    h.advance(379);assert.deepEqual(h.opened,[7,9]);assert.equal(h.r.snapshot().active[0].state,'updating-fade');
    h.advance(1);assert.deepEqual(h.opened,[7,9,7]);assert.equal(h.cells[0].contentProps.size,0);
    h.native(9);h.advance(0);assert.equal(h.cells[0].cardProps.size,0);assert.equal(h.opened.at(-1),9);
    h.stop();
});
test('native defaults leave theme and alpha alone, live colors select normal/on/off and reset',async()=>{
    const h=harness(1,'switch');await flush();h.native(3);
    const cell=h.cells[0],read=k=>cell.props.get('--next-notifier-'+k);
    const colors={primary:'#000001',secondary:'#000002',normal:'#000003',on:'#000004',off:'#000005',text:'#000006'};
    assert.equal(read('icon'),undefined);h.apply({colors});
    for(const k of ['primary','secondary','text'])assert.equal(read(k),colors[k]);
    assert.equal(read('icon'),colors.on);h.native(4);h.advance(999);assert.equal(read('icon'),colors.on);
    h.advance(1);assert.equal(read('icon'),colors.off);h.native(6);h.advance(0);assert.equal(read('icon'),colors.normal);
    h.apply({colors:{}});for(const k of ['primary','secondary','icon','text']){
        assert.equal(read(k),undefined);assert.ok(!cell.classes.has('next-notifier-custom-'+k));
    }
    h.stop();
});
test('shrink waits for entry, expansion reuses cells',async()=>{
    const h=harness();await flush();h.native(3);h.native(7);h.native(10);h.apply({slots:1});
    h.advance(999);assert.equal(h.slides.length,3);h.advance(1001);assert.equal(h.r.snapshot().active.length,1);
    h.apply({slots:2});h.native(7);assert.equal(h.r.snapshot().active.length,2);h.stop();
});
test('revision conflict re-reads unrelated colors, saves only notifierAppearance, validates and reloads',async()=>{
    const source=fs.readFileSync(path.join(__dirname,'../Base/Overlay-Base/Settings/Notifications/Customize Notifier/notifier-preferences.js'),'utf8');
    let doc={revision:4,values:{hotkeyMonitor:false,obsNotifications:{a:true}}},writes=0;
    const fetch=async(url,opt)=>{
        assert.equal(url,'/api/overlay-data');
        if(opt.method==='PATCH'){
            const {expectedRevision,patch}=JSON.parse(opt.body);
            assert.equal(expectedRevision,doc.revision);assert.deepEqual(Object.keys(patch),['notifierAppearance']);
            if(++writes===1){doc.values.notifierAppearance={colors:{text:'#123456'}};doc.revision++;return {status:409}}
            doc.values={...doc.values,...patch};doc.revision++;
        }
        return {ok:true,json:async()=>structuredClone(doc)};
    };
    async function start(){const window={fetch};vm.runInNewContext(source,{window});const p=window.__nextNotifierPreferences;assert.ok(await p.ensureLoaded());return p}
    const p=await start();assert.equal(p.get().slots,3);assert.equal(p.get().animation,'slide');
    assert.deepEqual(Object.values(p.get().colors),Array(6).fill(null));
    for(const bad of [{slots:0},{slots:4},{slots:1.5},{animation:'fade'},{hotkeys:{}},{colors:{alias:null}},{colors:{on:'#abc'}}])await assert.rejects(p.set(bad));
    assert.equal(writes,0);await Promise.all([p.set({slots:2,animation:'switch'}),p.set({colors:{on:'#abcdef'}})]);
    const saved=(await start()).get();assert.equal(saved.colors.text,'#123456');assert.equal(saved.colors.on,'#ABCDEF');
    assert.equal(saved.slots,2);assert.equal(saved.animation,'switch');assert.equal(writes,3);
    await p.set(p.defaults());assert.deepEqual((await start()).get().colors.on,null);
});

test('generated child page validates drafts, saves only edits, undoes and restores native values',async()=>{
    const code=manifest.edits.find(e=>e.label==='owned native Customize Notifier row and child page').replacement;
    const source=code.slice(code.indexOf('let NextCustomizeNotifierPage'),code.indexOf('let yo='));
    const ctx={r:class{bar(){} ngOnInit(){} ngOnDestroy(){}},i:{VBU:v=>v},s:()=>({}),window:{}};
    for(const name of ['n','a','c','m','Qe','se','Ve','Z','Se','Ce','Be'])ctx[name]={};
    const Page=vm.runInNewContext(source+';NextCustomizeNotifierPage',ctx),page=new Page();
    const writes=[];let stopped=false;
    ctx.window.__nextNotifierPreferences={
        defaults:()=>page.initial(),get:()=>page.initial(),ensureLoaded:async()=>true,
        subscribe:()=>()=>{stopped=true},set:async v=>{writes.push(structuredClone(v));return {...page.initial(),...v,colors:{...page.initial().colors,...v.colors}}}
    };
    page.ngOnInit();await flush();assert.equal(page.canSave(),false);
    page.editColor('on','#23');assert.equal(page.canSave(),false);page.undo();assert.ok(page.isDefaultDraft());
    page.editColor('on','#abcdef');page.choose('slots',1);page.choose('animation','switch');assert.ok(page.canSave());
    await page.save();assert.deepEqual(writes[0],{slots:1,animation:'switch',colors:{on:'#ABCDEF'}});
    page.resetDefaults();await page.save();assert.deepEqual(writes[1],{slots:3,animation:'slide',colors:{on:null}});
    page.ngOnDestroy();assert.ok(stopped);
    assert.ok(manifest.edits.some(e=>e.replacement.includes('i.nrm(9,"igo-next-obs-entry"),i.nrm(10,"igo-next-notifier-entry")')));
    assert.ok(manifest.edits.some(e=>e.replacement.includes('{path:"customize-notifier",component:NextCustomizeNotifierPage,data:{level:3}}')));
});

test('real upper vacancy compacts lower updating card during uninterrupted black out/in and latest coalescing',async()=>{
    const h=harness();await flush();h.obs('a','RECORD_STARTED');h.obs('b','INSTANT_REPLAY_STARTED');h.advance(1000);
    h.r.close(h.cells[0].c);h.advance(800);
    h.obs('c','INSTANT_REPLAY_STOPPED');h.advance(0);
    const lower=h.cells[1];
    assert.equal(h.r.snapshot().active[0].state,'closing');
    assert.equal(lower.props.get('--next-notifier-offset'),'102px');
    assert.equal(lower.props.get('--next-dance-top'),'207px');
    assert.equal(h.r.snapshot().active[1].state,'updating-out');
    h.advance(199);h.obs('d','INSTANT_REPLAY_SAVED',{durationUnavailable:true});
    assert.equal(lower.props.get('--next-notifier-offset'),'102px','upper still owns its slot until release');
    h.advance(1);
    assert.equal(h.r.snapshot().active[0].state,'updating-out');
    assert.equal(lower.props.get('--next-notifier-offset'),'0px','move as soon as upper truly vacant');
    assert.equal(lower.props.get('--next-dance-top'),'105px');
    assert.equal(lower.cardProps.get('right'),'-330px');
    assert.equal(lower.c.notifierMessage,'3');
    assert.ok(lower.cardProps.get('transition').includes('top 250ms'));
    assert.ok(lower.props.get('--next-dance-mask-transition').includes('top 250ms'));
    const travelling=h.rects.at(-1);assert.equal(travelling.length,1);
    assert.equal(travelling[0].y,105);assert.equal(travelling[0].height,192);
    h.advance(100);
    assert.equal(h.r.snapshot().active[0].state,'updating-in','original horizontal phase deadline unchanged');
    assert.equal(lower.c.notifierMessage,'105');assert.equal(lower.cardProps.get('right'),'0px');
    h.advance(175);assert.equal(h.rects.at(-1)[0].height,90,'travel rect retires');
    h.advance(325);assert.equal(h.r.snapshot().active[0].state,'active');
    assert.equal(h.stat.start,2);assert.equal(h.stat.stop,1);assert.equal(h.r.snapshot().queued,0);
    h.stop();assert.equal(h.stat.start,h.stat.stop);
});
test('lower card already exiting moves vertically on actual upper vacancy without reopening or restarting exit',async()=>{
    const h=harness();await flush();h.obs('a','RECORD_STARTED');h.obs('b','INSTANT_REPLAY_STARTED');h.advance(1000);
    h.r.close(h.cells[0].c);h.advance(800);h.r.close(h.cells[1].c);
    h.advance(199);assert.equal(h.cells[1].props.get('--next-notifier-offset'),'102px');
    h.advance(1);assert.equal(h.r.snapshot().active[0].state,'closing');
    assert.equal(h.cells[1].props.get('--next-notifier-offset'),'0px');
    assert.equal(h.cells[1].classes.has('notifier-open'),false);
    assert.equal(h.rects.at(-1)[0].height,192);
    h.advance(799);assert.equal(h.stat.stop,1);
    h.advance(1);assert.equal(h.stat.stop,2);assert.equal(h.r.snapshot().active.length,0);
    assert.deepEqual(h.opened,[7,3]);h.stop();
    for(const side of ['right','left'])assert.ok(manifest.edits.some(e=>e.label==='native notifier '+side+' preserves independent slot glide during normal exit'&&e.replacement.includes('top .25s cubic-bezier(0,0,.2,1)')));
});
test('Statistics uses saved visibility and preserves explicit live settings in native persistence',()=>{
    const load=manifest.edits.find(e=>e.label==='Statistics saved visibility used before startup consumers');
    const save=manifest.edits.find(e=>e.label==='Statistics persists actual HUD visibility');
    const stored={isPerfOverlayVisible:true,isLogging:true,version:3,activeLayout:2};
    const service={isPerfOverlayEnabled:true};let requested=false,visibleSaved=null;
    const ui={savedVisible:()=>requested,saveVisible:value=>visibleSaved=value};
    const loadFn=vm.runInNewContext('(function(Z){return ('+load.replacement+')})',{window:{__nextStatsUi:ui}});
    loadFn.call(service,stored);assert.equal(service.perfmonData.isPerfOverlayVisible,false);assert.equal(service.isPerfOverlayEnabled,false);
    requested=true;loadFn.call(service,stored);assert.equal(service.perfmonData.isPerfOverlayVisible,true);assert.equal(stored.isPerfOverlayVisible,true);assert.equal(service.perfmonData.activeLayout,2);
    let written=null;service.PerfMonStorageKeyName='PerfMonPersistedData';service.dBStore={setItem(key,value){assert.equal(key,'PerfMonPersistedData');written=value;return {subscribe(){}}}};
    const mock=vm.runInNewContext('({'+save.replacement+'(()=>{});}})',{window:{__nextStatsUi:ui}});
    for(const value of [true,false]){service.perfmonData.isPerfOverlayVisible=value;mock.savePersistedData.call(service);assert.equal(written.isPerfOverlayVisible,value);assert.equal(visibleSaved,value);assert.equal(written.activeLayout,2);}
});
test('geometry reads are event-driven; vacancy writes only later occupied slots and repeated same-size updates never remeasure',async()=>{
    const h=harness();await flush();h.native(10);h.native(3);h.native(7);h.advance(1000);
    const counts=()=>h.cells.map(v=>[v.geometryReads.width,v.geometryReads.height]);
    assert.deepEqual(counts(),[[1,1],[1,1],[1,1]]);
    assert.deepEqual(h.cells.map(v=>v.offsetWrites),[['0px'],['102px'],['204px']]);
    h.native(4);h.advance(200);h.native(3);h.advance(400);h.native(6);h.advance(1000);
    assert.deepEqual(counts(),[[1,1],[1,1],[1,1]],'same native size and text changes reuse dimensions');
    h.r.close(h.cells[0].c);h.advance(999);
    assert.deepEqual(h.cells.map(v=>v.offsetWrites),[['0px'],['102px'],['204px']]);
    h.advance(1);
    assert.deepEqual(counts(),[[1,1],[1,1],[1,1]],'true vacancy requires zero geometry reads');
    assert.deepEqual(h.cells.map(v=>v.offsetWrites),[['0px'],['102px','0px'],['204px','102px']]);
    h.resize();assert.deepEqual(counts(),[[1,1],[2,2],[2,2]],'resize remeasures occupied slots once');
    h.cells[1].classes.add('notifier-large');h.native(3);h.advance(800);
    assert.deepEqual(counts(),[[1,1],[3,3],[2,2]],'only native size-changed slot is measured');
    assert.equal(h.cells[2].props.get('--next-notifier-offset'),'121px');
    h.stop();
});
test('preview uses dedicated native catalog, draft-only colors and mode, and avoids real notifications',async()=>{
    const h=harness();await flush();
    const draft={slots:2,animation:'switch',colors:{primary:'#123456',secondary:'#654321',normal:'#abcdef',on:'#ff0000',off:'#0000ff',text:'#ffffff'}};
    assert.equal(h.r.preview('normal',draft),true);
    assert.deepEqual(h.opened,[106]);
    assert.equal(h.cells[0].props.get('--next-notifier-primary'),'#123456');
    assert.equal(h.cells[0].props.get('--next-notifier-icon'),'#abcdef');
    h.advance(1000);assert.equal(h.r.preview('on',draft),true);h.advance(0);
    assert.equal(h.cells[0].props.get('--next-notifier-icon'),'#ff0000');
    assert.equal(h.r.snapshot().active[0].state,'active');
    assert.equal(h.r.preview('off',{...draft,animation:'slide'}),true);h.advance(0);
    assert.equal(h.r.snapshot().active[0].state,'updating-out');
    h.advance(300);assert.equal(h.cells[0].props.get('--next-notifier-icon'),'#0000ff');
    h.advance(600);h.obs('real','RECORD_STARTED');
    assert.equal(h.r.preview('normal',draft),false);
    assert.ok(h.opened.includes(7));assert.equal(h.cells[1].props.has('--next-notifier-primary'),false);
    assert.equal(h.r.preview('bad',draft),false);h.stop();
});
test('native Customize row omits only its divider; inline picker edits validated HSV/hex and preview does not save',async()=>{
    const code=manifest.edits.find(e=>e.label==='owned native Customize Notifier row and child page').replacement;
    const entry=code.slice(0,code.indexOf('let NextCustomizeNotifierPage'));
    assert.ok(!entry.includes('nv-divider'));assert.ok(entry.includes('i.j41(0,"nv-item-button",1)'));
    assert.ok(manifest.edits.some(e=>e.replacement.includes('igo-next-obs-entry')&&e.replacement.includes('nv-divider')));
    const ctx={r:class{bar(){} ngOnInit(){} ngOnDestroy(){}},i:{VBU:v=>v},s:()=>({}),window:{},AbortController};
    for(const name of ['n','a','c','m','Qe','se','Ve','Z','Se','Ce','Be'])ctx[name]={};
    const Page=vm.runInNewContext(code.slice(code.indexOf('let NextCustomizeNotifierPage'),code.indexOf('let yo='))+';NextCustomizeNotifierPage',ctx),page=new Page();
    page.loaded=true;page.alive=true;
    page.togglePicker('on');assert.equal(page.picker,'on');
    page.setHSV('on',0,1,1);assert.equal(page.draft.colors.on,'#FF0000');
    page.hueColor('on',120);assert.equal(page.draft.colors.on,'#00FF00');
    page.pointerColor('on',{currentTarget:{getBoundingClientRect:()=>({left:10,top:10,width:100,height:100}),focus(){}},button:0,clientX:60,clientY:60},true);
    assert.equal(page.draft.colors.on,'#408040');
    let prevented=false;page.keyColor('on',{key:'ArrowUp',shiftKey:true,preventDefault(){prevented=true},stopPropagation(){}});
    assert.equal(prevented,true);assert.equal(page.hsv('on').v,.6);
    assert.equal(page.canSave(),true);assert.equal(page.saved.colors.on,null);
    const seen=[];ctx.window.__nextNativeNotifier={preview:(mode,draft)=>{seen.push([mode,draft]);return true}};
    page.testNotification();page.testNotification();page.testNotification();assert.deepEqual(seen.map(x=>x[0]),['normal','on','off']);
    assert.equal(page.saved.colors.on,null);
    await page.sampleColor('on');assert.match(page.message,/unavailable/);
    ctx.window.EyeDropper=class{async open(){return {sRGBHex:'#123abc'}}};
    await page.sampleColor('on');assert.equal(page.draft.colors.on,'#123ABC');
    ctx.window.EyeDropper=class{async open(){const e=new Error('cancel');e.name='AbortError';throw e}};
    await page.sampleColor('on');assert.equal(page.draft.colors.on,'#123ABC');
    page.undo();assert.equal(page.draft.colors.on,null);assert.equal(page.canSave(),false);
});

test('local native screen picker starts only on explicit selection and cancels matching session when page exits',async()=>{
    const code=manifest.edits.find(e=>e.label==='owned native Customize Notifier row and child page').replacement;
    const session='00000000-0000-4000-8000-000000000001', calls=[];
    const ctx={r:class{bar(){} ngOnInit(){} ngOnDestroy(){}},i:{VBU:v=>v},s:()=>({}),AbortController,window:{
        location:{protocol:'http:',hostname:'localhost',pathname:'/next-overlay/osc/index.html'},
        crypto:{randomUUID:()=>session},fetch:async(url,options)=>{calls.push({url,body:JSON.parse(options.body)});return {ok:true,json:async()=>({status:'selected',hex:'#987654'})}}
    }};
    for(const name of ['n','a','c','m','Qe','se','Ve','Z','Se','Ce','Be'])ctx[name]={};
    const Page=vm.runInNewContext(code.slice(code.indexOf('let NextCustomizeNotifierPage'),code.indexOf('let yo='))+';NextCustomizeNotifierPage',ctx),page=new Page();
    page.loaded=true;page.alive=true;assert.deepEqual(calls,[]);await page.sampleColor('normal');
    assert.equal(page.draft.colors.normal,'#987654');assert.equal(page.saved.colors.normal,null);
    assert.deepEqual(calls,[{url:'/api/notifier/eyedropper',body:{action:'start',id:session}}]);
    ctx.window.fetch=(url,options)=>{const body=JSON.parse(options.body);calls.push({url,body});if(body.action==='cancel')return Promise.resolve({ok:true});return new Promise((_,reject)=>options.signal.addEventListener('abort',()=>{const e=new Error('cancel');e.name='AbortError';reject(e)}))};
    const pending=page.sampleColor('off');page.ngOnDestroy();await pending;
    assert.deepEqual(calls.slice(1).map(x=>x.body),[{action:'start',id:session},{action:'cancel',id:session}]);
    assert.equal(page.draft.colors.off,null);
});

test('Customize layout places Test above colors and keeps color hints and picker animation geometry stable',()=>{
    const code=manifest.edits.find(e=>e.label==='owned native Customize Notifier row and child page').replacement;
    const source=code.slice(code.indexOf('let NextCustomizeNotifierPage'),code.indexOf('let yo='));
    const ctx={r:class{bar(){} ngOnInit(){} ngOnDestroy(){}},i:{VBU:v=>v},s:()=>({}),window:{},AbortController};
    for(const name of ['n','a','c','m','Qe','se','Ve','Z','Se','Ce','Be'])ctx[name]={};
    const Page=vm.runInNewContext(source+';NextCustomizeNotifierPage',ctx),page=new Page();page.loaded=true;
    const template=Page.ɵcmp.template.toString(),css=Page.ɵcmp.styles[0];
    assert.ok(template.indexOf('"Test Notification"')<template.indexOf('"Colors"'));
    assert.ok(template.indexOf('"Reset defaults"')>template.indexOf('"Text"'));
    assert.ok(template.includes('i.Y8G("inert",Rt.picker!=='));
    assert.ok(template.includes('i.AVh("next-notifier-picker-open",Rt.picker==='));
    assert.ok(!template.includes('i.Y8G("hidden",Rt.picker!=='));
    assert.match(css,/grid-template-rows:0fr/);assert.match(css,/grid-template-rows:1fr/);
    assert.match(css,/grid-template-rows .25s cubic-bezier/);assert.match(css,/next-notifier-picker-viewport.*min-height:0;overflow:hidden/);
    assert.match(css,/next-notifier-color-hint.*min-height:18px;line-height:18px/);
    assert.equal(page.colorHint('primary'),'Native theme');page.editColor('primary','#123456');assert.equal(page.colorHint('primary'),'Custom color');
    page.editColor('primary','#12');assert.equal(page.colorHint('primary'),'Enter a valid #RRGGBB.');page.useNativeColor('primary');assert.equal(page.colorHint('primary'),'Native theme');
    page.togglePicker('primary');let focused=false;const target={closest:()=>({previousElementSibling:{previousElementSibling:{querySelector:()=>({focus:()=>focused=true})}}})};
    page.finishPicker('primary',{currentTarget:target});assert.equal(page.picker,null);assert.equal(focused,true);
});

test('Customize Notifier user-facing labels use ordinary hyphen, not long dash',()=>{
    const code=manifest.edits.find(e=>e.label==='owned native Customize Notifier row and child page').replacement;
    for(const name of ['Background - primary','Background - secondary','Icon - normal','Icon - on','Icon - off'])assert.ok(code.includes(name),name);
    assert.ok(!/[\u2013\u2014\u2212]/.test(code));
    const preference=fs.readFileSync(path.join(__dirname,'../Base/Overlay-Base/Settings/Notifications/Customize Notifier/notifier-preferences.js'),'utf8');
    assert.ok(preference.includes('Choose 1-3 slots'));
    assert.ok(!/[\u2013\u2014\u2212]/.test(preference));
});

test('GPU preference and observed runtime use distinct native cards, ignore duplicates and unverified observations',async()=>{
 const h=harness();await flush();
 h.gpu('GpuPreferenceApplied',{eventId:'set1',isSystemDefault:false,adapterName:'Test GPU'});await flush();
 assert.deepEqual(h.opened,[109]);
 h.gpu('GpuPreferenceApplied',{eventId:'set1',isSystemDefault:false,adapterName:'Test GPU'});await flush();assert.deepEqual(h.opened,[109]);
 h.gpu('GpuRuntimeState',{eventId:'unknown',state:'Unknown',pid:42,adapters:[]});
 h.gpu('GpuRuntimeState',{eventId:'inactive',state:'Inactive',pid:42,adapters:[]});await flush();assert.deepEqual(h.opened,[109]);
 h.gpu('GpuRuntimeState',{eventId:'runtime1',state:'Verified',pid:42,adapters:[{adapterId:'A',name:'Test GPU'}]});await flush();assert.deepEqual(h.opened,[109,110]);
 h.gpu('GpuRuntimeState',{eventId:'runtime2',state:'Verified',pid:42,adapters:[{adapterId:'A',name:'Test GPU'}]});await flush();assert.deepEqual(h.opened,[109,110]);
 await h.r.gpuPreferences.set(false);
 h.gpu('GpuPreferenceApplied',{eventId:'set2',isSystemDefault:true,adapterName:''});await flush();assert.deepEqual(h.opened,[109,110]);
 assert.equal(h.r.gpuPreferences.get().enabled,false);
 h.stop();
});


test('GPU native cards have event-driven old dynamic dimensions and cleanly restore normal slots',async()=>{
 const h=harness(1,'switch');await flush();
 h.gpu('GpuPreferenceApplied',{eventId:'wide',isSystemDefault:false,adapterName:'W'.repeat(100)});await flush();
 assert.equal(h.cells[0].classes.has('next-notifier-gpu'),true);
 assert.ok(parseInt(h.cells[0].props.get('--next-gpu-width'))>380);
 h.resize(600);assert.equal(h.cells[0].props.get('--next-gpu-width'),'560px');
 h.resize(1920);assert.ok(parseInt(h.cells[0].props.get('--next-gpu-width'))>380);
 h.advance(1500);h.native(7);h.advance(2000);
 assert.equal(h.cells[0].classes.has('next-notifier-gpu'),false);
 assert.equal(h.cells[0].props.has('--next-gpu-width'),false);h.stop();
});

test('Game Profile notice types are independently enabled and legacy master migrates correctly',async()=>{
 const h=harness();await flush();
 assert.equal(h.r.gpuPreferences.get().events.preference,true);
 await h.r.gpuPreferences.set(false);
 await h.r.gpuPreferences.setEvent('runtime',true);
 const p=h.r.gpuPreferences.get();
 assert.equal(p.enabled,true);assert.equal(p.events.preference,false);assert.equal(p.events.default,false);assert.equal(p.events.runtime,true);
 h.gpu('GpuPreferenceApplied',{eventId:'reject-pref',isSystemDefault:false,adapterName:'Test GPU'});
 h.gpu('GpuPreferenceApplied',{eventId:'reject-default',isSystemDefault:true,adapterName:''});
 h.gpu('GpuRuntimeState',{eventId:'allow-runtime',state:'Verified',pid:44,adapters:[{adapterId:'A',name:'Test GPU'}]});await flush();
 assert.deepEqual(h.opened,[110]);
 await h.r.gpuPreferences.setEvent('default',true);
 h.gpu('GpuPreferenceApplied',{eventId:'allow-default',isSystemDefault:true,adapterName:''});await flush();
 assert.deepEqual(h.opened,[110,109]);assert.equal(h.r.gpuPreferences.get().events.preference,false);
 await h.r.gpuPreferences.setEvent('runtime',false);h.gpu('GpuRuntimeState',{eventId:'reject-runtime',state:'Verified',pid:45,adapters:[{adapterId:'A',name:'Test GPU'}]});await flush();
 assert.deepEqual(h.opened,[110,109]);h.stop();
});
test('Native Notifications keeps category in its only scrolling region, with footer outside',()=>{
 const e=manifest.edits.find(x=>x.label==='Game Profile notification category after native groups');
 assert.ok(e.replacement.includes('i.j41(2,"div",14),i.DNE(3,Fo,2,1,"div",15),i.nrm(4,"igo-next-gpu-notifier-entry"),i.k0s()'));
 const css=manifest.edits.find(x=>x.label==='native Notifications footer anchors after flexible contents').replacement;
 assert.ok(css.includes('next-notifications-scroll'));assert.ok(css.includes('overflow-y:auto'));assert.match(css,/box-sizing:border-box;overflow:visible\}/);assert.ok(css.includes('margin-top:auto'));assert.ok(css.includes('overflow:hidden'));
 const comp=manifest.edits.find(x=>x.label==='owned OBS settings native page and notification entry').replacement;
 for(const k of ['noticePreference','noticeDefault','noticeRuntime','setEvent'])assert.ok(comp.includes(k));
 const locales=require('../Base/Overlay-Base/Game Profiles/game-profile-locales.cjs');
 assert.equal(Object.keys(locales).length,28);for(const l of Object.values(locales))for(const k of ['noticePreference','noticeDefault','noticeRuntime'])assert.ok(l[k]);
});


test('Ontology update notification only for verified applied version, deduplicated',async()=>{
 const h=harness();await flush();
 h.ontology({applied:false,catalogVersion:'1.2.11'});
 h.ontology({applied:true,catalogVersion:'bad'});
 assert.deepEqual(h.opened,[]);
 h.ontology({applied:true,catalogVersion:'1.2.11'});
 h.ontology({applied:true,catalogVersion:'1.2.11'});
 assert.deepEqual(h.opened,[111]);
 h.stop();
});

test('Game Profile Thai glyphs use MiSans only; canvas and CSS agree and remeasure after loading',async()=>{
 const sheet=fs.readFileSync(path.join(__dirname,'../../../Frontend/osc/next-thai-font.css'),'utf8');
 assert.match(sheet,/@font-face\{font-family:NEXT-MiSans-Thai;[^}]*MiSansThai\.ttf[^}]*unicode-range:U\+0E00-0E7F\}/);
 const css=manifest.edits.find(x=>x.label==='native Notifier explicit appearance color overrides').replacement;
 assert.ok(css.includes('font-family:NEXT-MiSans-Thai,Segoe UI,sans-serif;font-size:16px'));
 let loadCount=0,fontLoaded=false,resolveFont;
 const fonts=[],ctx={font:'',measureText(value){fonts.push(this.font);return {width:String(value).length*(fontLoaded?12:9)}}};
 const fake={document:{createElement:()=>({getContext:()=>ctx}),fonts:{load(font,text){
  loadCount++;assert.equal(font,'16px NEXT-MiSans-Thai');assert.match(text,/[\u0e00-\u0e7f]/u);
  return new Promise(resolve=>resolveFont=()=>{fontLoaded=true;resolve([{}])});
 }}}};
 const h=harness(3,'slide',fake);await flush();
 h.gpu('GpuPreferenceApplied',{eventId:'english',isSystemDefault:false,adapterName:'Test GPU'});await flush();
 assert.equal(loadCount,0);
 h.gpu('GpuRuntimeState',{eventId:'thai',state:'Verified',pid:512,adapters:[{adapterId:'A',name:'การ์ดจอ'.repeat(12)}]});await flush();
 assert.equal(loadCount,1);
 const before=parseInt(h.cells[1].props.get('--next-gpu-width'));
 resolveFont();await flush();
 assert.ok(parseInt(h.cells[1].props.get('--next-gpu-width'))>before);
 assert.ok(fonts.every(font=>font.includes('NEXT-MiSans-Thai, Segoe UI, sans-serif')));
 h.stop();
});

test('Container game detection uses exact catalog title, EXE icon and actual OpenShare shortcut without focus duplicates',async()=>{
 const h=harness();await flush();
 const game={status:"matched",pid:42,processCreated:"1234567890",gameId:"test.game",displayName:"Test Catalog Game"};
 const icon={available:true,generation:1,pid:42,processCreated:"1234567890",gameId:"test.game",iconDataUri:"data:image/png;base64,iVBORw0KGgoAAAA"};
 h.gameState({schemaVersion:1,generation:1,foregroundGame:game},icon);await flush();await flush();
 assert.equal(h.gamePayloads.length,1);assert.equal(h.gamePayloads[0].arg1,"Test Catalog Game");assert.equal(h.gamePayloads[0].thumb,icon.iconDataUri);assert.deepEqual(Array.from(h.gamePayloads[0].nextGameShortcut),[18,88]);
 h.gameState({schemaVersion:1,generation:2,foregroundGame:null},null);h.gameState({schemaVersion:1,generation:3,foregroundGame:game},{...icon,generation:3});await flush();assert.equal(h.gamePayloads.length,1);
 h.gameState({schemaVersion:1,generation:4,foregroundGame:{...game,pid:43,processCreated:"1234567891"}},{...icon,generation:4,pid:42});await flush();assert.equal(h.gamePayloads.length,1);
 h.stop();
});

test('Screenshot failed uses one native warning and cancel/invalid events stay silent',async()=>{
 const h=harness();await flush();const id='11111111-2222-4333-8444-555555555555';
 h.gpu('ScreenshotFailed',{eventId:id,outcome:'cancelled'});assert.deepEqual(h.opened,[]);
 h.gpu('ScreenshotFailed',{eventId:'bad',outcome:'monitor_disconnected'});assert.deepEqual(h.opened,[]);
 h.gpu('ScreenshotFailed',{eventId:id,outcome:'monitor_disconnected'});assert.deepEqual(h.opened,[113]);
 h.gpu('ScreenshotFailed',{eventId:id,outcome:'monitor_disconnected'});assert.deepEqual(h.opened,[113]);
 h.stop();
});

test('catalog preference mutes only catalog events and never replays a muted version',async()=>{
 const h=harness();await flush();
 assert.equal(h.r.catalogNotifications.get(),true);
 assert.equal(h.r.catalogNotifications.set(false),true);
 h.ontology({applied:true,catalogVersion:'1.2.12'});
 assert.deepEqual(h.opened,[]);
 h.native(10);assert.deepEqual(h.opened,[10]);
 h.r.catalogNotifications.set(true);
 h.ontology({applied:true,catalogVersion:'1.2.12'});
 assert.deepEqual(h.opened,[10]);
 h.ontology({applied:true,catalogVersion:'1.2.13'});
 assert.deepEqual(h.opened,[10,111]);h.stop();
});