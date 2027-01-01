/* Local NEXT native notifier: coordinates real Angular cards, never constructs toast DOM. */
(function(global){
'use strict';
if(global.__nextNativeNotifier)return;
const maxSlots=3,maxQueued=32;const topMotion='top 250ms cubic-bezier(0,0,.2,1)';
const slots=[],order=[],queue=[];let assignment=0;
let appearance=global.__nextNotifierPreferences?.get()||{slots:3,animation:'slide',colors:{}};
let screenshotQuery=null,screenshotPending=[];
let nativeSub=null,obsQuery=null,baselineReady=false,baselineBusy=false,baselineTimer=null,buffer=[],seen=new Set(),ready=false;
let ontologyQuery=null,ontologyPending=[],gameQuery=null,gamePending=[],gameGeneration=-1;const gameSeen=new Set(),gameInflight=new Set();let gpuQueries=[],gpuBuffer=[],gpuProfilesCache=null,gpuProfilesAt=0;const gpuObserved=new Map();
const gpuKeys=["preference","default","runtime"];let gpuEnabled=true,gpuEvents={preference:true,default:true,runtime:true},gpuLoaded=false,gpuLoading=null,gpuWrite=Promise.resolve();const gpuPending=new Map(),gpuListeners=new Set();
let rectTimer=null,rectLate=null,rectPending=false,rectLast='',rectQueued=null;
const gpuPreferences=Object.freeze({get:()=>({enabled:gpuEnabled,loaded:gpuLoaded,events:{...gpuEvents}}),subscribe(cb){gpuListeners.add(cb);if(gpuLoaded)cb(gpuPreferences.get());return()=>gpuListeners.delete(cb)},ensureLoaded:loadGpuPreferences,set:setGpuPreferences,setEvent:setGpuEvent});
const catalogPreferenceKey='next-ontology-catalog-notifications-v1';
let catalogEnabled=true;
const catalogNotifications=Object.freeze({
 get(){try{const saved=global.localStorage?.getItem(catalogPreferenceKey);if(saved==='false'||saved==='true')catalogEnabled=saved==='true'}catch(_){}return catalogEnabled},
 set(value){if(typeof value!=='boolean')return false;try{global.localStorage?.setItem(catalogPreferenceKey,String(value));catalogEnabled=value;return true}catch(_){return false}}
});
const alt=()=>({useAlternativeMessage:0,useAlternativeIcon:false,useAlternativeIconClass:''});
const obsTypes=Object.freeze({
 RECORD_STARTED:7,RECORD_STOPPED:9,RECORD_PAUSED:101,RECORD_RESUMED:102,
 INSTANT_REPLAY_STARTED:3,INSTANT_REPLAY_STOPPED:4,INSTANT_REPLAY_SAVED:6,
 BROADCAST_STARTED:103,BROADCAST_STOPPED:104
});
const group=event=>event.nextGroup||([3,4,5,6].includes(event.selection)?'native-replay':[7,8,9].includes(event.selection)?'native-record':event.selection===10?'native-screenshot':'native-'+event.selection);
const toggleGroups=new Set(['native-record','native-replay','obs-recording','obs-replay','obs-broadcast']);
const inZone=(c,fn)=>c.nextZone?c.nextZone.run(fn):fn();
const elem=c=>c.el.nativeElement;
const nodes=new WeakMap();
function cachedNode(c,key,selector){
    let cache=nodes.get(c);if(!cache){cache={};nodes.set(c,cache)}
    const old=cache[key];if(old&&old.isConnected!==false)return old;
    return cache[key]=elem(c).querySelector(selector);
}
const card=c=>cachedNode(c,'card','.notifier-black');
const content=c=>cachedNode(c,'content','.notifier-black > .notifier');
const active=()=>order.filter(s=>s.state!=='idle');
const clear=(s,name)=>{if(s[name]!=null){global.clearTimeout(s[name]);s[name]=null}};
function after(s,name,fn,ms){clear(s,name);s[name]=global.setTimeout(()=>{s[name]=null;fn()},ms)}
function canShow(c){try{return c.oscDisplayService.getIsUIAllowed()}catch(_){return false}}
const iconKind=event=>[3,7,102,103,107].includes(event?.selection)?'on':[4,9,101,104,108].includes(event?.selection)?'off':'normal';
function applyColors(s){
    const c=s.c,e=elem(c),p=(s.currentEvent?.nextPreviewAppearance||appearance).colors||{};
    for(const [key,value] of [['primary',p.primary],['secondary',p.secondary],['text',p.text],['icon',p[iconKind(s.currentEvent)]]]){
        const k='--next-notifier-'+key,cls='next-notifier-custom-'+key;
        const next=typeof value==='string'&&/^#[0-9a-fA-F]{6}$/.test(value)?value:null;
        s.appliedColors??={};if(s.appliedColors[key]===next)continue;s.appliedColors[key]=next;
        if(next){e.style.setProperty(k,next);c.renderer.addClass(e,cls);}
        else{e.style.removeProperty(k);c.renderer.removeClass(e,cls);}
    }
}
function paint(s,event){
    s.currentEvent=event;applyColors(s);inZone(s.c,()=>s.c.setupNotifier({...event,flip:false}));
}
function configuredLimit(){return Number.isInteger(appearance.slots)?Math.max(1,Math.min(maxSlots,appearance.slots)):maxSlots}
function applyAppearance(value){
    appearance=value;for(const s of slots)applyColors(s);
    // Preserve active horizontal phases. Retire only excess bottom slots
    // once their current animation has reached a safe parked boundary.
    const excess=active().slice(configuredLimit());
    for(const s of slots)s.retiring=excess.includes(s);
    for(const s of excess)if(s.state==='active'&&s.settle==null&&s.updateStart==null){s.pending=null;s.deferred=null;close(s.c);}
    drain();
}
// Old adapter geometry: measure translated title + subtitle with one reusable
// canvas, and constrain to the available viewport without polling.
let gpuMeasureContext,gpuThaiFontLoad;
const gpuFontFamily='NEXT-MiSans-Thai, Segoe UI, sans-serif';
function ensureGpuThaiFont(text){
 // CSS uses a Thai-only unicode range, so Segoe UI remains the Latin fallback.
 if(!/[\u0e00-\u0e7f]/u.test(text)||gpuThaiFontLoad||!global.document?.fonts?.load)return;
 // One event-driven load, then remeasure active cards with the real font.
 // No polling or layout work for non-Thai messages.
 gpuThaiFontLoad=global.document.fonts.load('16px NEXT-MiSans-Thai','ภาษาไทย')
  .then(faces=>{if(faces.length){for(const s of active())configureGpuGeometry(s);layout(null,true)}})
  .catch(()=>{});
}
function configureGpuGeometry(s){
 const c=s.c,e=elem(c);if(!c.nextGpuCard){if(s.gpuWidth!==undefined){c.renderer.removeClass(e,'next-notifier-gpu');e.style.removeProperty('--next-gpu-width');cachedNode(c,'text','.notifier-text')?.removeAttribute?.('title');delete s.gpuWidth;}return;}
 cachedNode(c,'text','.notifier-text')?.setAttribute?.('title',[c.notifierMessage,c.nextGpuSubtext].filter(Boolean).join('\n'));
 if(gpuMeasureContext===undefined){try{gpuMeasureContext=global.document.createElement('canvas').getContext('2d')}catch(_){gpuMeasureContext=null}}
 const measure=(value,size)=>{if(gpuMeasureContext){gpuMeasureContext.font=size+'px '+gpuFontFamily;return gpuMeasureContext.measureText(value||'').width}return String(value||'').length*size*.6};
 ensureGpuThaiFont(String(c.notifierMessage||'')+' '+String(c.nextGpuSubtext||''));
 const limit=Math.max(1,global.innerWidth-40),desired=Math.ceil(Math.max(measure(c.notifierMessage,16),measure(c.nextGpuSubtext,14))+124),width=Math.max(Math.min(380,limit),Math.min(desired,limit));
 if(s.gpuWidth!==width){c.renderer.addClass(e,'next-notifier-gpu');e.style.setProperty('--next-gpu-width',width+'px');s.gpuWidth=width;}
}
function sizeKey(s){const e=elem(s.c);return (e.classList.contains('notifier-tall')?'tall':e.classList.contains('notifier-large')?'large':'small')+'|'+!!s.c.tvMode+'|'+global.innerWidth+'x'+global.innerHeight+'|'+(s.gpuWidth||'')}
function measure(s){
    const n=card(s.c);if(!n)return null;
    let width=n.offsetWidth,height=n.offsetHeight;
    if(!width||!height){const b=n.getBoundingClientRect();width=width||b.width||b.right-b.left;height=height||b.height||b.bottom-b.top;}
    return s.geometry={width,height,key:sizeKey(s)};
}
function layout(changed=null,force=false){
    // Batch geometry reads ahead of style writes; never force one layout
    // per slot just because another slot's offset was updated.
    const rows=active().map(s=>{
        const e=elem(s.c),base=e.classList.contains('notifier-large')||e.classList.contains('notifier-tall')?90:105;
        return {s,e,base,geometry:force||s===changed||!s.geometry?measure(s):s.geometry};
    });
    let y=null;
    for(const {s,e,base,geometry} of rows){
        if(y===null)y=base;
        if(s.state!=='entering'&&Number.isFinite(s.layoutY)&&s.layoutY!==y){
            const old=s.compactRange||{min:s.layoutY,max:s.layoutY};
            s.compactRange={min:Math.min(old.min,s.layoutY,y),max:Math.max(old.max,s.layoutY,y)};
            after(s,'compact',()=>{s.compactRange=null;scheduleRects()},275);
        }
        const offset=y-base;
        if(s.layoutY!==y||s.layoutOffset!==offset){
            s.layoutY=y;s.layoutOffset=offset;e.style.setProperty('--next-notifier-offset',String(offset)+'px');
            if(s.danceSide)e.style.setProperty('--next-dance-top',y+'px');
        }
        y+=(geometry?.height||(s.c.tvMode?250:150))+12;
    }
    scheduleRects();
}
function scheduleRects(){
    if(rectTimer!==null)global.clearTimeout(rectTimer);
    rectTimer=global.setTimeout(()=>{rectTimer=null;syncRects()},0);
    if(rectLate!==null)global.clearTimeout(rectLate);
    rectLate=global.setTimeout(()=>{rectLate=null;syncRects()},1050);
}
function syncRects(){
    if(typeof global.cefQuery!=='function')return;
    const r=[];
    for(const s of active()){
        // Publish intended native content bounds immediately, even while the
        // slide/flip clips the DOM rectangle. Keep the bounds through slide-out
        // so the Host cannot hide the final visible frame prematurely.
        const geometry=s.geometry||measure(s);if(!geometry)continue;
        const {width,height}=geometry;
        const left=s.c.isRTLLayout?0:global.innerWidth-width;
        const top=Number.isFinite(s.layoutY)?s.layoutY:card(s.c).getBoundingClientRect().top;
        const travel=s.compactRange||{min:top,max:top};
        const x=Math.max(0,left),y=Math.max(0,travel.min),right=Math.min(global.innerWidth,left+width),bottom=Math.min(global.innerHeight,travel.max+height);
        if(right>x&&bottom>y)r.push({x:Math.round(x),y:Math.round(y),width:Math.round(right-x),height:Math.round(bottom-y)});
    }
    const sig=JSON.stringify(r);
    if(rectPending){rectQueued={sig,r};return}
    if(sig===rectLast)return;
    sendRects(sig,r);
}
function sendRects(sig,r){
    rectPending=true;
    const done=ok=>{rectPending=false;rectLast=ok?sig:'';const q=rectQueued;rectQueued=null;if(q&&q.sig!==rectLast)sendRects(q.sig,q.r)};
    try{global.cefQuery({request:JSON.stringify({command:'QUERY_OSC_SET_NOTIFIER_RECTS',displayRects:r}),onSuccess:()=>done(true),onFailure:()=>done(false)})}catch(_){done(false)}
}
function cancelReplaceExit(s){
    clear(s,'danceIn');clear(s,'danceFade');
    clear(s,'replaceExit');
    if(s.exitListener){
        s.exitListener.node?.removeEventListener?.('transitionend',s.exitListener.fn);
        s.exitListener=null;
    }
}
function afterDance(s,name,node,property,target,ms,fn){
    // The legacy timing is the nominal duration. If CEF has not visually
    // finished at that boundary, wait for the matching transitionend;
    // only use a bounded fallback for a renderer that omits the event.
    after(s,name,()=>{
        let done=()=>{if(s.exitListener){node.removeEventListener('transitionend',s.exitListener.fn);s.exitListener=null;}clear(s,name);fn()};
        let actual=null;
        try{actual=global.getComputedStyle?.(node).getPropertyValue(property)}catch(_){}
        if(actual==null||Math.abs(parseFloat(actual)-parseFloat(target))<.5){done();return;}
        const onEnd=e=>{if(e.target===node&&e.propertyName===property)done()};
        s.exitListener={node,fn:onEnd};
        node.addEventListener('transitionend',onEnd);after(s,name,done,150);
    },ms);
}
function clearDance(s){
    cancelReplaceExit(s);
    const c=s.c,e=elem(c),n=card(c),r=content(c);
    if(!s.danceSide)return;
    for(const k of ['transition',s.danceSide])n?.style.removeProperty(k);
    for(const k of ['transition','opacity'])r?.style.removeProperty(k);
    c.renderer.removeClass(e,'next-notifier-dance');c.renderer.removeClass(e,'next-notifier-black-motion');
    for(const k of ['width','height','top','left','right','content','mask-right','mask-left','mask-transition','displacement','shadow'])e.style.removeProperty('--next-dance-'+k);
    s.danceSide=null;
}
function parkGreen(s){
    const c=s.c,e=elem(c),geometry=s.geometry||measure(s);
    e.style.setProperty('--next-dance-width',geometry.width+'px');
    e.style.setProperty('--next-dance-height',geometry.height+'px');
    e.style.setProperty('--next-dance-top',s.layoutY+'px');
    e.style.setProperty('--next-dance-right',c.isRTLLayout?'auto':'0px');
    e.style.setProperty('--next-dance-left',c.isRTLLayout?'0px':'auto');
    e.style.setProperty('--next-dance-content','""');
    // Black uses a translucent native background. Reveal only green pixels
    // not covered by its moving edge; the native black alpha stays intact.
    // One pixel overlaps only the opaque native 5px stripe, preventing an antialias seam.
    const inset='calc(100% - var(--next-dance-displacement,0px) - 1px)';
    e.style.setProperty('--next-dance-mask-right',c.isRTLLayout?'0px':inset);
    e.style.setProperty('--next-dance-mask-left',c.isRTLLayout?inset:'0px');
    c.renderer.addClass(e,'next-notifier-dance');
}
function maskGreen(s,displacement,motion='none'){
    const e=elem(s.c);
    if(motion!=='none'){
        // The composite (parked green + moving black) occupies the same
        // outer silhouette throughout the dance. Preserve the *computed*
        // native material shadow on that silhouette below both panels,
        // instead of allowing the moving black edge to shade green.
        if(!e.classList.contains('next-notifier-black-motion')){
            let shadow='none';
            try{shadow=global.getComputedStyle?.(card(s.c)).boxShadow||'none'}catch(_){}
            e.style.setProperty('--next-dance-shadow',shadow);
        }
        s.c.renderer.addClass(e,'next-notifier-black-motion');
    }
    e.style.setProperty('--next-dance-mask-transition',motion==='none'?topMotion:motion+','+topMotion);
    e.style.setProperty('--next-dance-displacement',displacement);
}
function scheduleExpire(s,seconds){after(s,'expire',()=>close(s.c),(seconds+2)*1000)}
function prepareOpen(c){
    const s=slots.find(v=>v.c===c);
    if(!s)return;
    // Native setup has already selected small/large/tall while the open
    // class is absent. Set the final stack offset before horizontal entry
    // and flush style/layout, so native top compaction cannot animate entry.
    configureGpuGeometry(s);
    const n=card(c);
    if(s.state==='entering')n?.style.setProperty('transition','none');
    if(s.state==='entering'||s.geometry?.key!==sizeKey(s)){layout(s);n?.getBoundingClientRect();}
    if(s.state==='entering')n?.style.removeProperty('transition');
}
function opened(c,protectedWarning){
    const s=slots.find(v=>v.c===c);if(!s)return;
    if(s.state==='updating-in'||s.state==='switching'){s.danceExpiry=protectedWarning?2*c.countDownStart:c.countDownStart;return;}
    s.counted=true;s.state='active';s.openedAt=Date.now();
    after(s,'settle',()=>{if(s.retiring&&s.state==='active'&&s.updateStart==null)close(s.c);else drain()},1000);
    scheduleExpire(s,protectedWarning?2*c.countDownStart:c.countDownStart);
    scheduleRects();
}
function release(s){
    if(s.counted){
        s.counted=false;
        try{s.c.oscDisplayService.setNotificationStop();s.c.oscDisplayService.closeNonInteractiveOSC()}catch(_){}
    }
}
function finishClose(s){
    clear(s,'settle');clear(s,'compact');s.compactRange=null;s.layoutY=null;s.layoutOffset=null;s.geometry=null;clearDance(s);release(s);s.state='idle';s.group=null;s.pending=null;s.replacing=false;s.deferred=null;s.currentEvent=null;s.retiring=false;
    const i=order.indexOf(s);if(i>=0)order.splice(i,1);
    elem(s.c).style.removeProperty('--next-notifier-offset');layout();drain();
}
function close(c){
    const s=slots.find(v=>v.c===c);if(!s||s.state==='idle'||s.state==='closing')return;
    clear(s,'expire');clear(s,'settle');clear(s,'updateStart');clearDance(s);
    if(s.pending&&!s.retiring){enqueue(s.pending);}s.pending=null;
    if(s.deferred&&!s.retiring){enqueue(s.deferred);}s.deferred=null;
    s.state='closing';
    inZone(c,()=>{c.isOpen=false;c.doFlip=false;c.renderer.removeClass(elem(c),'notifier-flip');c.renderer.removeClass(elem(c),c.isRTLLayout?'notifier-open-rtl':'notifier-open')});
    scheduleRects();
    after(s,'exit',()=>finishClose(s),1000);
}
function allowed(event){
    return (!event.nextOntologyVersion||catalogNotifications.get())&&(!event.nextObsSelection||global.__nextObsPreferences?.allows(event.nextObsSelection)===true)&&(!event.nextGpu||gpuLoaded&&(gpuPending??gpuEnabled));
}
function reuseSlot(c){
    const s=slots.find(v=>v.c===c);
    return !!s&&s.counted&&(s.state==='updating-in'||s.state==='switching');
}
function replaceContent(s,event){
    const c=s.c;if(s.retiring)return;
    if((event.nextPreviewAppearance||appearance).animation==='switch'&&s.state.startsWith('updating-')){s.deferred=event;return;}
    s.pending=event;
    // Incoming black motion is never restarted. Its rider remains hidden,
    // so new events can immediately update the native fields without a flash.
    if(s.state==='updating-in'){
        if(allowed(event)){
            try{paint(s,event);parkGreen(s);s.pending=null;s.lastIncomingUpdateAt=Date.now();}
            catch(_){clearDance(s);close(c);}
        }
        return;
    }
    if(s.state==='updating-fade'||s.state==='updating-wait'){
        // Black is parked now. Suppress only the stale rider fade and repeat
        // the black motion, keeping one latest state rather than a queue.
        clearDance(s);s.state='active';
        const r=content(c);r?.style.setProperty('transition','none');r?.style.setProperty('opacity','0');
    }
    if(s.state==='updating-out'||s.updateStart!=null)return;
    clear(s,'expire');
    after(s,'updateStart',()=>{
        if(s.state!=='active'||!s.pending)return;
        if(!allowed(s.pending)){s.pending=null;if(s.replacing)close(c);else{scheduleExpire(s,c.countDownStart);drain();}return;}
        if((s.pending.nextPreviewAppearance||appearance).animation==='switch'){
            const next=s.pending;s.pending=null;s.replacing=false;s.state='switching';
            try{paint(s,next);}catch(_){close(c);return;}
            s.state='active';scheduleRects();
            if(s.retiring){close(c);return;}
            scheduleExpire(s,s.danceExpiry||c.countDownStart);drain();return;
        }
        const n=card(c),r=content(c);
        if(!n||!r){s.pending=null;if(s.replacing)close(c);else{scheduleExpire(s,c.countDownStart);drain();}return;}
        s.state='updating-out';s.lastIncomingUpdateAt=null;s.danceSide=c.isRTLLayout?'left':'right';
        const side=s.danceSide,ease='cubic-bezier(0.215,0.61,0.355,1)';
        const distance=()=>((s.geometry||measure(s)).width+30);
        const offstage=()=>'-'+distance()+'px';
        // Legacy notifier danceToast: the native green accent remains parked
        // behind the black panel. Only black moves; its rider is hidden.
        parkGreen(s);
        maskGreen(s,'0px');n.getBoundingClientRect();
        r.style.setProperty('transition','none');r.style.setProperty('opacity','0');
        maskGreen(s,distance()+'px','clip-path 300ms '+ease);
        n.style.setProperty('transition',side+' 300ms '+ease+','+topMotion);
        n.style.setProperty(side,offstage());
        afterDance(s,'replaceExit',n,side,offstage(),300,()=>{
            if(s.state!=='updating-out')return;
            const next=s.pending;s.pending=null;
            if(!next||!allowed(next)){clearDance(s);close(c);return;}
            s.replacing=false;s.state='updating-in';
            // The outgoing panel is fully offstage; keep it there while
            // Angular updates its native message, glyph/image and sizing.
            n.style.setProperty('transition',topMotion);n.style.setProperty(side,offstage());
            n.getBoundingClientRect();
            try{paint(s,next);}
            catch(_){clearDance(s);close(c);return;}
            if(s.state!=='updating-in')return;
                    parkGreen(s);
            // Mask follows the measured offstage distance with the exact
            // same easing as black. A percentage inset remains aligned if
            // Angular changes the width while incoming content is hidden.
            maskGreen(s,distance()+'px');n.style.setProperty(side,offstage());
            n.getBoundingClientRect();
            maskGreen(s,'0px','clip-path 300ms '+ease);
            n.style.setProperty('transition',side+' 300ms '+ease+','+topMotion);
            n.style.setProperty(side,'0px');
            afterDance(s,'danceIn',n,side,'0px',300,()=>{
                if(s.state!=='updating-in')return;
                // Restore the untouched native material shadow as soon as black is parked.
                c.renderer.removeClass(elem(c),'next-notifier-black-motion');
                s.pending=null;
                // When spam lands near the end of return, keep the rider
                // hidden for at most its native reveal interval. Another
                // event starts the next black dance without flashing text.
                const reveal=()=>{
                    s.state='updating-fade';
                    r.style.setProperty('transition','opacity 200ms');r.style.setProperty('opacity','1');
                    afterDance(s,'danceFade',r,'opacity','1',200,()=>{
                        if(s.state!=='updating-fade')return;
                        clearDance(s);s.state='active';scheduleRects();
                        if(s.retiring){s.pending=null;s.deferred=null;close(c);return;}
                        if(s.deferred){const next=s.deferred;s.deferred=null;if(allowed(next)){reserveReplacement(s,next);return;}}
                        const pending=s.pending;s.pending=null;
                        if(pending&&allowed(pending))replaceContent(s,pending);
                        else{scheduleExpire(s,s.danceExpiry||c.countDownStart);drain();}
                    });
                };
                const quiet=s.lastIncomingUpdateAt==null?0:Math.max(0,s.lastIncomingUpdateAt+200-Date.now());
                if(quiet){s.state='updating-wait';after(s,'danceFade',reveal,quiet);}
                else reveal();
            });
        },300);
    },Math.max(0,s.openedAt+1000-Date.now()));
}
function enqueue(event){
    const k=group(event),index=queue.findIndex(v=>group(v)===k);
    if(index>=0){queue[index]=event;return true}
    if(queue.length>=maxQueued)return false;
    queue.push(event);return true;
}
function dispatch(event){
    if(!event||!Number.isInteger(event.selection)||!allowed(event))return;
    if(event.selection===0){queue.length=0;for(const s of active()){s.pending=null;s.deferred=null;close(s.c)}return}
    if(!slots.some(s=>canShow(s.c)))return;
    const k=group(event);
    const deferred=order.find(s=>s.deferred&&group(s.deferred)===k&&!s.retiring);
    if(deferred){deferred.deferred=event;return}
    const existing=order.find(s=>s.group===k&&s.state!=='closing'&&!s.retiring);
    if(existing){
        const queued=queue.findIndex(v=>group(v)===k);if(queued>=0)queue.splice(queued,1);
        replaceContent(existing,event);return;
    }
    enqueue(event);drain();
}
function preview(mode,draft){
    const selection={normal:106,on:107,off:108}[mode];
    if(!selection||!draft||![1,2,3].includes(draft.slots)||!["slide","switch"].includes(draft.animation)||!draft.colors||!ready||!slots.some(s=>canShow(s.c)))return false;
    if(order.some(s=>s.group!=="next-preview"||s.state==="closing")||queue.some(e=>group(e)!=="next-preview"))return false;
    const colors={};for(const key of ["primary","secondary","normal","on","off","text"]){const v=draft.colors[key];if(v!==null&&!(typeof v==="string"&&/^#[0-9a-f]{6}$/i.test(v)))return false;colors[key]=v}
    dispatch({selection,arg1:"",arg2:"",thumb:"",flip:false,alternateNotificationData:alt(),nextGroup:"next-preview",nextPreviewAppearance:{animation:draft.animation,colors}});return true;
}
function openNew(s,event){
    s.group=group(event);s.assignedAt=++assignment;s.replacing=false;s.retiring=false;s.state='entering';order.push(s);
    try{paint(s,event);if(s.state==='entering'){s.state='idle';s.group=null;order.splice(order.indexOf(s),1)}}catch(_){release(s);s.state='idle';s.group=null;const i=order.indexOf(s);if(i>=0)order.splice(i,1)}
    if(s.state==='idle')layout();
}
function eligibleStatic(s){
    return s.state==='active'&&!s.retiring&&!s.deferred&&!toggleGroups.has(s.group)&&canShow(s.c)&&
        s.updateStart==null&&!s.pending&&Date.now()>=s.openedAt+1000;
}
function reserveReplacement(s,event){
    if(!allowed(event)||s.retiring)return;
    // Different-group changes never interrupt moving black/fading content.
    // Latest unmatched payload is one per target, not an overflow queue.
    if(s.state.startsWith('updating-')||s.state==='switching'){
        s.deferred=event;return;
    }
    s.group=group(event);s.assignedAt=++assignment;s.replacing=true;replaceContent(s,event);
}
function drain(){
    while(queue.length){
        const event=queue[0];
        if(!allowed(event)){queue.shift();continue}
        const k=group(event),existing=order.find(s=>s.group===k&&s.state!=='closing'&&!s.retiring);
        if(existing){queue.shift();replaceContent(existing,event);continue}
        if(order.some(s=>s.state==='closing'||s.retiring))return;
        const limit=configuredLimit();
        if(active().length<limit){
            const free=slots.find(s=>s.state==='idle'&&canShow(s.c));
            if(free){queue.shift();openNew(free,event);continue}
            return;
        }

        let oldest=null;
        for(const s of order)if(eligibleStatic(s)&&(!oldest||s.assignedAt<oldest.assignedAt))oldest=s;
        // FIFO visual placement; prefer oldest settled one-shot static, else
        // replace exactly the bottom-most currently configured visual slot.
        const bottom=order[limit-1];
        // An entering static keeps its FIFO priority. A reserved bottom
        // replacement can still accept the latest payload before it starts.
        if(!oldest&&!order.every(s=>toggleGroups.has(s.group)||s===bottom&&s.replacing&&toggleGroups.has(group(s.currentEvent))))return;
        const target=oldest||bottom;if(!target)return;
        queue.shift();reserveReplacement(target,event);
    }
}

function normalizeGpuEvents(values){const legacy=typeof values?.gpuNotifications==="boolean"?values.gpuNotifications:true,stored=values?.gpuNotificationEvents;return Object.fromEntries(gpuKeys.map(k=>[k,typeof stored?.[k]==="boolean"?stored[k]:legacy]))}
function publishGpuPreferences(values){gpuEvents=normalizeGpuEvents(values);gpuEnabled=gpuKeys.some(k=>gpuEvents[k]);gpuLoaded=true;for(const cb of gpuListeners){try{cb(gpuPreferences.get())}catch(_){}}}
async function gpuDoc(){const r=await global.fetch("/api/overlay-data",{cache:"no-store"});if(!r.ok)throw Error("GPU preferences unavailable");const d=await r.json();if(!Number.isSafeInteger(d.revision)||!d.values||typeof d.values!=="object")throw Error("Invalid GPU preference store");return d}
function loadGpuPreferences(){if(gpuLoaded)return Promise.resolve(true);if(!gpuLoading)gpuLoading=gpuDoc().then(d=>{publishGpuPreferences(d.values);return true},()=>false).finally(()=>gpuLoading=null);return gpuLoading}
function setGpuPreferences(enabled){if(typeof enabled!=="boolean")return Promise.reject(Error("Invalid GPU notification preference"));return writeGpuEvents(Object.fromEntries(gpuKeys.map(k=>[k,enabled])))}
function setGpuEvent(key,enabled){if(!gpuKeys.includes(key)||typeof enabled!=="boolean")return Promise.reject(Error("Invalid GPU notification preference"));return writeGpuEvents({[key]:enabled})}
function writeGpuEvents(changes){const ticket={};for(const [k,v] of Object.entries(changes))gpuPending.set(k,{value:v,ticket});const task=gpuWrite.then(async()=>{for(let i=0;i<3;i++){const d=await gpuDoc(),events={...normalizeGpuEvents(d.values),...changes},r=await global.fetch("/api/overlay-data",{method:"PATCH",headers:{"Content-Type":"application/json"},body:JSON.stringify({expectedRevision:d.revision,patch:{gpuNotifications:gpuKeys.some(k=>events[k]),gpuNotificationEvents:events}})});if(r.status===409)continue;if(!r.ok)throw Error("GPU preference save failed");const saved=await r.json();if(!gpuKeys.every(k=>typeof saved.values?.gpuNotificationEvents?.[k]==="boolean"))throw Error("Invalid saved preference");publishGpuPreferences(saved.values);return gpuPreferences.get()}throw Error("GPU preference conflict")}).finally(()=>{for(const k of Object.keys(changes))if(gpuPending.get(k)?.ticket===ticket)gpuPending.delete(k)});gpuWrite=task.catch(()=>{});return task}
function gpuAllows(event,kind){const key=kind==="runtime"?"runtime":event.isSystemDefault?"default":"preference";return gpuPending.get(key)?.value??gpuEvents[key]}
const clean=(v,max=128)=>typeof v==="string"?v.replace(/[\u0000-\u001f\u007f]/g,"").trim().slice(0,max):"";
const exeName=v=>String(v||"").split(/[\\/]/).pop().replace(/\.exe$/i,"");
const sameExe=(a,b)=>typeof a==="string"&&typeof b==="string"&&a.toLowerCase()===b.toLowerCase();
const iconOnly=v=>typeof v==="string"&&v.length<=1024*1024&&/^data:image\/png;base64,iVBORw0KGgo[A-Za-z0-9+/=]*$/.test(v)?v:"";
function validGpu(event,kind){
 if(!event||event.schemaVersion!==1||!clean(event.eventId,64)||typeof event.exePath!=="string"||event.exePath.length>512||!/^[a-z]:[\\/].+\.exe$/i.test(event.exePath))return false;
 const ts=Date.parse(kind==="preference"?event.appliedUtc:event.windowStartUtc);
 if(!Number.isFinite(ts)||Math.abs(Date.now()-ts)>120000)return false;
 if(kind==="preference")return typeof event.isSystemDefault==="boolean"&&(event.isSystemDefault||!!clean(event.adapterName,256));
 return ["Verified","Inactive","Unknown","MultipleAdapters"].includes(event.state);
}
async function getGpuProfiles(){
 if(gpuProfilesCache&&Date.now()-gpuProfilesAt<1500)return gpuProfilesCache;
 gpuProfilesAt=Date.now();
 gpuProfilesCache=global.fetch("/Duluka/v1/gpu/profiles",{cache:"no-store",headers:{"X-NEXT-Game-Profile":"1"}}).then(async r=>{if(!r.ok)throw Error();const j=await r.json();return Array.isArray(j.profiles)?j.profiles:[]}).catch(()=>[]);
 return gpuProfilesCache;
}
async function deliverGpu(event,kind){
 if(!gpuLoaded){if(gpuBuffer.length<64)gpuBuffer.push({event,kind});loadGpuPreferences().then(ok=>{if(ok)flushGpu()});return}
 if(!gpuAllows(event,kind)||!remember("gpu:"+kind+":"+event.eventId))return;
 if(kind==="runtime"&&(event.state!=="Verified"||!Number.isSafeInteger(event.pid)||event.pid<=0||!Array.isArray(event.adapters)||event.adapters.length!==1||!clean(event.adapters[0]?.name,256)))return;
 const rows=await getGpuProfiles(),profile=rows.find(row=>sameExe(row.exePath,event.exePath));
 if(!ready||!gpuAllows(event,kind))return;
 // Observed runtime alerts are only for actual saved Game Profiles. Preference
 // reset may delete a profile; keep the authenticated publisher's display name.
 if(kind==="runtime"&&!profile)return;
 const name=clean(profile?.name)||clean(event.displayName)||exeName(event.exePath);
 const gpu=kind==="runtime"?clean(event.adapters[0].name,256):event.isSystemDefault?"nextGameProfiles.systemDefault":clean(event.adapterName,256);
 if(!name||!gpu)return;
 if(kind==="runtime"){
  const identity=event.exePath.toLowerCase()+":"+event.pid,adapter=clean(event.adapters[0].adapterId,128)||gpu;
  if(gpuObserved.get(identity)===adapter)return;
  gpuObserved.set(identity,adapter);if(gpuObserved.size>256)gpuObserved.delete(gpuObserved.keys().next().value);
 }
 dispatch({selection:kind==="runtime"?110:109,arg1:name,arg2:gpu,thumb:iconOnly(profile?.iconDataUri),flip:false,alternateNotificationData:alt(),nextGroup:"gpu-"+kind+":"+event.exePath.toLowerCase(),nextGpu:true,nextGpuDefault:kind==='preference'&&event.isSystemDefault,nextGpuAdapter:kind==='runtime'?gpu:clean(event.adapterName,256)});
}
function flushGpu(){if(!baselineReady||!gpuLoaded)return;const items=gpuBuffer;gpuBuffer=[];items.forEach(({event,kind})=>deliverGpu(event,kind))}
function acceptGpu(raw,kind){
 let event;try{event=JSON.parse(raw)}catch(_){return}
 if(!validGpu(event,kind))return;
 if(!baselineReady||!gpuLoaded){if(gpuBuffer.length<64)gpuBuffer.push({event,kind});if(baselineReady)loadGpuPreferences().then(ok=>{if(ok)flushGpu()});return}
 deliverGpu(event,kind);
}

function remember(id){if(seen.has(id))return false;seen.add(id);if(seen.size>1024)seen.delete(seen.values().next().value);return true}
function deliverObs(event){
    const p=global.__nextObsPreferences;
    if(!p?.isLoaded()){if(buffer.length<128)buffer.push(event);p?.ensureLoaded().then(ok=>{if(ok)flush()});return}
    if(!remember(event.eventId)||!p.allows(event.selection))return;
    const selection=event.selection==='INSTANT_REPLAY_SAVED'&&(event.durationUnavailable===true||!Number.isFinite(event.arg1)||!Number.isFinite(event.arg2))?105:obsTypes[event.selection];
    const family=event.selection.startsWith('RECORD_')?'recording':event.selection.startsWith('INSTANT_REPLAY_')?'replay':'broadcast';
    dispatch({selection,arg1:Number.isFinite(event.arg1)?event.arg1:'',arg2:Number.isFinite(event.arg2)?event.arg2:'',thumb:'',flip:false,alternateNotificationData:alt(),nextGroup:'obs-'+family,nextObsSelection:event.selection});
}
function flush(){
    if(!baselineReady||!global.__nextObsPreferences?.isLoaded())return;
    const pending=buffer;buffer=[];pending.forEach(deliverObs);
}
function acceptObs(raw){
    let event;try{event=JSON.parse(raw)}catch(_){return}
    if(!event||!Object.hasOwn(obsTypes,event.selection)||typeof event.eventId!=='string'||!event.eventId||event.eventId.length>128)return;
    if(!baselineReady||!global.__nextObsPreferences?.isLoaded()){
        if(buffer.length<128)buffer.push(event);
        if(baselineReady)global.__nextObsPreferences?.ensureLoaded().then(ok=>{if(ok)flush()});
    }else deliverObs(event);
}
function validScreenshotFailure(event){return event&&typeof event.eventId==='string'&&/^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i.test(event.eventId)&&['monitor_disconnected','no_frame','protected_content','unavailable','failed','busy'].includes(event.outcome)}
function deliverScreenshotFailure(event){if(!remember('screenshot:'+event.eventId))return;dispatch({selection:113,arg1:'',arg2:'',thumb:'',flip:false,alternateNotificationData:alt(),nextGroup:'next-screenshot-failed:'+event.eventId,nextScreenshotFailure:event.outcome})}
function acceptScreenshotFailure(raw){let event;try{event=JSON.parse(raw)}catch(_){return}if(!validScreenshotFailure(event))return;if(!baselineReady){if(screenshotPending.length<32)screenshotPending.push(event);return}deliverScreenshotFailure(event)}
function validOntologyUpdate(event){return event?.applied===true&&typeof event.catalogVersion==='string'&&/^\d{1,10}\.\d{1,10}\.\d{1,10}$/.test(event.catalogVersion)}
function acceptOntologyUpdate(raw){
    let event;try{event=JSON.parse(raw)}catch(_){return}
    if(!validOntologyUpdate(event))return;
    if(!baselineReady){if(ontologyPending.length<32)ontologyPending.push(event);return}
    deliverOntologyUpdate(event);
}
function deliverOntologyUpdate(event){
    if(!remember('ontology:'+event.catalogVersion))return;
    dispatch({selection:111,arg1:event.catalogVersion,arg2:'',thumb:'',flip:false,alternateNotificationData:alt(),nextGroup:'next-ontology-update',nextOntologyVersion:event.catalogVersion});
}
function validGameState(state){
 if(state?.schemaVersion!==1||!Number.isSafeInteger(state.generation)||state.generation<0)return false;
 const game=state.foregroundGame;
 if(game===null)return true;
 return game?.status==="matched"&&Number.isSafeInteger(game.pid)&&game.pid>0&&typeof game.processCreated==="string"&&/^\d{1,20}$/.test(game.processCreated)&&!!clean(game.gameId,128)&&!!clean(game.displayName,256);
}
function gameInstance(game){return game.pid+":"+game.processCreated+":"+game.gameId}
function restoreGameSeen(){gameSeen.clear();try{const keys=JSON.parse(global.localStorage?.getItem("next-game-openshare-seen-v1")||"[]");if(Array.isArray(keys))for(const key of keys.slice(-128))if(typeof key==="string"&&key.length<=200)gameSeen.add(key)}catch(_){}}
function rememberGame(key){gameSeen.add(key);while(gameSeen.size>128)gameSeen.delete(gameSeen.values().next().value);try{global.localStorage?.setItem("next-game-openshare-seen-v1",JSON.stringify([...gameSeen]))}catch(_){}}
async function deliverGame(state){
 const game=state.foregroundGame;if(!game||!ready||state.generation<gameGeneration)return;
 const key=gameInstance(game);if(gameSeen.has(key)||gameInflight.has(key))return;gameInflight.add(key);
 try{
  const [icon,hotkeys]=await Promise.all([
   global.fetch("/api/ontology/icon",{cache:"no-store"}).then(r=>r.ok?r.json():null).catch(()=>null),
   global.fetch("/Backend/v.1.0/HotkeyConfig",{cache:"no-store"}).then(r=>r.ok?r.json():null).catch(()=>null)
  ]);
  if(!ready||state.generation!==gameGeneration||!icon||icon.generation!==state.generation||icon.pid!==game.pid||icon.processCreated!==game.processCreated||icon.gameId!==game.gameId)return;
  const keys=hotkeys?.hotkeys?.openshare;
  if(!Array.isArray(keys)||keys.length<1||keys.length>8||!keys.every(k=>Number.isInteger(k)&&k>0&&k<=255))return;
  if(gameSeen.has(key))return;
  rememberGame(key);
  dispatch({selection:112,arg1:clean(game.displayName,256),arg2:"",thumb:icon.available===true?iconOnly(icon.iconDataUri):"",flip:false,alternateNotificationData:alt(),nextGroup:"next-game-detected:"+game.gameId,nextGameDetected:true,nextGameShortcut:keys.slice()});
 }finally{gameInflight.delete(key)}
}
function acceptGameState(raw){
 let state;try{state=JSON.parse(raw)}catch(_){return}
 if(!validGameState(state)||state.generation<gameGeneration)return;
 gameGeneration=state.generation;
 if(!baselineReady){if(gamePending.length<32)gamePending.push(state);return}
 deliverGame(state);
}
async function baseline(){
    if(!ready||baselineBusy)return;baselineBusy=true;
    try{
        const res=await global.fetch('/__crimson/events?since=0',{cache:'no-store'});
        if(!res.ok)throw Error('baseline unavailable');
        const events=await res.json();if(!Array.isArray(events))throw Error('invalid baseline');
        if(!ready)return;
        for(const e of events)if(e.module==='Duluka'){try{const v=JSON.parse(e.text);if(e.method==='OntologyCatalogUpdated'&&validOntologyUpdate(v))remember('ontology:'+v.catalogVersion);if(typeof v.eventId==='string'){if(e.method==='ScreenshotFailed'&&validScreenshotFailure(v))remember('screenshot:'+v.eventId);else if(e.method==='OBSNotification')remember(v.eventId);else if(e.method==='GpuPreferenceApplied')remember('gpu:preference:'+v.eventId);else if(e.method==='GpuRuntimeState')remember('gpu:runtime:'+v.eventId)}}catch(_){}}
        const pendingGame=gamePending.splice(0);const baselineGames=events.filter(e=>e.module==="Duluka"&&e.method==="OntologyForegroundState").map(e=>{try{return JSON.parse(e.text)}catch(_){return null}}).filter(validGameState);const latestGame=[...baselineGames,...pendingGame].sort((a,b)=>a.generation-b.generation).at(-1);baselineReady=true;if(latestGame&&latestGame.generation>=gameGeneration){gameGeneration=latestGame.generation;deliverGame(latestGame)};const pendingScreenshot=screenshotPending.splice(0);pendingScreenshot.forEach(deliverScreenshotFailure);const pendingOntology=ontologyPending.splice(0);pendingOntology.forEach(deliverOntologyUpdate);loadGpuPreferences().then(ok=>{if(ok)flushGpu()});await global.__nextObsPreferences?.ensureLoaded();flush();
    }catch(_){if(ready)baselineTimer=global.setTimeout(baseline,1000)}
    finally{baselineBusy=false}
}
function start(c){
    ready=true;baselineReady=false;seen.clear();screenshotPending=[];buffer=[];ontologyPending=[];gamePending=[];gameGeneration=-1;gameInflight.clear();restoreGameSeen();gpuBuffer=[];gpuObserved.clear();gpuProfilesCache=null;
    nativeSub=c.oscNotificationService.getOscEvents().subscribe(dispatch);
    try{obsQuery=global.cefQuery({persistent:true,request:JSON.stringify({command:'QUERY_IPC_EXTENSION_MESSAGE',system:'CrimsonNative',module:'Duluka',method:'OBSNotification',payload:{}}),onSuccess:acceptObs,onFailure:()=>{}})}catch(_){}
    for(const [method,kind] of [["GpuPreferenceApplied","preference"],["GpuRuntimeState","runtime"]]){try{const id=global.cefQuery({persistent:true,request:JSON.stringify({command:"QUERY_IPC_EXTENSION_MESSAGE",system:"CrimsonNative",module:"Duluka",method,payload:{}}),onSuccess:raw=>acceptGpu(raw,kind),onFailure:()=>{}});if(id!=null)gpuQueries.push(id)}catch(_){}}
    try{ontologyQuery=global.cefQuery({persistent:true,request:JSON.stringify({command:'QUERY_IPC_EXTENSION_MESSAGE',system:'CrimsonNative',module:'Duluka',method:'OntologyCatalogUpdated',payload:{}}),onSuccess:acceptOntologyUpdate,onFailure:()=>{}})}catch(_){}
    try{gameQuery=global.cefQuery({persistent:true,request:JSON.stringify({command:"QUERY_IPC_EXTENSION_MESSAGE",system:"CrimsonNative",module:"Duluka",method:"OntologyForegroundState",payload:{}}),onSuccess:acceptGameState,onFailure:()=>{}})}catch(_){}
    try{screenshotQuery=global.cefQuery({persistent:true,request:JSON.stringify({command:'QUERY_IPC_EXTENSION_MESSAGE',system:'CrimsonNative',module:'Duluka',method:'ScreenshotFailed',payload:{}}),onSuccess:acceptScreenshotFailure,onFailure:()=>{}})}catch(_){}
    baseline();
}
function unregister(s){
    clear(s,'expire');clear(s,'settle');clear(s,'updateStart');clear(s,'compact');clearDance(s);clear(s,'exit');release(s);
    const n=slots.indexOf(s);if(n>=0)slots.splice(n,1);const j=order.indexOf(s);if(j>=0)order.splice(j,1);
    if(!slots.length){
        ready=false;if(screenshotQuery!==null)global.cefQueryCancel?.(screenshotQuery);screenshotQuery=null;screenshotPending=[];nativeSub?.unsubscribe();nativeSub=null;if(obsQuery!==null)global.cefQueryCancel?.(obsQuery);obsQuery=null;
        if(ontologyQuery!==null)global.cefQueryCancel?.(ontologyQuery);ontologyQuery=null;ontologyPending=[];if(gameQuery!==null)global.cefQueryCancel?.(gameQuery);gameQuery=null;gamePending=[];gameInflight.clear();gameGeneration=-1;
        for(const id of gpuQueries)global.cefQueryCancel?.(id);gpuQueries=[];gpuBuffer=[];gpuObserved.clear();
        if(baselineTimer!=null)global.clearTimeout(baselineTimer);baselineTimer=null;baselineReady=false;queue.length=0;buffer=[];
    }
    layout();drain();
}
function register(c){
    if(slots.length>=maxSlots)return {unsubscribe(){}};
    const s={c,state:'idle',counted:false,group:null,pending:null,deferred:null,retiring:false,currentEvent:null};
    c.nextManaged=true;slots.push(s);applyColors(s);
    if(slots.length===1)start(c);drain();
    return {unsubscribe:()=>unregister(s)};
}
global.addEventListener?.('resize',()=>{for(const s of active())configureGpuGeometry(s);layout(null,true)});
global.__nextNotifierPreferences?.subscribe(applyAppearance);global.__nextNotifierPreferences?.ensureLoaded();
global.__nextNativeNotifier=Object.freeze({register,opened,close,reuseSlot,prepareOpen,preview,gpuPreferences,catalogNotifications,snapshot:()=>({slots:slots.length,active:order.map(s=>({group:s.group,state:s.state})),queued:queue.length,baselineReady})});
})(window);