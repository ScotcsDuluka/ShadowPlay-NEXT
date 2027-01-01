'use strict';
// Preserve original NVIDIA notification component, templates, card styling and
// window-state service. Extend only local NEXT routing and native card catalog.
module.exports=function(add){
    const local='window.__nextNativeNotifier&&"GFE"===this.igoConfig.branding';
    const source='decls:5,vars:3,consts:[["outletigo","outlet"],[4,"ngIf"],["class","sidebar","fxFlexFill","",3,"ngClass",4,"ngIf"],["fxFlexFill","",1,"sidebar",3,"ngClass"],["name","igo"]]';
    add('native three-slot notifier host metadata',source,
        source.replace('decls:5','decls:7').replace('["name","igo"]]','["name","igo"],["next-notifier-secondary",""]]'));
    add('native three-slot notifier siblings',
        'c.nrm(3,"nv-osd"),c.DNE(4,Ai,1,0,"igo-input-control",1)),2&st&&',
        'c.nrm(3,"nv-osd"),c.DNE(4,Ai,1,0,"igo-input-control",1),c.nrm(5,"nv-osc-notifier",5),c.nrm(6,"nv-osc-notifier",5)),2&st&&');
    const lifecycle='ngAfterViewInit(){this.renderer.addClass(this.el.nativeElement,"notifier-slider"),';
    add('native notifier secondary cells inactive outside local NEXT',lifecycle,
        'ngAfterViewInit(){if(this.el.nativeElement.hasAttribute("next-notifier-secondary")&&!('+local+')){this.events={unsubscribe(){}};return;}this.renderer.addClass(this.el.nativeElement,"notifier-slider"),');
    const subscribe='this.events=this.oscNotificationService.getOscEvents().subscribe(ae=>{const{thumb:st,...Ct}=ae;this.logger.info("got message: ",Ct),this.oscDisplayService.getIsUIAllowed()&&(ae.selection===r.EdA.Empty?this.close():this.setupNotifier(ae))})';
    add('native notifier subscribes only once through local scheduler',subscribe,
        'this.events=('+local+')?window.__nextNativeNotifier.register(this):'+subscribe.slice('this.events='.length));
    add('native notifier inject Angular zone into managed slot',
        'constructor(ae,st,Ct,$n,Gi,Sr,Wr,ao,Ir){this.loggingService=ae,this.oscDisplayService=st,this.oscNotificationService=Ct',
        'constructor(ae,st,Ct,$n,Gi,Sr,Wr,ao,Ir,nextZone,nextKeyHelper){this.nextKeyHelper=nextKeyHelper,this.nextZone=nextZone,this.loggingService=ae,this.oscDisplayService=st,this.oscNotificationService=Ct');
    add('native notifier Angular zone factory',
        'c.rXU(m.J6),c.rXU(r.Bqk),c.rXU(r.mbZ),c.rXU(c.aKT),c.rXU(c.sFG),c.rXU(Se.c$),c.rXU(m.iH),c.rXU(r.Rvq),c.rXU(r.k$F))}}static{this.\\u0275cmp=c.VBU({type:Rn,selectors:[["nv-osc-notifier"]]',
        'c.rXU(m.J6),c.rXU(r.Bqk),c.rXU(r.mbZ),c.rXU(c.aKT),c.rXU(c.sFG),c.rXU(Se.c$),c.rXU(m.iH),c.rXU(r.Rvq),c.rXU(r.k$F),c.rXU(c.SKi),c.rXU(m.Ho))}}static{this.\\u0275cmp=c.VBU({type:Rn,selectors:[["nv-osc-notifier"]]');
    add('native notifier reuses text measurement canvas without changing native metrics',
        'getWidthOfText(ae,st,Ct){return this.renderer.createElement("canvas").getContext("2d").measureText(ae).width}',
        'getWidthOfText(ae,st,Ct){if(!this.nextManaged)return this.renderer.createElement("canvas").getContext("2d").measureText(ae).width;return (this.nextMeasureContext??=this.renderer.createElement("canvas").getContext("2d")).measureText(ae).width}');
    add('native grouped slide reuses display ownership without duplicate open',
        'DOMRect.fromRect({x:1920-st,y:90,width:st,height:this.tvMode?309:240}),this.oscDisplayService.setNotificationStart(),this.oscDisplayService.openNonInteractiveOSC();const Sr=this.getWidthOfText',
        'DOMRect.fromRect({x:1920-st,y:90,width:st,height:this.tvMode?309:240});if(!(this.nextManaged&&window.__nextNativeNotifier.reuseSlot(this))){this.oscDisplayService.setNotificationStart();this.oscDisplayService.openNonInteractiveOSC()}const Sr=this.getWidthOfText');
    add('native notifier lays out the final visual slot before slide entry',
        'this.changeClass(Sr>(this.tvMode?500:525)?"tall":Sr>(this.tvMode?250:290)?"large":"small"),this.renderer.addClass(this.el.nativeElement,this.isRTLLayout?"notifier-open-rtl":"notifier-open");const Ir',
        'this.changeClass(this.nextGpuCard?"small":Sr>(this.tvMode?500:525)?"tall":Sr>(this.tvMode?250:290)?"large":"small");if(this.nextManaged)window.__nextNativeNotifier.prepareOpen(this);this.renderer.addClass(this.el.nativeElement,this.isRTLLayout?"notifier-open-rtl":"notifier-open");const Ir');
    add('native notifier scheduler owns exactly one expiry per real cell',
        'this.renderer.addClass(this.el.nativeElement,this.isRTLLayout?"notifier-open-rtl":"notifier-open");const Ir=(0,Bs.Y)(1e3).subscribe',
        'this.renderer.addClass(this.el.nativeElement,this.isRTLLayout?"notifier-open-rtl":"notifier-open");if(this.nextManaged){window.__nextNativeNotifier.opened(this,ae);return;}const Ir=(0,Bs.Y)(1e3).subscribe');
    add('native notifier scheduler preserves slide-out and balances display ownership',
        'close(){this.isOpen=!1,this.renderer.removeClass(this.el.nativeElement,"notifier-flip"),',
        'close(){if(this.nextManaged)return window.__nextNativeNotifier.close(this);this.isOpen=!1,this.renderer.removeClass(this.el.nativeElement,"notifier-flip"),');
    add('native notifier clone catalog entry, ignore unknown selection',
        'setupNotifier(ae){const st=(0,Va.find)(La,Sr=>Sr.id===ae.selection);',
        'setupNotifier(ae){const nextSource=(0,Va.find)(La,Sr=>Sr.id===ae.selection);if(!nextSource)return;const st={...nextSource};');
    // GPU-only native title/subtitle: preserve the ordinary card and translate
    // exactly the retired adapter strings. Program and adapter names are data,
    // not translation keys (except the explicit default-unavailable subtitle).
    add('native GPU card selects old localized title and actual adapter subtitle',
        'const Gi=this.translateService.instant(this.pickAlternateMessages(ae.alternateNotificationData.useAlternativeMessage,st),{arg1:Ct,arg2:$n});if(ae.flip)',
        'this.nextGameCard=!!(this.nextManaged&&ae.nextGameDetected&&ae.selection===112);this.nextGpuCard=this.nextGameCard||!!(this.nextManaged&&ae.nextGpu&&(ae.selection===109||ae.selection===110));this.nextGpuSubtext=this.nextGameCard?this.translateService.instant("nextGameProfiles.notifierOpenShare",{arg1:this.nextKeyHelper.shortcutToString(ae.nextGameShortcut)}):this.nextGpuCard?(ae.nextGpuDefault&&!ae.nextGpuAdapter?this.translateService.instant("nextGameProfiles.notifierSystemDefaultUnavailable"):ae.nextGpuAdapter||ae.arg2):"";const Gi=this.nextGameCard?ae.arg1:this.nextGpuCard?this.translateService.instant(ae.selection===110?"nextGameProfiles.notifierRuntime":ae.nextGpuDefault?"nextGameProfiles.notifierDefault":"nextGameProfiles.notifierPreference",{arg1:ae.arg1,arg2:"GPU"}):this.nextManaged&&ae.selection===111&&/^\\d{1,10}\\.\\d{1,10}\\.\\d{1,10}$/.test(ae.nextOntologyVersion)?((this.translateService.currentLang||"").toLowerCase().startsWith("th")?"อัปเดต Application Ontology":"Game catalog updated")+" "+ae.nextOntologyVersion:this.translateService.instant(this.pickAlternateMessages(ae.alternateNotificationData.useAlternativeMessage,st),{arg1:Ct,arg2:$n});if(ae.flip)');
    const templateAnchor='selectors:[["nv-osc-notifier"]],decls:7,vars:13,consts:';
    add('native GPU subtitle compiler metadata',templateAnchor,templateAnchor.replace('decls:7,vars:13','decls:8,vars:14'));
    add('native GPU subtitle template and conditional class','["fxFlex","none",1,"notifier-icon",3,"src"],[3,"svgIcon"]],template:function(st,Ct){1&st&&(c.j41(0,"div",0)(1,"div",1)(2,"div",2)',
        '["fxFlex","none",1,"notifier-icon",3,"src"],[3,"svgIcon"],["class","next-gpu-subtext",4,"ngIf"],[1,"next-gpu-subtext",3,"title"]],template:function(st,Ct){1&st&&(c.j41(0,"div",0)(1,"div",1)(2,"div",2)');
    add('native GPU subtitle only in GPU mode','c.j41(5,"div",5),c.EFF(6),c.k0s()()()),2&st&&(c.Y8G("ngClass",c.l_i(8,qs,Ct.rtxHdrMode,Ct.nativeHdrMode)),c.R7$(),c.Y8G("ngClass",c.eq3(11,ks,Ct.notifierWordBreak))',
        'c.j41(5,"div",5),c.EFF(6),c.DNE(7,function NextGpuSubtitle(st){1&st&&(c.j41(0,"span",9),c.EFF(1),c.k0s()),2&st&&(()=>{const next=c.XpG();c.Y8G("title",next.nextGpuSubtext);c.R7$();c.JRh(next.nextGpuSubtext)})()},2,2,"span",8),c.k0s()()()),2&st&&(c.Y8G("ngClass",c.l_i(9,qs,Ct.rtxHdrMode,Ct.nativeHdrMode)),c.R7$(),c.Y8G("ngClass",c.eq3(12,ks,Ct.notifierWordBreak))');
    add('native GPU subtitle visibility binding','c.R7$(2),c.JRh(Ct.notifierMessage))},dependencies:[I.YU,I.bT,V.DJ,V.sA,V.UI,T.PW,E.An]',
        'c.R7$(2),c.JRh(Ct.notifierMessage),c.R7$(),c.Y8G("ngIf",Ct.nextGpuCard))},dependencies:[I.YU,I.bT,V.DJ,V.sA,V.UI,T.PW,E.An]');
    const record='{id:r.EdA.RecordStopped,icon:"record",iconColor:"icon-normal",message:"notification.ManualRecordStopped"}';
    // Genuine OBS-only events absent from the old GFE catalog are explicit local
    // definitions using the native icons/labels, never conflated with GFN.
    const extra=[
        {id:101,icon:'record',iconColor:'icon-normal',message:'Recording paused'},
        {id:102,icon:'record',iconColor:'icon-highlighted',message:'Recording resumed'},
        {id:103,icon:'broadcast',iconColor:'icon-highlighted',message:'Broadcast has started'},
        {id:104,icon:'broadcast',iconColor:'icon-normal',message:'Broadcast stopped'},
        {id:105,icon:'replay',iconColor:'icon-highlighted',message:'Instant Replay saved'},
        {id:106,icon:'bell',iconColor:'icon-normal',message:'Test notification - Normal (preview)'},
        {id:107,icon:'record',iconColor:'icon-highlighted',message:'Test notification - On (preview)'},
        {id:108,icon:'record',iconColor:'icon-normal',message:'Test notification - Off (preview)'},
        {id:109,icon:'',iconColor:'icon-normal',message:'nextGameProfiles.notifierPreference',wordBreak:'break-word'},
        {id:110,icon:'',iconColor:'icon-normal',message:'nextGameProfiles.notifierRuntime',wordBreak:'break-word'},
        {id:111,icon:'nvidia_symbol',iconColor:'icon-preview notifier-icon-large',iconBackground:'icon-green-bg',message:'Game catalog updated',wordBreak:'break-word'},{id:112,icon:'gameplay',iconColor:'icon-normal',message:'nextGameProfiles.notifierOpenShare',wordBreak:'break-word'},{id:113,icon:'warning',iconColor:'icon-warning',message:'Screenshot failed',wordBreak:'break-word'}
    ].map(x=>JSON.stringify(x)).join(',');
    add('native catalog local OBS-only paused/resumed/broadcast and no-duration replay',record,record+','+extra);
        // The current native template has one black panel with a green border.
    // A managed, update-only parked accent is the legacy green panel equivalent.
    const slider='.notifier-slider[_nghost-%COMP%]{perspective:800px}';
    add('legacy native notifier update parked accent behind black panel',slider,
        slider+'.next-notifier-dance[_nghost-%COMP%]::before{content:var(--next-dance-content, none);position:absolute;pointer-events:none;z-index:199;top:var(--next-dance-top);right:var(--next-dance-right);left:var(--next-dance-left);width:var(--next-dance-width);height:var(--next-dance-height);background-color:var(--next-notifier-secondary,var(--accent-500));clip-path:inset(-1px var(--next-dance-mask-right,100%) -1px var(--next-dance-mask-left,0px));transition:var(--next-dance-mask-transition,top .25s cubic-bezier(0,0,.2,1))}.next-notifier-black-motion[_nghost-%COMP%]::after{content:var(--next-dance-content, none);position:absolute;pointer-events:none;z-index:198;top:var(--next-dance-top);right:var(--next-dance-right);left:var(--next-dance-left);width:var(--next-dance-width);height:var(--next-dance-height);box-shadow:var(--next-dance-shadow,none);transition:top .25s cubic-bezier(0,0,.2,1)}.next-notifier-black-motion[_nghost-%COMP%] > .notifier-black[_ngcontent-%COMP%]{box-shadow:none}');
for(const [name,anchor] of [
        ['small','.notifier-black[_ngcontent-%COMP%]{box-sizing:border-box;position:absolute;overflow:hidden;width:300px;height:90px;top:105px;'],
        ['large','.notifier-large[_nghost-%COMP%] > .notifier-black[_ngcontent-%COMP%]{width:330px;height:124px;top:90px}'],
        ['tall','.notifier-tall[_nghost-%COMP%] > .notifier-black[_ngcontent-%COMP%]{width:330px;height:150px;top:90px}']
    ])add('native notifier '+name+' slot offset',anchor,anchor.replace(/top:(\d+)px/,'top:calc($1px + var(--next-notifier-offset, 0px))'));
        // Styles apply solely through explicit per-cell opt-in classes. Null
    // preferences never override the original theme, HDR or icon colors.
    const colorEnd='.tv-view   .notifier-tall[_nghost-%COMP%] > .notifier-black[_ngcontent-%COMP%]{width:562px;height:250px}';
    add('native Notifier explicit appearance color overrides',colorEnd,colorEnd+
        '.next-notifier-custom-primary[_nghost-%COMP%] > .notifier-black[_ngcontent-%COMP%]{background-color:var(--next-notifier-primary)!important}'+
        '.next-notifier-custom-secondary[_nghost-%COMP%] > .notifier-black[_ngcontent-%COMP%]{border-left-color:var(--next-notifier-secondary)!important;border-right-color:var(--next-notifier-secondary)!important}'+
        '.next-notifier-custom-text[_nghost-%COMP%] .notifier-text[_ngcontent-%COMP%]{color:var(--next-notifier-text)!important}'+
        '.next-notifier-custom-icon[_nghost-%COMP%] mat-icon[_ngcontent-%COMP%]{color:var(--next-notifier-icon)!important}'+
        '.next-notifier-gpu[_nghost-%COMP%] > .notifier-black[_ngcontent-%COMP%]{width:var(--next-gpu-width,380px);height:90px;top:calc(105px + var(--next-notifier-offset,0px))}'+
        '.isLtr.next-notifier-gpu[_nghost-%COMP%]:not(.notifier-open) > .notifier-black[_ngcontent-%COMP%],.isLtr .next-notifier-gpu[_nghost-%COMP%]:not(.notifier-open) > .notifier-black[_ngcontent-%COMP%]{right:calc(-1 * var(--next-gpu-width,380px) - 30px);border-left-width:var(--next-gpu-width,380px)}'+
        '.isRtl.next-notifier-gpu[_nghost-%COMP%]:not(.notifier-open-rtl) > .notifier-black[_ngcontent-%COMP%],.isRtl .next-notifier-gpu[_nghost-%COMP%]:not(.notifier-open-rtl) > .notifier-black[_ngcontent-%COMP%]{left:calc(-1 * var(--next-gpu-width,380px) - 30px);border-right-width:var(--next-gpu-width,380px)}'+
        '.next-notifier-gpu[_nghost-%COMP%] .notifier-icon-container[_ngcontent-%COMP%]{width:56px;height:56px;margin:0 16px}'+
        '.next-notifier-gpu[_nghost-%COMP%] .notifier-icon[_ngcontent-%COMP%]{width:56px;height:56px;object-fit:contain;font-size:56px}'+
        '.next-notifier-gpu[_nghost-%COMP%] .notifier-text[_ngcontent-%COMP%]{box-sizing:border-box;min-width:0;flex:1;width:auto;font-family:NEXT-MiSans-Thai,Segoe UI,sans-serif;font-size:16px;line-height:1.2;font-weight:400;overflow:hidden;display:block;white-space:nowrap;text-overflow:ellipsis}'+
        '.next-notifier-gpu[_nghost-%COMP%] .next-gpu-subtext[_ngcontent-%COMP%]{display:block;font-size:14px;line-height:1.35;font-weight:400;margin-top:2px;opacity:.85;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}');
for(const side of ['right','left']){
        const closed='transition:'+side+' .25s cubic-bezier(.4,0,1,1) .25s,border-'+(side==='right'?'left':'right')+'-width .25s cubic-bezier(.4,0,1,1) 0s;';
        add('native notifier '+side+' preserves independent slot glide during normal exit',closed,closed.slice(0,-1)+',top .25s cubic-bezier(0,0,.2,1);');
        const anchor='transition:'+side+' .25s cubic-bezier(0,0,.2,1) 0s,border-'+(side==='right'?'left':'right')+'-width .25s cubic-bezier(0,0,.2,1) .25s;'+side+':0;';
        add('native notifier '+side+' preserves horizontal slide and animates slot position',anchor,anchor.replace(';'+side+':0;',',top .25s cubic-bezier(0,0,.2,1);'+side+':0;'));
    }
};