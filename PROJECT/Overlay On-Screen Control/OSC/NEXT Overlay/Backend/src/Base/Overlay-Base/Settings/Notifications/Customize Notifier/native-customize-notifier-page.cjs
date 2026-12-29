'use strict';

// Native notification child page, composed after the native OBS settings patch.
// Runtime preferences are supplied by the owned same-origin preference module.
module.exports=function(add,vendorText){
    const entry='function NextNotifierEntryBody(Jt,Rt){if(1&Jt){const ei=i.RV6();i.j41(0,"nv-item-button",1),i.bIt("clicked",function(){i.eBV(ei);return i.Njj(i.XpG().open())}),i.k0s()}2&Jt&&(i.Y8G("chevron",!0)("subtitleVisible",!0)("mainMenuUse",!0))}'+
        'let NextNotifierEntry=(()=>{class rn{constructor(nav,route,feature){this.navigationService=nav;this.route=route;this.show=feature.isGFEMode()}open(){return this.navigationService.navigate(["../settings/customize-notifier"],{relativeTo:this.route.parent,skipLocationChange:!0},f.jby.notifications)}'+
        'static{this.\u0275fac=function(Jt){return new(Jt||rn)(i.rXU(f.o_p),i.rXU(l.nX),i.rXU(f.Rvq))}}'+
        'static{this.\u0275cmp=i.VBU({type:rn,selectors:[["igo-next-notifier-entry"]],decls:1,vars:1,consts:[[4,"ngIf"],["svgIcon","bell","titleString","Customize Notifier","subTitle","Layout, animation and colors",3,"clicked","chevron","subtitleVisible","mainMenuUse"]],template:function(Jt,Rt){1&Jt&&i.DNE(0,NextNotifierEntryBody,1,3,"ng-container",0),2&Jt&&i.Y8G("ngIf",Rt.show)},dependencies:[n.bT,a.$,c.j,m.DJ,m.UI,n.YU],styles:["[_nghost-%COMP%]{display:flex;flex-direction:column;align-items:stretch;align-self:stretch;margin-inline:-16px}.tv-view   [_nghost-%COMP%]{margin-inline:-32px}nv-item-button[_ngcontent-%COMP%]{display:flex;align-self:stretch}"]})}}return rn})();';
    const nativeHost='[_nghost-%COMP%]{flex:1;position:absolute;width:100%;height:100%;box-sizing:border-box}';
    const at=vendorText.indexOf('selectors:[["igo-notifications"]]');
    if(at<0)throw Error('Native Notifications page unavailable');
    const nativeStyleAt=vendorText.indexOf('styles:["',at)+'styles:['.length;
    const nativeStyleEnd=vendorText.indexOf('"]})',nativeStyleAt)+1;
    const nativeStyle=JSON.parse(vendorText.slice(nativeStyleAt,nativeStyleEnd));
    if(!nativeStyle.includes(nativeHost)||!nativeStyle.includes('.notification-label[_ngcontent-%COMP%]'))throw Error('Native Notifications styling unavailable');
    const style=nativeStyle+
        '[_nghost-%COMP%]{overflow-y:auto}.next-notifier-label[_ngcontent-%COMP%]{padding:12px 0 6px}'+
        '.next-notifier-choices[_ngcontent-%COMP%]{display:flex;gap:8px;padding-bottom:12px}'+
        '.next-notifier-selected[_ngcontent-%COMP%]{background:var(--accent-500);color:#000}'+
        '.next-notifier-color[_ngcontent-%COMP%]{display:flex;align-items:center;gap:10px;padding-bottom:4px;min-height:40px;box-sizing:border-box}'+
        '.next-notifier-swatch[_ngcontent-%COMP%]{width:40px;height:36px;padding:0;border:1px solid #808080;background:transparent;cursor:pointer;flex-shrink:0}'+
        '.next-notifier-hex[_ngcontent-%COMP%]{min-width:0;flex:1}'+
        '.next-notifier-default[_ngcontent-%COMP%]{white-space:nowrap;flex-shrink:0}.next-notifier-color-hint[_ngcontent-%COMP%]{min-height:18px;line-height:18px;box-sizing:border-box}.next-notifier-picker[_ngcontent-%COMP%]{display:grid;grid-template-rows:0fr;opacity:0;visibility:hidden;pointer-events:none;transition:grid-template-rows .25s cubic-bezier(.4,0,.2,1),opacity .2s cubic-bezier(.4,0,.2,1),visibility 0s linear .25s}.next-notifier-picker-open[_ngcontent-%COMP%]{grid-template-rows:1fr;opacity:1;visibility:visible;pointer-events:auto;transition:grid-template-rows .25s cubic-bezier(.4,0,.2,1),opacity .2s cubic-bezier(.4,0,.2,1),visibility 0s}.next-notifier-picker-viewport[_ngcontent-%COMP%]{min-height:0;overflow:hidden}.next-notifier-picker-content[_ngcontent-%COMP%]{padding:8px 0 14px;display:flex;flex-direction:column;gap:8px}@media(prefers-reduced-motion:reduce){.next-notifier-picker[_ngcontent-%COMP%],.next-notifier-picker-open[_ngcontent-%COMP%]{transition:none}}.next-notifier-sv[_ngcontent-%COMP%]{position:relative;width:100%;height:132px;border:1px solid #808080;box-sizing:border-box;cursor:crosshair;touch-action:none;background-image:linear-gradient(to top,#000,transparent),linear-gradient(to right,#fff,transparent)}.next-notifier-marker[_ngcontent-%COMP%]{position:absolute;width:12px;height:12px;border:2px solid white;border-radius:50%;box-shadow:0 0 0 1px #000;transform:translate(-50%,-50%);pointer-events:none}.next-notifier-hue[_ngcontent-%COMP%]{width:100%;margin:0;accent-color:var(--accent-500);cursor:pointer;appearance:none;background:transparent;height:18px}.next-notifier-hue[_ngcontent-%COMP%]::-webkit-slider-runnable-track{height:10px;border-radius:2px;background:linear-gradient(to right,#f00,#ff0,#0f0,#0ff,#00f,#f0f,#f00)}.next-notifier-hue[_ngcontent-%COMP%]::-webkit-slider-thumb{appearance:none;width:14px;height:18px;margin-top:-4px;border:2px solid #fff;border-radius:2px;background:#202020;box-shadow:0 0 0 1px #555}.next-notifier-picker-actions[_ngcontent-%COMP%]{display:flex;flex-wrap:wrap;gap:8px}.next-notifier-swatch[_ngcontent-%COMP%]:focus-visible,.next-notifier-sv[_ngcontent-%COMP%]:focus-visible{outline:2px solid var(--accent-500);outline-offset:2px}'+
        '.next-notifier-top-actions[_ngcontent-%COMP%]{display:flex;justify-content:flex-start;padding:0 0 12px}.next-notifier-actions[_ngcontent-%COMP%]{display:flex;align-items:center;flex-wrap:wrap;justify-content:space-between;gap:8px;padding:16px 0 12px}.next-notifier-save-actions[_ngcontent-%COMP%]{display:flex;align-items:center;gap:8px;margin-left:auto}';
    const colors=[['primary','Background - primary'],['secondary','Background - secondary'],['normal','Icon - normal'],['on','Icon - on'],['off','Icon - off'],['text','Text']];
    const keys=colors.map(([key])=>key);
    const consts=[
        ["fxLayout","column","fxFlex","",1,"nv-hig"],
        [1,"font-body1","font-color-primary","next-notifier-label"],
        [1,"font-body2","font-color-secondary","notification-label"],
        [1,"next-notifier-choices"],
        ["mat-button","",1,"font-button2",3,"click","disabled"],
        ["marginNotReq","true"],
        [1,"next-notifier-color"],
        ["type","button",1,"next-notifier-swatch",3,"click","disabled","title"],
        [1,"next-notifier-hex",3,"stringChange","text","textMaxLength","disabled"],
        ["mat-button","",1,"font-button2","next-notifier-default",3,"click","disabled"],
        [1,"next-notifier-actions"],
        ["mat-raised-button","","color","accent",1,"font-button2",3,"click","disabled"],
        [1,"next-notifier-picker",3,"inert"],
        ["role","slider","tabindex","0","aria-label","Saturation and brightness",1,"next-notifier-sv",3,"pointerdown","pointermove","keydown"],
        [1,"next-notifier-marker"],
        ["type","range","min","0","max","359","step","1","aria-label","Hue",1,"next-notifier-hue",3,"input","value","disabled"],
        [1,"next-notifier-picker-actions"],
        [1,"next-notifier-picker-viewport"],
        [1,"next-notifier-picker-content"],
        [1,"font-body2","font-color-secondary","notification-label","next-notifier-color-hint"],
        [1,"next-notifier-top-actions"],
        [1,"next-notifier-save-actions"]
    ];
    const create=[],update=[];let decls=0,vars=0,previous=0;
    const emit=s=>create.push(s);
    function open(tag,c){const idx=decls++;emit('i.j41('+idx+','+JSON.stringify(tag)+(c===undefined?'':','+c)+')');return idx;}
    function text(value){const idx=decls++;emit('i.EFF('+idx+','+JSON.stringify(value)+')');return idx;}
    function end(){emit('i.k0s()');}
    function label(c,value){open('div',c);text(value);end();}
    function dynamicLabel(c,expression){open('div',c);const idx=decls++;emit('i.EFF('+idx+')');end();bind(idx,'i.JRh('+expression+')',1);}
    function bare(tag,c){const idx=decls++;emit('i.nrm('+idx+','+JSON.stringify(tag)+','+c+')');return idx;}
    function bind(idx,parts,count){const delta=idx-previous;if(delta)update.push('i.R7$('+(delta===1?'':delta)+')');update.push(parts);previous=idx;vars+=count;}
    function listen(prop,body){emit('i.bIt('+JSON.stringify(prop)+',function(value){i.eBV(ei);return i.Njj('+body+')})');}
    function choice(field,value,caption){const literal=JSON.stringify(value);const idx=open('button',4);listen('click','Rt.choose('+JSON.stringify(field)+','+literal+')');text(caption);end();bind(idx,'i.Y8G("disabled",!Rt.loaded||Rt.busy),i.AVh("next-notifier-selected",Rt.draft.'+field+'==='+literal+')',3);}
    function color(key,caption){
        const literal=JSON.stringify(key);
        label(1,caption);
        open('div',6);
        const swatch=open('button',7);listen('click','Rt.togglePicker('+literal+')');end();
        bind(swatch,'i.BMQ("style","background-color:"+Rt.swatch('+literal+')),i.Y8G("disabled",!Rt.loaded||Rt.busy)("title",'+JSON.stringify('Select '+caption+' color')+'),i.BMQ("aria-expanded",String(Rt.picker==='+literal+'))',4);
        const input=open('nv-input',8);listen('stringChange','Rt.editColor('+literal+',value)');end();
        bind(input,'i.Y8G("text",Rt.colorText('+literal+'))("textMaxLength",7)("disabled",!Rt.loaded||Rt.busy)',3);
        const reset=open('button',9);listen('click','Rt.useNativeColor('+literal+')');text('Default');end();
        bind(reset,'i.Y8G("disabled",!Rt.loaded||Rt.busy||Rt.draft.colors['+literal+']===null)',1);
        end();
        dynamicLabel(19,'Rt.colorHint('+literal+')');
        const panel=open('div',12);bind(panel,'i.Y8G("inert",Rt.picker!=='+literal+'),i.AVh("next-notifier-picker-open",Rt.picker==='+literal+'),i.BMQ("aria-hidden",String(Rt.picker!=='+literal+'))',4);
        open('div',17);open('div',18);
        const sv=open('div',13);listen('pointerdown','Rt.pointerColor('+literal+',value,true)');listen('pointermove','Rt.pointerColor('+literal+',value,false)');listen('keydown','Rt.keyColor('+literal+',value)');
        bind(sv,'i.BMQ("style",Rt.svStyle('+literal+')),i.BMQ("aria-valuetext",Rt.colorText('+literal+'))',2);
        const marker=bare('span',14);bind(marker,'i.BMQ("style",Rt.markerStyle('+literal+'))',1);end();
        const hue=open('input',15);listen('input','Rt.hueColor('+literal+',value.target.value)');end();bind(hue,'i.Y8G("value",Rt.hsv('+literal+').h)("disabled",!Rt.loaded||Rt.busy)',2);
        open('div',16);const drop=open('button',4);listen('click','Rt.sampleColor('+literal+')');text('Pick from screen');end();bind(drop,'i.Y8G("disabled",!Rt.loaded||Rt.busy||Rt.sampling)',1);
        const done=open('button',4);listen('click','Rt.finishPicker('+literal+',value)');text('Done');end();bind(done,'i.Y8G("disabled",Rt.sampling)',1);end();end();end();end();
    }
    function action(c,caption,method,disabled){const idx=open('button',c);listen('click','Rt.'+method+'()');text(caption);end();bind(idx,'i.Y8G("disabled",'+disabled+')',1);}
    open('div',0);
    label(1,'Notification slots');
    label(2,'Maximum notifications shown at once');
    open('div',3);for(const count of [1,2,3])choice('slots',count,String(count));end();
    label(1,'Update Animation');
    open('div',3);choice('animation','slide','Slide');choice('animation','switch','Switch');end();
    open('div',20);action(4,'Test Notification','testNotification','!Rt.loaded||Rt.busy||!Rt.valid(Rt.draft)');end();
    bare('nv-divider',5);
    label(1,'Colors');
    label(2,'Select a color or enter its exact #RRGGBB value. Default uses the native theme.');
    for(const [key,caption] of colors)color(key,caption);
    open('div',10);
    action(4,'Reset defaults','resetDefaults','!Rt.loaded||Rt.busy||Rt.isDefaultDraft()');
    open('div',21);
    action(4,'Undo','undo','!Rt.loaded||Rt.busy||!Rt.hasDraftChanges()');
    action(11,'Save','save','!Rt.canSave()');
    end();end();
    dynamicLabel(2,'Rt.message');
    end();

    const stateMethods='clone(value){const colors={};for(const key of '+JSON.stringify(keys)+')colors[key]=value.colors[key];return {slots:value.slots,animation:value.animation,colors}}'+
        'initial(){return {slots:3,animation:"slide",colors:{primary:null,secondary:null,normal:null,on:null,off:null,text:null}}}'+
        'valid(value){return value&&[1,2,3].includes(value.slots)&&["slide","switch"].includes(value.animation)&&value.colors&&'+JSON.stringify(keys)+'.every(key=>value.colors[key]===null||typeof value.colors[key]==="string"&&/^#[0-9a-f]{6}$/i.test(value.colors[key]))}'+
        'ui(fn){if(this.alive)this.zone?this.zone.run(fn):fn()}'+
        'ngOnInit(){super.ngOnInit();this.alive=true;const pref=window.__nextNotifierPreferences;this.pref=pref;if(!pref){this.message="Notification preferences unavailable.";return;}this.unsubscribe=pref.subscribe(value=>this.ui(()=>{if(!this.loaded||!this.valid(value))return;const dirty=this.hasDraftChanges();this.saved=this.clone(value);if(!dirty)this.draft=this.clone(value)}));Promise.resolve().then(()=>pref.ensureLoaded()).then(ok=>this.ui(()=>{if(!ok||!this.valid(pref.get())){this.message="Notification preferences unavailable. Reopen this page to retry.";return;}this.saved=this.clone(pref.get());this.draft=this.clone(this.saved);this.loaded=true;this.message=""}),()=>this.ui(()=>this.message="Notification preferences unavailable. Reopen this page to retry."))}'+
        'ngOnDestroy(){this.cancelSampling();this.alive=false;if(this.unsubscribe)this.unsubscribe();this.unsubscribe=null;super.ngOnDestroy()}'+
        'onBackClicked(){return this.navigationService.navigate(["../settings/notifications"],{relativeTo:this.route.parent,skipLocationChange:!0},f.jby.notifications)}'+
        'same(a,b){return JSON.stringify(a)===JSON.stringify(b)}hasDraftChanges(){return !this.same(this.draft,this.saved)}'+
        'getDefaults(){const defaults=this.pref?.defaults();return this.valid(defaults)?this.clone(defaults):this.initial()}'+
        'isDefaultDraft(){return this.same(this.draft,this.getDefaults())}canSave(){return this.loaded&&!this.busy&&this.hasDraftChanges()&&this.valid(this.draft)}'+
        'choose(field,value){if(this.loaded&&!this.busy){this.draft[field]=value;this.message=""}}'+
        'nativeSample(key){return {primary:"#000000",secondary:"#76B900",normal:"#FFFFFF",on:"#76B900",off:"#FFFFFF",text:"#FFFFFF"}[key]}colorText(key){return this.draft.colors[key]??this.nativeSample(key)}'+
        'swatch(key){const value=this.draft.colors[key];return typeof value==="string"&&/^#[0-9a-f]{6}$/i.test(value)?value:this.nativeSample(key)}'+
        'colorHint(key){const value=this.draft.colors[key];return value===null?"Native theme":/^#[0-9a-f]{6}$/i.test(value)?"Custom color":"Enter a valid #RRGGBB."}'+
        'editColor(key,value){if(!this.loaded||this.busy||typeof value!=="string")return;this.draft.colors[key]=value;delete this.pickerHSV[key];this.message=""}'+
'togglePicker(key){this.picker=this.picker===key?null:key;this.message=""}finishPicker(key,event){const panel=event.currentTarget?.closest(".next-notifier-picker");panel?.previousElementSibling?.previousElementSibling?.querySelector(".next-notifier-swatch")?.focus({preventScroll:true});this.togglePicker(key)}'+
'hsv(key){if(this.pickerHSV[key])return this.pickerHSV[key];const hex=this.swatch(key).slice(1),[r,g,b]=[0,2,4].map(i=>parseInt(hex.slice(i,i+2),16)/255),v=Math.max(r,g,b),d=v-Math.min(r,g,b);let h=0;if(d)h=(v===r?(g-b)/d:v===g?(b-r)/d+2:(r-g)/d+4)*60;return {h:Math.round((h+360)%360)%360,s:v?d/v:0,v}}'+
'setHSV(key,h,s,v){if(!this.loaded||this.busy)return;h=Math.max(0,Math.min(359,Number(h)));s=Math.max(0,Math.min(1,s));v=Math.max(0,Math.min(1,v));const f=n=>{const k=(n+h/60)%6;return Math.round(255*(v-v*s*Math.max(0,Math.min(k,4-k,1)))).toString(16).padStart(2,"0")};this.draft.colors[key]=("#"+f(5)+f(3)+f(1)).toUpperCase();this.pickerHSV[key]={h,s,v};this.message=""}'+
'svStyle(key){return "background-color:hsl("+this.hsv(key).h+",100%,50%)"}markerStyle(key){const a=this.hsv(key);return "left:"+a.s*100+"%;top:"+(1-a.v)*100+"%"}'+
'pointerColor(key,e,start){if(!this.loaded||this.busy||(!start&&!(e.buttons&1)))return;if(start&&e.button!==0)return;const el=e.currentTarget,r=el.getBoundingClientRect();if(start){el.focus();try{el.setPointerCapture(e.pointerId)}catch(_){}}if(r.width&&r.height)this.setHSV(key,this.hsv(key).h,(e.clientX-r.left)/r.width,1-(e.clientY-r.top)/r.height)}'+
'keyColor(key,e){const a=this.hsv(key),d=e.shiftKey?.1:.01;switch(e.key){case "ArrowLeft":a.s-=d;break;case "ArrowRight":a.s+=d;break;case "ArrowUp":a.v+=d;break;case "ArrowDown":a.v-=d;break;default:return}e.preventDefault();e.stopPropagation();this.setHSV(key,a.h,a.s,a.v)}hueColor(key,h){const a=this.hsv(key);this.setHSV(key,Number(h),a.s,a.v)}'+
'cancelSampling(){if(this.sampleId){const id=this.sampleId;this.sampleId=null;window.fetch("/api/notifier/eyedropper",{method:"POST",headers:{"Content-Type":"application/json"},body:JSON.stringify({action:"cancel",id}),keepalive:true}).catch(()=>{})}this.sampleAbort?.abort()}async sampleColor(key){if(this.sampling||this.busy)return;const local=window.location?.protocol==="http:"&&["localhost","127.0.0.1"].includes(window.location.hostname)&&window.location.pathname.startsWith("/next-overlay/osc/");if(!local&&typeof window.EyeDropper!=="function"){this.message="Screen eyedropper is unavailable in this renderer. Select a color above or enter its hex value.";return}this.sampling=true;this.sampleAbort=new AbortController();try{if(local){if(!window.crypto?.randomUUID)throw Error("Missing picker ID");const id=window.crypto.randomUUID();this.sampleId=id;this.message="Click any visible screen color; Esc or right click cancels.";const response=await window.fetch("/api/notifier/eyedropper",{method:"POST",headers:{"Content-Type":"application/json"},body:JSON.stringify({action:"start",id}),signal:this.sampleAbort.signal});const result=await response.json();if(!response.ok)throw Error("Native picker unavailable");if(result.status==="selected"&&/^#[0-9a-f]{6}$/i.test(result.hex))this.ui(()=>this.editColor(key,result.hex.toUpperCase()));else this.ui(()=>this.message="Screen color selection cancelled.")}else{const result=await new window.EyeDropper().open({signal:this.sampleAbort.signal});this.ui(()=>this.editColor(key,result.sRGBHex.toUpperCase()))}}catch(e){if(e.name!=="AbortError")this.ui(()=>this.message="Screen eyedropper could not open in this renderer. Use the palette or hex field.")}finally{this.ui(()=>this.sampling=false);this.sampleId=null;this.sampleAbort=null}}'+
'testNotification(){if(!this.valid(this.draft))return;const modes=["normal","on","off"],mode=modes[this.testIndex%3];if(window.__nextNativeNotifier?.preview(mode,this.clone(this.draft))){this.testIndex++;this.message="Preview: "+mode+". Settings are not saved."}else this.message="Preview is unavailable while another notification is showing. Try again shortly."}'+
        'useNativeColor(key){if(this.loaded&&!this.busy){this.draft.colors[key]=null;delete this.pickerHSV[key];this.message=""}}'+
        'resetDefaults(){if(this.loaded&&!this.busy){this.draft=this.getDefaults();this.pickerHSV={};this.message=""}}'+
        'undo(){if(this.loaded&&!this.busy){this.draft=this.clone(this.saved);this.pickerHSV={};this.message=""}}'+
        'changes(value){const patch={},colors={};for(const k of ["slots","animation"])if(value[k]!==this.saved[k])patch[k]=value[k];for(const k of Object.keys(value.colors))if(value.colors[k]!==this.saved.colors[k])colors[k]=value.colors[k];if(Object.keys(colors).length)patch.colors=colors;return patch}'+
        'async save(){if(!this.canSave())return;this.busy=true;this.message="Saving notification preferences...";try{const payload=this.clone(this.draft);for(const key of '+JSON.stringify(keys)+')if(payload.colors[key]!==null)payload.colors[key]=payload.colors[key].toUpperCase();const result=await this.pref.set(this.changes(payload));if(!this.valid(result))throw Error("Invalid preferences response");this.ui(()=>{this.saved=this.clone(result);this.draft=this.clone(result);this.message="Saved."})}catch(e){this.ui(()=>this.message="Could not save notification preferences. Try again.")}finally{this.ui(()=>this.busy=false)}}';
    const page='let NextCustomizeNotifierPage=(()=>{class rn extends r{constructor(nav,route,appbar,injector){super(nav,route,appbar);this.zone=injector?.get(i.SKi);this.loaded=false;this.busy=false;this.picker=null;this.pickerHSV={};this.sampling=false;this.testIndex=0;this.saved=this.initial();this.draft=this.initial();this.message="Reading notification preferences...";super.bar("Customize Notifier")}'+stateMethods+
        'static{this.\u0275fac=function(Jt){return new(Jt||rn)(i.rXU(f.o_p),i.rXU(l.nX),i.rXU(f.gZv),i.rXU(i.zZn))}}'+
        'static{this.\u0275cmp=i.VBU({type:rn,selectors:[["igo-next-customize-notifier"]],features:[i.Vt3],decls:'+decls+',vars:'+vars+',consts:'+JSON.stringify(consts)+','+
        'template:function(Jt,Rt){if(1&Jt){const ei=i.RV6();'+create.join(',')+'}2&Jt&&('+update.join(',')+')},'+
        'dependencies:[n.YU,n.Sq,n.bT,a.$,c.j,m.DJ,m.sA,m.UI,Qe.PW,se.BC,se.vS,Ve.P2,Z.So,Se.tG,Ce.nM,Be.D9,s(21254).Q,s(47973).iV],styles:['+JSON.stringify(style)+']})}}return rn})();';
    add('owned native Customize Notifier row and child page',
        'let yo=(()=>{class rn extends r{constructor(Te,Jt,Rt,ei,tr,Ur,lo,wo,Lr,ns)',
        entry+page+'let yo=(()=>{class rn extends r{constructor(Te,Jt,Rt,ei,tr,Ur,lo,wo,Lr,ns)');
    add('native Notifications extends only row allocation to Customize Notifier',
        'selectors:[["igo-notifications"]],features:[i.Vt3],decls:10,vars:13',
        'selectors:[["igo-notifications"]],features:[i.Vt3],decls:11,vars:13');
    add('append Customize Notifier row below OBS Studio',
        'i.nrm(9,"igo-next-obs-entry"),i.k0s()',
        'i.nrm(9,"igo-next-obs-entry"),i.nrm(10,"igo-next-notifier-entry"),i.k0s()');
    add('native Notifications imports owned Customize Notifier item',
        'dependencies:[n.YU,n.Sq,n.bT,a.$,m.DJ,m.sA,m.UI,Qe.PW,se.BC,se.vS,Ve.P2,Z.So,Se.tG,Ce.nM,Be.D9,NextObsEntry,NextGpuNotifyEntry],styles:',
        'dependencies:[n.YU,n.Sq,n.bT,a.$,m.DJ,m.sA,m.UI,Qe.PW,se.BC,se.vS,Ve.P2,Z.So,Se.tG,Ce.nM,Be.D9,NextObsEntry,NextGpuNotifyEntry,NextNotifierEntry],styles:');
    // Master-off leaves only the description; keep both owned routes in one
    // bottom-aligned footer while the native notification list can grow/scroll.
    const parentStyle=nativeStyle+
        '[_nghost-%COMP%]{overflow:hidden}'+
        '[_nghost-%COMP%]>div.nv-hig[_ngcontent-%COMP%]{display:flex!important;flex-direction:column!important;width:100%!important;max-width:none!important;align-self:stretch!important;min-height:0!important;height:100%!important;max-height:100%!important;box-sizing:border-box;overflow:visible}'+
        '[_nghost-%COMP%]>div.nv-hig[_ngcontent-%COMP%]>*{flex:0 0 auto!important;max-height:none!important;min-height:0!important;height:auto!important}'+
        '[_nghost-%COMP%]>div.nv-hig[_ngcontent-%COMP%]>.next-notifications-scroll[_ngcontent-%COMP%]{flex:1 1 0!important;min-height:0!important;max-height:100%!important;overflow-x:hidden;overflow-y:auto;overscroll-behavior:contain;box-sizing:border-box;width:calc(100% + 32px)!important;max-width:none!important;align-self:stretch!important;margin-inline:-16px!important;padding-inline:16px!important}.tv-view   [_nghost-%COMP%]>div.nv-hig[_ngcontent-%COMP%]>.next-notifications-scroll[_ngcontent-%COMP%]{width:calc(100% + 64px)!important;margin-inline:-32px!important;padding-inline:32px!important}'+
        'igo-next-obs-entry[_ngcontent-%COMP%]{margin-top:auto;flex:0 0 auto!important}'+
        'igo-next-notifier-entry[_ngcontent-%COMP%]{flex:0 0 auto!important}';
    add('native Notifications footer anchors after flexible contents',JSON.stringify(nativeStyle),JSON.stringify(parentStyle));
    // Both NVApp master-toggle descriptions use the original font-body2
    // typography. Keep the TV/GFN responsive native rules and translated text.
    add('native Notifications master description consistent body typography',
        '["marginNotReq","true"],["fxFlex","grow"],[4,"ngFor","ngForOf"],[1,"font-color-secondary","notification-label"],[4,"ngIf"]',
        '["marginNotReq","true"],["fxFlex","grow",1,"next-notifications-scroll"],[4,"ngFor","ngForOf"],[1,"font-color-secondary","notification-label","font-body2"],[4,"ngIf"]');
    add('native Customize Notifier settings child route',
        '{path:"obs",component:NextObsSettingsPage,data:{level:3}},{path:"shortcuts",component:qn,data:{level:2}}',
        '{path:"obs",component:NextObsSettingsPage,data:{level:3}},{path:"customize-notifier",component:NextCustomizeNotifierPage,data:{level:3}},{path:"shortcuts",component:qn,data:{level:2}}');
};
