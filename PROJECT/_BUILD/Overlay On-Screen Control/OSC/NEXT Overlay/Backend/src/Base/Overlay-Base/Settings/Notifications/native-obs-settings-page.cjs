'use strict';
const fs=require('node:fs');
const path=require('node:path');
const crypto=require('node:crypto');
const obsState=require('./obs-settings-state.cjs');

module.exports=function(add,vendorText){
    // Exact user-supplied transparent PNG; no remote icon and no runtime file copy.
    const icon=fs.readFileSync(path.join(__dirname,'obs-studio-icon.png'));
    if(crypto.createHash('sha256').update(icon).digest('hex')!=='1ddb98f9d2aa0a75afb84c0c5376d8753349f4e5083dd332124b74594b9c1480')throw Error('Unexpected OBS icon');
    const iconSvg='<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 256 256"><image width="256" height="256" href="data:image/png;base64,'+icon.toString('base64')+'"/></svg>';
    const registry='function ua(vt,en){return vt.addSvgIconSetLiteral';
    add('register supplied OBS icon in native icon registry',registry,
        'function ua(vt,en){vt.addSvgIconLiteral("next_obs_studio",en.bypassSecurityTrustHtml('+JSON.stringify(iconSvg)+'));return vt.addSvgIconSetLiteral');

    // Catalog notice uses the existing native General checkbox and local Notifier preference.
    const generalRow='{control:f.Jkt.OpenOverlay,text:this.featureSupportService.isGuestAppFlowWrapper()?"settings.guestApp.IngameOverlayNoThe":"settings.IngameOverlayNoThe",state:this.initialState,enable:!0}';
    add('catalog update notification in native General',generalRow,generalRow+',{control:"nextOntologyCatalogUpdated",text:"Game catalog updates",state:window.__nextNativeNotifier?.catalogNotifications.get()??!0,enable:!0}');
    const saveRow='onStateChanged(Te){this.notificationSettingChanged=!0;';
    add('catalog notification preference uses native checkbox',saveRow,'onStateChanged(Te){const item=this.notifications[Te];if(item?.control==="nextOntologyCatalogUpdated"){const prefs=window.__nextNativeNotifier?.catalogNotifications;if(!prefs?.set(!!item.state))item.state=prefs?.get()??!0;return}this.notificationSettingChanged=!0;');
    // Native nv-input has a hardcoded text type. Optional password input is
    // backwards-compatible: every other native field remains type=text.
    add('native text input supports optional masked OBS password',
        'selectors:[["nv-input"]],inputs:{textMaxLength:"textMaxLength",text:"text"',
        'selectors:[["nv-input"]],inputs:{inputType:"inputType",textMaxLength:"textMaxLength",text:"text"');
    add('native input binding allocation for password property',
        'outputs:{textChange:"textChange",stringChange:"stringChange",focus:"focus",blur:"blur"},decls:6,vars:11',
        'outputs:{textChange:"textChange",stringChange:"stringChange",focus:"focus",blur:"blur"},decls:6,vars:12');
    add('native input type property metadata',
        '"ngModelChange","change","input","focus","blur","placeholder","ngModel","disabled","readonly","tabindex"]',
        '"ngModelChange","change","input","focus","blur","placeholder","ngModel","disabled","readonly","tabindex","type"]');
    add('native input type property defaults to ordinary text',
        'n.Y8G("placeholder",n.i5U(4,6,null==D.placeholderText?null:D.placeholderText.text,n.eq3(9,P,null==D.placeholderText?null:D.placeholderText.arg))),n.R50("ngModel",D.text),n.Y8G("disabled",D.disabled)("readonly",D.readonly)("tabindex",D.tabindex),n.R7$(3),n.Y8G("ngIf",D.characterCounter)',
        'n.Y8G("placeholder",n.i5U(4,7,null==D.placeholderText?null:D.placeholderText.text,n.eq3(10,P,null==D.placeholderText?null:D.placeholderText.arg))),n.R50("ngModel",D.text),n.Y8G("disabled",D.disabled)("readonly",D.readonly)("tabindex",D.tabindex)("type",D.inputType==="password"?"password":"text"),n.R7$(3),n.Y8G("ngIf",D.characterCounter)');

    // Native divider, item-button, chevron, subtitle and icon sizing exactly
    // as the Statistics menu. It is a child of Notifications, after all controls.
    const entry='function NextObsEntryBody(Jt,Rt){if(1&Jt){const ei=i.RV6();i.nrm(0,"nv-divider"),i.j41(1,"nv-item-button",1),i.bIt("clicked",function(){i.eBV(ei);return i.Njj(i.XpG().open())}),i.k0s()}2&Jt&&(i.R7$(),i.Y8G("chevron",!0)("subtitleVisible",!0)("mainMenuUse",!0))}' +
        'let NextObsEntry=(()=>{class rn{constructor(nav,route,feature){this.navigationService=nav;this.route=route;this.show=feature.isGFEMode()}open(){return this.navigationService.navigate(["../settings/obs"],{relativeTo:this.route.parent,skipLocationChange:!0},f.jby.notifications)}' +
        'static{this.\u0275fac=function(Jt){return new(Jt||rn)(i.rXU(f.o_p),i.rXU(l.nX),i.rXU(f.Rvq))}}' +
        'static{this.\u0275cmp=i.VBU({type:rn,selectors:[["igo-next-obs-entry"]],decls:1,vars:1,consts:[[4,"ngIf"],["svgIcon","next_obs_studio","titleString","OBS Studio","subTitle","Connection and notifications",3,"clicked","chevron","subtitleVisible","mainMenuUse"]],template:function(Jt,Rt){1&Jt&&i.DNE(0,NextObsEntryBody,2,3,"ng-container",0),2&Jt&&i.Y8G("ngIf",Rt.show)},dependencies:[n.bT,a.$,c.j,m.DJ,m.UI,n.YU],styles:["[_nghost-%COMP%]{display:flex;flex-direction:column;align-items:stretch;align-self:stretch;margin-inline:-16px}.tv-view   [_nghost-%COMP%]{margin-inline:-32px}nv-item-button[_ngcontent-%COMP%]{display:flex;align-self:stretch}"]})}}return rn})();';

    // The actual native Settings page hosts use absolute positioning; the
    // existing sidebar router animates that host without any custom animation.
    const nativeHost='[_nghost-%COMP%]{flex:1;position:absolute;width:100%;height:100%;box-sizing:border-box}';
    const at=vendorText.indexOf('selectors:[["igo-notifications"]]');
    if(at<0||!vendorText.slice(at,at+9000).includes(nativeHost))throw Error('Native Notifications host layout unavailable');
            const nativeStyleAt=vendorText.indexOf('styles:["',at)+'styles:['.length;
    const nativeStyleEnd=vendorText.indexOf('"]})',nativeStyleAt)+1;
    const nativeStyle=JSON.parse(vendorText.slice(nativeStyleAt,nativeStyleEnd));
    if(!nativeStyle.includes(nativeHost)||!nativeStyle.includes('.notification-label[_ngcontent-%COMP%]'))throw Error('Native checkbox styling unavailable');
    const style=nativeStyle+'[_nghost-%COMP%]{overflow-y:auto}.next-obs-label[_ngcontent-%COMP%]{padding:12px 0 8px}.next-obs-actions[_ngcontent-%COMP%]{padding-top:16px;padding-bottom:12px;gap:12px}';
const groups=[
        ['Record & Replay',[
            ['RECORD_STARTED','Recording has started'],
            ['RECORD_STOPPED','Recording stopped'],
            ['RECORD_PAUSED','Recording paused'],
            ['RECORD_RESUMED','Recording resumed'],
            ['INSTANT_REPLAY_STARTED','Instant Replay is on'],
            ['INSTANT_REPLAY_STOPPED','Instant Replay is off'],
            ['INSTANT_REPLAY_SAVED','Instant Replay saved']]],
        ['Broadcast',[
            ['BROADCAST_STARTED','Broadcast has started'],
            ['BROADCAST_STOPPED','Broadcast stopped']]]
    ];
    // Generate the static Angular instruction indexes and binding counts; all
    // controls are actual vendor components (not HTML or custom control clones).
    const consts=[
        ["fxLayout","column","fxFlex","",1,"nv-hig"],
        ["fxFlex","none","fxLayout","row","fxLayoutAlign","start center",1,"toggle-height"],
        ["fxFlex","grow",1,"font-color-primary",3,"ngClass"],
        ["fxFlex","none",1,"settings-padding",3,"ngModelChange","ngModel","disabled"],
        [1,"font-body2","font-color-secondary","notification-label"],
        ["marginNotReq","true"],
        [1,"notification-label","font-color-primary",3,"ngClass"],
        [1,"font-color-primary",3,"ngModelChange","ngModel","disabled","ngClass"],
        [1,"font-color-primary",3,"ngClass"],
        [1,"font-body1","font-color-primary","next-obs-label"],
        [3,"stringChange","text","textMaxLength","disabled"],
        [3,"stringChange","text","textMaxLength","inputType","disabled"],
        ["fxLayout","row","fxLayoutAlign","end center",1,"next-obs-actions"],
        ["mat-raised-button","","color","accent",1,"font-button2",3,"click","disabled"],
        ["mat-button","",1,"font-button2",3,"click","disabled"]
    ];
    const create=[],update=[];let decls=0,vars=0,previous=0;
    const emit=s=>create.push(s);
    function open(tag,c){const idx=decls++;emit('i.j41('+idx+','+JSON.stringify(tag)+(c===undefined?'':','+c)+')');return idx;}
    function text(value){const idx=decls++;emit('i.EFF('+idx+','+JSON.stringify(value)+')');return idx;}
    function end(){emit('i.k0s()');}
    function label(c,value){const idx=open('div',c);text(value);end();if(c===2||c===6)bind(idx,'i.Y8G("ngClass",Rt.'+(c===2?'obsRowClass':'obsCategoryClass')+')',1);}
    function dynamicLabel(c,prop){open('div',c);const idx=decls++;emit('i.EFF('+idx+')');end();bind(idx,'i.JRh(Rt.'+prop+')',1);}
    function bare(tag,c){const idx=decls++;emit('i.nrm('+idx+','+JSON.stringify(tag)+','+c+')');return idx;}
    function bind(idx,parts,count){const delta=idx-previous;if(delta)update.push('i.R7$('+(delta===1?'':delta)+')');update.push(parts);previous=idx;vars+=count;}
    function listen(prop,body,twoWay=false){emit('i.'+(twoWay?'mxI':'bIt')+'('+JSON.stringify(prop)+',function(value){i.eBV(ei);return i.Njj('+body+')})');}
    function toggle(labelText,prop){open('div',1);label(2,labelText);const idx=open('mat-slide-toggle',3);listen('ngModelChange',prop==='connect'?'Rt.setConnect(!!value)':'Rt.setNotificationPreference(null,!!value)',true);end();end();bind(idx,'i.R50("ngModel",Rt.'+prop+'),i.Y8G("disabled",'+(prop==='connect'?'!Rt.loaded||Rt.busy':'!Rt.preferencesLoaded')+')',2);}
    function checkbox(key,caption){open('div');const idx=open('mat-checkbox',7);listen('ngModelChange','Rt.setNotificationPreference('+JSON.stringify(key)+',!!value)',true);const span=open('span',8);text(caption);end();end();end();bind(idx,'i.R50("ngModel",Rt.events['+JSON.stringify(key)+']),i.Y8G("disabled",!Rt.preferencesLoaded||!Rt.showNotifications)("ngClass",Rt.obsCheckboxClass)',3);bind(span,'i.Y8G("ngClass",Rt.obsRowClass)',1);}
    function field(caption,prop,max,password=false){label(9,caption);const idx=open('nv-input',password?11:10);listen('stringChange','Rt.'+prop+'=value');end();bind(idx,'i.Y8G("text",Rt.'+prop+')("textMaxLength",'+max+')'+(password?'("inputType","password")':'')+'("disabled",!Rt.loaded||Rt.busy)',password?4:3);}
    function action(c,caption,method,disabled){const idx=open('button',c);listen('click','Rt.'+method+'()');text(caption);end();bind(idx,'i.Y8G("disabled",'+disabled+')',1);}
    open('div',0);
    toggle('Show notifications','showNotifications');
    label(4,'Turn off to disable all notification at once');
    bare('nv-divider',5);
    for(const [heading,items] of groups){label(6,heading);for(const [key,caption] of items)checkbox(key,caption);}
    bare('nv-divider',5);
    label(6,'Connection');
    toggle('Connect','connect');
    label(4,'Connect to OBS Studio. Automatically reconnect every 2 seconds while enabled.');
    dynamicLabel(4,'statusText');
    field('IP address','host',255);
    field('Port','port',5);
    field('Password','password',1024,true);
    dynamicLabel(4,'passwordMessage');
    open('div',12);
    action(14,'Undo','undo','Rt.busy||!Rt.hasDraftChanges()');
    action(13,'Save','save','!Rt.canSave()');
    end();
    dynamicLabel(4,'requestMessage');
    dynamicLabel(4,'preferenceMessage');
    end();
    const defaults=Object.fromEntries(groups.flatMap(([,items])=>items.map(([key])=>[key,true])));
        const page='let NextObsSettingsPage=(()=>{class rn extends r{constructor(nav,route,appbar,injector,feature){super(nav,route,appbar);this.zone=injector?.get(i.SKi);const tv=!!feature?.isTVMode(),large=!!feature?.enlargeIGOTextFont();this.obsRowClass=Mr(tv,!tv&&!large,!tv&&large);this.obsCategoryClass=_o(tv,!tv&&!large,!tv&&large);this.obsCheckboxClass={"igo-notification-mat":(feature?.isNvApp()??!0)&&!tv};this.host=this.savedHost="127.0.0.1";this.port=this.savedPort="4455";this.password="";this.showNotifications=!0;this.connect=this.savedEnabled=!1;this.loaded=!1;this.events='+JSON.stringify(defaults)+';super.bar("OBS Studio")}ngOnInit(){super.ngOnInit();this.initializeObs()}ngOnDestroy(){this.stopObs();super.ngOnDestroy()}onBackClicked(){return this.navigationService.navigate(["../settings/notifications"],{relativeTo:this.route.parent,skipLocationChange:!0},f.jby.notifications)}'+obsState+
        'static{this.\u0275fac=function(Jt){return new(Jt||rn)(i.rXU(f.o_p),i.rXU(l.nX),i.rXU(f.gZv),i.rXU(i.zZn),i.rXU(f.Rvq))}}' +
        'static{this.\u0275cmp=i.VBU({type:rn,selectors:[["igo-next-obs-settings"]],features:[i.Vt3],decls:'+decls+',vars:'+vars+',consts:'+JSON.stringify(consts)+',' +
        'template:function(Jt,Rt){if(1&Jt){const ei=i.RV6();'+create.join(',')+'}2&Jt&&('+update.join(',')+')},' +
        'dependencies:[n.YU,n.Sq,n.bT,a.$,c.j,m.DJ,m.sA,m.UI,Qe.PW,se.BC,se.vS,Ve.P2,Z.So,Se.tG,Ce.nM,Be.D9,s(21254).Q,s(47973).iV],styles:['+JSON.stringify(style)+']})}}return rn})();';
    const gpuOptions=[["preference","noticePreference"],["default","noticeDefault"],["runtime","noticeRuntime"]];
    const gpuCreate=['i.j41(0,"div",2),i.EFF(1),i.nI1(2,"translate"),i.k0s()'],gpuUpdate=['i.Y8G("ngClass",Rt.categoryClass)','i.R7$()','i.JRh(i.bMT(2,20,"nextGameProfiles.title"))'];
    let gpuLast=1;
    gpuOptions.forEach(([key,label],k)=>{const n=3+k*5,q=JSON.stringify(key),l=JSON.stringify("nextGameProfiles."+label);gpuCreate.push('i.j41('+n+',"div"),i.j41('+(n+1)+',"mat-checkbox",0),i.mxI("ngModelChange",function(v){i.eBV(ei);return i.Njj(Rt.set('+q+',v))}),i.j41('+(n+2)+',"span",1),i.EFF('+(n+3)+'),i.nI1('+(n+4)+',"translate"),i.k0s()()()');gpuUpdate.push('i.R7$('+(n+1-gpuLast)+')','i.AVh("igo-notification-mat",Rt.nativeClass)','i.R50("ngModel",Rt.events['+q+'])','i.Y8G("disabled",!Rt.loaded||Rt.busy)','i.R7$()','i.Y8G("ngClass",Rt.rowClass)','i.R7$()','i.JRh(i.bMT('+(n+4)+','+(22+2*k)+','+l+'))');gpuLast=n+3;});
    const gpuEntry='let NextGpuNotifyEntry=(()=>{class rn{constructor(zone,feature){this.zone=zone;this.events={preference:true,default:true,runtime:true};this.loaded=!1;this.busy=!1;const tv=!!feature?.isTVMode(),large=!!feature?.enlargeIGOTextFont();this.rowClass=Mr(tv,!tv&&!large,!tv&&large);this.categoryClass=_o(tv,!tv&&!large,!tv&&large);this.nativeClass=!!feature?.isNvApp()&&!tv}ngOnInit(){const p=window.__nextNativeNotifier?.gpuPreferences;if(!p)return;this.p=p;this.off=p.subscribe(v=>this.zone.run(()=>{this.events=v.events;this.loaded=v.loaded}));p.ensureLoaded()}ngOnDestroy(){this.off?.()}set(key,v){if(!this.loaded||this.busy)return;this.busy=!0;this.p.setEvent(key,!!v).then(x=>this.zone.run(()=>this.events=x.events)).catch(()=>this.zone.run(()=>this.events=this.p.get().events)).finally(()=>this.zone.run(()=>this.busy=!1))}'+
        'static{this.\\u0275fac=function(Jt){return new(Jt||rn)(i.rXU(i.SKi),i.rXU(f.Rvq))}}'+
        'static{this.\\u0275cmp=i.VBU({type:rn,selectors:[["igo-next-gpu-notifier-entry"]],decls:18,vars:28,consts:[[1,"font-color-primary",3,"ngModelChange","ngModel","disabled"],[1,"font-color-primary",3,"ngClass"],[1,"notification-label","font-color-primary",3,"ngClass"]],template:function(Jt,Rt){if(1&Jt){const ei=i.RV6();'+gpuCreate.join(",")+'}2&Jt&&('+gpuUpdate.join(",")+')},dependencies:[n.YU,n.Sq,n.bT,a.$,c.j,m.DJ,m.sA,m.UI,Qe.PW,se.BC,se.vS,Ve.P2,Z.So,Se.tG,Ce.nM,Be.D9,s(21254).Q,s(47973).iV],styles:["[_nghost-%COMP%]{display:block}.notification-label[_ngcontent-%COMP%]{padding-block:12px}"]})}}return rn})();';
    add('owned OBS settings native page and notification entry',
        'let yo=(()=>{class rn extends r{constructor(Te,Jt,Rt,ei,tr,Ur,lo,wo,Lr,ns)',
        entry+page+gpuEntry+'let yo=(()=>{class rn extends r{constructor(Te,Jt,Rt,ei,tr,Ur,lo,wo,Lr,ns)');
    add("Game Profile notification category after native groups",
        'function no(rn,Di){if(1&rn&&(i.DNE(0,ji,3,3,"div",12),i.nrm(1,"nv-divider",13),i.j41(2,"div",14),i.DNE(3,Fo,2,1,"div",15),i.k0s()),2&rn){const Te=i.XpG();i.Y8G("ngIf",Te.isNvApp),i.R7$(3),i.Y8G("ngForOf",Te.notifications)}}',
        'function no(rn,Di){if(1&rn&&(i.DNE(0,ji,3,3,"div",12),i.nrm(1,"nv-divider",13),i.j41(2,"div",14),i.DNE(3,Fo,2,1,"div",15),i.nrm(4,"igo-next-gpu-notifier-entry"),i.k0s()),2&rn){const Te=i.XpG();i.Y8G("ngIf",Te.isNvApp),i.R7$(3),i.Y8G("ngForOf",Te.notifications)}}');
    add('native Notifications extends row count only',
        'selectors:[["igo-notifications"]],features:[i.Vt3],decls:9,vars:13',
        'selectors:[["igo-notifications"]],features:[i.Vt3],decls:10,vars:13');
    add('native OBS row appended after all notification controls',
        'i.DNE(6,Pi,4,3,"ng-container",5)(7,no,4,2,"ng-template",null,0,i.C5r),i.k0s()',
        'i.DNE(6,Pi,4,3,"ng-container",5)(7,no,5,2,"ng-template",null,0,i.C5r),i.nrm(9,"igo-next-obs-entry"),i.k0s()');
    add('native Notifications imports owned OBS item',
        'dependencies:[n.YU,n.Sq,n.bT,a.$,m.DJ,m.sA,m.UI,Qe.PW,se.BC,se.vS,Ve.P2,Z.So,Se.tG,Ce.nM,Be.D9],styles:',
        'dependencies:[n.YU,n.Sq,n.bT,a.$,m.DJ,m.sA,m.UI,Qe.PW,se.BC,se.vS,Ve.P2,Z.So,Se.tG,Ce.nM,Be.D9,NextObsEntry,NextGpuNotifyEntry],styles:');
    add('native OBS settings subpage route',
        '{path:"notifications",component:yo,data:{level:2}},{path:"shortcuts",component:qn,data:{level:2}}',
        '{path:"notifications",component:yo,data:{level:2}},{path:"obs",component:NextObsSettingsPage,data:{level:3}},{path:"shortcuts",component:qn,data:{level:2}}');
};