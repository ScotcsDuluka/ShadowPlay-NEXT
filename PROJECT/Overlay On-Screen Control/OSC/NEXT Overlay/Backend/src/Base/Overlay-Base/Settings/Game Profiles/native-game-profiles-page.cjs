'use strict';
const stateMethods=require('./game-profile-state.cjs');
const dictionary=require('./game-profile-locales.cjs');

// A native Angular Settings child. Preserve vendor-built controls, themes,
// focus handling and sidebar transitions. No DOM overlay or geometry edits.
module.exports=function(add,vendorText){
    // The native FallbackTranslationLoader already fetches the selected vendor locale.
    // Extend just our namespace in memory, using the same native pipe, fallback and language-change events.
    // Preserve the original locale response/error path and all existing vendor keys.
    const loader='getTranslation(ce){let oe;return oe=this.config.localeFileHashes&&this.config.localeFileHashes[ce]?`${this.prefix}${ce}.${this.config.localeFileHashes[ce]}${this.suffix}`:`${this.prefix}${ce}${this.suffix}`,this.http.get(oe)}';
    add('native Game Profiles 28-locale translation loader namespace',loader,loader.replace('this.http.get(oe)','this.http.get(oe).pipe((0,c.T)(data=>{if(!data||typeof data!=="object"||Array.isArray(data))return data;const locales='+JSON.stringify(dictionary)+',locale=String(ce||"").replace("-","_");return {...data,nextGameProfiles:{...locales.en_US,...(locales[locale]||{})}}}))'));
    const base='[_nghost-%COMP%]{flex:1;position:absolute;width:100%;height:100%;box-sizing:border-box}';
    const nativeAudioAt=vendorText.indexOf('selectors:[["igo-audio"]]');
    if(nativeAudioAt<0||!vendorText.slice(nativeAudioAt,nativeAudioAt+15000).includes(base))
        throw Error('Native Settings host layout unavailable');
    // Main Menu native entry. The editor routes remain under the lazy Settings module.
    const mainSelector='selectors:[["app-main-menu"]]';
    const mainAt=vendorText.indexOf(mainSelector);
    if(mainAt<0) throw Error("Main menu vendor selector unavailable");
    const constStart=vendorText.indexOf("consts:[",mainAt)+7;
    const constEnd=vendorText.indexOf("],template:function(jt,gn)",constStart)+1;
    const nativeConsts=JSON.parse(vendorText.slice(constStart,constEnd));
    const rowConst=nativeConsts.length;
    const rowTail='["svgIcon","logout","titleString","mainMenu.QuitGame",3,"clicked","titleArg","subTitle","subtitleVisible"]],template:function(jt,gn)';
    add("native Game Profiles main menu constants",rowTail,rowTail.replace("]],template",'],["svgIcon","gameplay","titleString","nextGameProfiles.title","subTitle","nextGameProfiles.preference",3,"clicked","chevron","subtitleVisible"]],template'));
    const mainDecl='selectors:[["app-main-menu"]],viewQuery:function(jt,gn){if(1&jt&&f.GBs(W,5,f.c1b),2&jt){let ui;f.mGM(ui=f.lsd())&&(gn.tc=ui.first)}},decls:18,vars:13';
    add("native Game Profiles main menu declaration",mainDecl,mainDecl.replace("decls:18,vars:13","decls:19,vars:14"));
    const rowFn='function NextGameProfilesMainRow(bt,bn){if(1&bt){const Pt=f.RV6();f.j41(0,"nv-item-button",'+rowConst+'),f.bIt("clicked",function(){f.eBV(Pt);const gn=f.XpG();return f.Njj(gn.onGameProfilesClicked())}),f.k0s()}2&bt&&f.Y8G("chevron",!0)("subtitleVisible",!0)}';
    add("native Game Profiles main menu row template","function rt(bt,bn){",rowFn+"function rt(bt,bn){");
    const mainTail='(8,be,1,1,"nv-item-button",6),f.k0s(),f.qex(9),f.nrm(10,"nv-divider",7)';
    add("native Game Profiles main menu insert",mainTail,mainTail.replace("f.k0s(),f.qex(9)",'f.k0s(),f.DNE(18,NextGameProfilesMainRow,1,2,"ng-container",3),f.qex(9)'));
    const bindings='f.R7$(),f.Y8G("ngIf",gn.gfnIntegration))},dependencies:[n.YU,n.bT,N.DJ,N.UI,L.PW,E.$,g.j,R.X,B.I,X.P2,H.tG,Me,G]';
    add("native Game Profiles main menu visibility",bindings,bindings.replace('gn.gfnIntegration))','gn.gfnIntegration),f.R7$(3),f.Y8G("ngIf",!gn.isGfn))'));
    const menuNav='onSettingsClicked(){this.logger.info("Settings clicked"),this.navigationService.navigate(["../settings/settings"],{relativeTo:this.route.parent,skipLocationChange:!0},M.jby.settings)}';
    add("native Game Profiles main menu navigation",menuNav,menuNav+'onGameProfilesClicked(){return this.navigationService.navigate(["../settings/game-profiles"],{relativeTo:this.route.parent,skipLocationChange:!0},M.jby.settings)}');

    const css=base+'[_nghost-%COMP%]{overflow-y:auto;padding:16px;box-sizing:border-box}'+
        '.next-gp-panel[_ngcontent-%COMP%]{display:flex;flex-direction:column;gap:8px;min-width:0;min-height:100%}'+
        '.next-gp-label[_ngcontent-%COMP%]{padding-top:8px;font-weight:500}'+
        '.next-gp-section[_ngcontent-%COMP%]{display:flex;flex-direction:column;gap:8px;padding:8px 0}'+
        '[_ngcontent-%COMP%][hidden]{display:none!important}'+
        '.next-gp-primary[_ngcontent-%COMP%]{align-self:flex-end}'+
        '.next-gp-editor[_ngcontent-%COMP%]{flex:1;min-width:0}'+
        '.next-gp-footer[_ngcontent-%COMP%]{margin-top:auto;display:flex;justify-content:space-between;align-items:center;gap:8px;padding-top:16px;flex-wrap:wrap}'+
        '.next-gp-footer-action[_ngcontent-%COMP%]{display:flex;gap:8px;margin-inline-start:auto}'+
        '.next-gp-list[_ngcontent-%COMP%]{display:flex;flex-direction:column;gap:0;min-width:0}'+
        '.next-gp-list[_ngcontent-%COMP%] nv-item-button[_ngcontent-%COMP%]{display:flex;min-width:0;width:100%;align-self:stretch}'+
        '.next-gp-heading[_ngcontent-%COMP%]{font-weight:600;overflow-wrap:anywhere;padding:8px 0 4px}'+
        '.next-gp-heading-row[_ngcontent-%COMP%]{display:flex;align-items:center;justify-content:space-between;gap:8px}'+
        '.next-gp-game-row[_ngcontent-%COMP%]{display:flex;align-items:center;min-width:0}'+
        '.next-gp-game-icon[_ngcontent-%COMP%]{width:40px;height:40px;object-fit:contain;flex:none}.next-gp-icon-slot[_ngcontent-%COMP%]{width:40px;height:40px;display:flex;align-items:center;justify-content:center;flex:none;margin-inline-start:12px}.next-gp-detail-icon[_ngcontent-%COMP%]{width:56px;height:56px;object-fit:contain;align-self:center;margin:4px 0 8px}'+
        '.next-gp-game-row[_ngcontent-%COMP%] nv-item-button[_ngcontent-%COMP%]{flex:1}'+
        '.next-gp-actions[_ngcontent-%COMP%]{display:flex;gap:8px;flex-wrap:wrap;align-items:center;padding:4px 0}'+
        '.next-gp-detail[_ngcontent-%COMP%]{overflow-wrap:anywhere;word-break:break-word}'+
        'nv-dropdown[_ngcontent-%COMP%],nv-input[_ngcontent-%COMP%]{min-width:0;flex:0 0 auto}'+
        '.next-gp-status[_ngcontent-%COMP%]{overflow-wrap:anywhere;white-space:pre-wrap}.next-gp-status[_ngcontent-%COMP%]:empty,.next-gp-detail[_ngcontent-%COMP%]:empty{display:none}';
    const consts=[
        ["fxLayout","column",1,"next-gp-panel","nv-hig"],
        [1,"font-body1","font-color-primary","next-gp-label"],
        [1,"font-body2","font-color-secondary","next-gp-detail"],
        [3,"selectionChanged","selection","input","disabled"],
        [3,"stringChange","text","textMaxLength","disabled"],
        ["fxLayout","row",1,"next-gp-actions"],
        ["mat-raised-button","","color","accent",1,"font-button2",3,"click","disabled"],
        ["mat-button","",1,"font-button2",3,"click","disabled"],
        ["marginNotReq","true"],
        ["role","status","aria-live","polite",1,"font-body2","font-color-secondary","next-gp-status"],
        [1,"next-gp-section",3,"hidden"],
        ["fxLayout","row",1,"next-gp-actions","next-gp-primary"],
        [1,"font-body2","font-color-secondary","next-gp-detail",3,"hidden"],
        [1,"next-gp-list"],
        [4,"ngFor","ngForOf","ngForTrackBy"],
        ["svgIcon","gameplay",3,"clicked","titleString","subTitle","chevron","disabled","tvRightIconExtraPadding"],
        [3,"clicked","titleString","subText","disabled","tvRightIconExtraPadding"],
        [1,"font-sub1","font-color-primary","next-gp-heading"],
        ["svgIcon","add","titleString","nextGameProfiles.browse",3,"clicked","disabled","chevron","tvRightIconExtraPadding"],
        ["svgIcon","gameplay","titleString","nextGameProfiles.running",3,"clicked","disabled","chevron","tvRightIconExtraPadding"],
        [3,"clicked","titleString","chevron","disabled","tvRightIconExtraPadding"],
        [1,"next-gp-game-row"],
        ["class","next-gp-game-icon",3,"src",4,"ngIf"],
        [1,"next-gp-game-icon",3,"src"],
        [3,"clicked","svgIcon","titleString","subTitle","chevron","disabled","tvRightIconExtraPadding"],
        [1,"next-gp-heading-row"],
        [1,"next-gp-section","next-gp-editor",3,"hidden"],
        [1,"next-gp-footer"],
        [1,"next-gp-footer-action",3,"hidden"],
        ["svgIcon","add","titleString","nextGameProfiles.browseFile",3,"clicked","disabled","chevron","tvRightIconExtraPadding"],
        [1,"next-gp-icon-slot"],
        ["class","next-gp-detail-icon",3,"src",4,"ngIf"],
        [1,"next-gp-detail-icon",3,"src"]
    ];
    const create=[],update=[],pipes=[];let decls=0,vars=0,previous=0;
    function open(tag,c){const idx=decls++;create.push('i.j41('+idx+','+JSON.stringify(tag)+(c===undefined?'':','+c)+')');return idx}
    function close(){create.push('i.k0s()')}
    function bare(tag,c){const idx=decls++;create.push('i.nrm('+idx+','+JSON.stringify(tag)+','+c+')')}
    function listen(prop,body){create.push('i.bIt('+JSON.stringify(prop)+',function(value){i.eBV(ei);return i.Njj('+body+')})')}
    function bind(idx,parts,count){
        const delta=idx-previous;if(delta<0)throw Error('Angular binding index moved backward');
        if(delta)update.push('i.R7$('+(delta===1?'':delta)+')');
        update.push(parts);previous=idx;vars+=count;
    }
    function caption(key,translated){
        const idx=decls++;
        if(!translated){create.push('i.EFF('+idx+','+JSON.stringify(key)+')');return}
        const pipeIdx=decls++;create.push('i.EFF('+idx+')','i.nI1('+pipeIdx+',"translate")');
        const placeholder='__NEXT_GP_PIPE_'+pipes.length+'__';
        pipes.push(placeholder);
        bind(idx,'i.JRh(i.bMT('+pipeIdx+','+placeholder+','+JSON.stringify(key)+'))',1);
    }
    function label(key,translated=false,c=1){open('div',c);caption(key,translated);close()}
    function detail(prop,c=2,translated=false,rawDetail){
        const host=open('div',c);if(rawDetail)bind(host,'i.BMQ("title",Rt.'+rawDetail+'||null)',1);
        const idx=decls++;create.push('i.EFF('+idx+')');
        if(translated){const pipeIdx=decls++;create.push('i.nI1('+pipeIdx+',"translate")');const placeholder='__NEXT_GP_PIPE_'+pipes.length+'__';pipes.push(placeholder);bind(idx,'i.JRh(Rt.'+prop+'?i.bMT('+pipeIdx+','+placeholder+',Rt.'+prop+'):"")',1)}else bind(idx,'i.JRh(Rt.'+prop+')',1);
        close();
    }
    function dropdown(labels,index,handler,disabled){
        const idx=open('nv-dropdown',3);listen('selectionChanged','Rt.'+handler+'(value)');close();
        bind(idx,'i.Y8G("input",Rt.'+labels+')("selection",Rt.'+index+')("disabled",'+disabled+')',3);
    }
    function action(c,key,method,disabled,translated=false){
        const idx=open('button',c);listen('click','Rt.'+method+'()');
        bind(idx,'i.Y8G("disabled",'+disabled+')',1);
        caption(key,translated);close();
    }
    function section(hidden){const idx=open('section',10);bind(idx,'i.Y8G("hidden",'+hidden+')',1)}
    function rows(template,expr,decl,varsCount){
        const idx=decls++;create.push('i.DNE('+idx+','+template+','+decl+','+varsCount+',"ng-container",14)');
        bind(idx,'i.Y8G("ngForOf",'+expr+')("ngForTrackBy",Rt.rowKey)',2)
    }
    function item(c,method){const idx=open('nv-item-button',c);listen('clicked','Rt.'+method+'()');close();bind(idx,'i.Y8G("disabled",Rt.busy||!Rt.loaded)("chevron",!0)("tvRightIconExtraPadding",!1)',3)}
    open('div',0);
    section('Rt.pageKind!=="main"');
    open('div',13);
    item(18,'openAddPage');
    close();
    bare('nv-divider',8);
    label('nvcamera.Profiles',true);
    open('div',13);
    rows('NextGPProfileRow','Rt.profiles',4,7);
    close();
    detail('statusText',9,true,'statusDetail');
    detail('statusNotice',2,true);
    detail('refreshNotice',2,true);
    close();
    section('Rt.pageKind!=="running"');
    open('div',11);
    action(7,'nextGameProfiles.refresh','refreshRunningGames','Rt.busy||!Rt.loaded',true);
    close();
    open('div',13);
    rows('NextGPRunningRow','Rt.games',4,7);
    close();
    detail('statusText',9,true,'statusDetail');
    bare('nv-divider',8);
    open('div',13);item(29,'pickExecutable');close();
    close();
    const editor=open('section',26);bind(editor,'i.Y8G("hidden",Rt.pageKind!=="detail"||!Rt.exePath)',1);
    const detailIcon=decls++;create.push('i.DNE('+detailIcon+',NextGPDetailIcon,1,1,"img",31)');bind(detailIcon,'i.Y8G("ngIf",Rt.safeIcon({iconDataUri:Rt.selectedIcon}))',1);
    label('nextGameProfiles.profileName',true);
    const name=open('nv-input',4);listen('stringChange','Rt.editName(value)');close();
    bind(name,'i.Y8G("text",Rt.name)("textMaxLength",128)("disabled",Rt.busy||!Rt.exePath)',3);
    label('nextGameProfiles.path',true);
    detail('exePath');
    bare('nv-divider',8);
    label('nextGameProfiles.preference',true);
    open('div',13);
    rows('NextGPGpuRow','Rt.adapterRows',1,4);
    close();
    label('nextGameProfiles.restart',true,2);
    detail('statusText',9,true,'statusDetail');
    detail('statusNotice',2,true);
    detail('refreshNotice',2,true);
    section('!Rt.confirmRemove');
    label('nextGameProfiles.confirmRemove',true,2);
    open('div',5);
    action(7,'confirmation.cancel','cancelRemove','Rt.busy',true);
    action(6,'confirmation.remove','remove','!Rt.canRemove()||!Rt.confirmRemove',true);
    close();close();
    const footer=open('div',27);
    const removeSection=open('div',28);bind(removeSection,'i.Y8G("hidden",!Rt.profileExists||Rt.confirmRemove)',1);
    action(7,'confirmation.remove','removeSelected','!Rt.canRemove()||Rt.confirmRemove',true);close();
    const editActions=open('div',28);bind(editActions,'i.Y8G("hidden",!Rt.profileExists||Rt.confirmRemove)',1);
    action(6,'nextGameProfiles.apply','apply','!Rt.canSave()||Rt.confirmRemove',true);close();
    const addActions=open('div',28);bind(addActions,'i.Y8G("hidden",Rt.profileExists)',1);
    action(6,'nextGameProfiles.add','apply','!Rt.canSave()',true);close();
    close();close();close();
    const rowTemplates=
        'function NextGPDetailIcon(F,C){if(1&F)i.nrm(0,"img",32);if(2&F){const page=i.XpG();i.Y8G("src",page.selectedIcon)}}'+
        'function NextGPIcon(F,C){if(1&F)i.nrm(0,"img",23);if(2&F){const row=i.XpG().$implicit;i.Y8G("src",row.iconDataUri)}}'+
        'function NextGPProfileRow(F,C){if(1&F){const v=i.RV6();i.j41(0,"div",21);i.j41(1,"div",30);i.DNE(2,NextGPIcon,1,1,"img",22);i.k0s();i.j41(3,"nv-item-button",24);i.bIt("clicked",function(){const row=i.eBV(v).$implicit;return i.Njj(i.XpG().pickSaved(row))});i.k0s()()}if(2&F){const row=C.$implicit,p=i.XpG(),icon=p.safeIcon(row);i.R7$(2);i.Y8G("ngIf",icon);i.R7$();i.Y8G("svgIcon",undefined)("titleString",row.name||p.plainName(row.exePath))("subTitle",p.profileGpu(row))("chevron",!0)("disabled",p.busy)("tvRightIconExtraPadding",!1)}}'+
        'function NextGPRunningRow(F,C){if(1&F){const v=i.RV6();i.j41(0,"div",21);i.j41(1,"div",30);i.DNE(2,NextGPIcon,1,1,"img",22);i.k0s();i.j41(3,"nv-item-button",24);i.bIt("clicked",function(){const row=i.eBV(v).$implicit;return i.Njj(i.XpG().pickRunning(row))});i.k0s()()}if(2&F){const row=C.$implicit,p=i.XpG(),icon=p.safeIcon(row);i.R7$(2);i.Y8G("ngIf",icon);i.R7$();i.Y8G("svgIcon",undefined)("titleString",row.name||p.plainName(row.exePath))("subTitle","")("chevron",!0)("disabled",p.busy)("tvRightIconExtraPadding",!1)}}'+
        'function NextGPGpuRow(F,C){if(1&F){const v=i.RV6();i.j41(0,"nv-item-button",16);i.bIt("clicked",function(){const row=i.eBV(v).$implicit;return i.Njj(i.XpG().selectAdapter(row.index))});i.k0s()}if(2&F){const row=C.$implicit,p=i.XpG();i.Y8G("titleString",row.label)("subText",p.adapterIndex===row.index?"✓":"")("disabled",p.busy||row.unavailable)("tvRightIconExtraPadding",!1)}}';
    let updateCode=update.join(',');
    pipes.forEach((placeholder,idx)=>{updateCode=updateCode.replace(placeholder,String(vars+idx*2))});
    vars+=pipes.length*2;
    const page=rowTemplates+'let NextGPTransfer=null;let NextGameProfilesPage=(()=>{class rn extends r{constructor(nav,route,appbar,injector){super(nav,route,appbar);this.zone=injector?.get(i.SKi);this.pageKind=route.snapshot.data.gpPage||"main";this.originPage="main";super.bar(({main:"nextGameProfiles.title",running:"nextGameProfiles.running",detail:"nvcamera.Details"})[this.pageKind])}'+
        'ngOnInit(){super.ngOnInit();this.initProfiles()}ngOnDestroy(){this.stopProfiles();super.ngOnDestroy()}'+
        'onBackClicked(){if(this.pageKind==="detail"){if(!this.busy)return this.sendPage(this.originPage,null,false);return}if(this.pageKind==="running")return this.sendPage("main",null,false);NextGPTransfer=null;return this.navigationService.navigate(["../main-menu"],{relativeTo:this.route.parent,skipLocationChange:!0},f.jby.mainMenu)}'+
        'sendPage(kind,row=null,refresh=false,origin=this.pageKind){NextGPTransfer={kind,row,refresh,origin,profiles:this.profiles,adapters:this.adapters,games:this.games,loaded:this.loaded};return this.navigationService.navigate(["../settings/"+({main:"game-profiles",running:"game-profiles-running",detail:"game-profiles-detail"})[kind]],{relativeTo:this.route.parent,skipLocationChange:!0},f.jby.settings)}'+
        'restorePage(){const transfer=NextGPTransfer;NextGPTransfer=null;if(!transfer||transfer.kind!==this.pageKind){if(this.pageKind!=="main"){this.navigationService.navigate(["../settings/game-profiles"],{relativeTo:this.route.parent,skipLocationChange:!0},f.jby.settings);return true}return false}this.normalizeProfiles(transfer);this.loaded=transfer.loaded;this.games=transfer.games||[];this.gameLabels=["settings.None",...this.games.map(row=>row.name)];this.originPage=transfer.origin==="running"?"running":"main";if(this.pageKind==="running"){this.showRunning=true;if(transfer.refresh||!this.games.length)this.refreshRunningGames();else this.setStatus();return true}if(this.pageKind==="detail"){const existing=this.profiles.find(p=>this.samePath(p.exePath,transfer.row?.exePath));if(existing)this.openGame(existing);else {this.chooseRunning(transfer.row);this.draftSource=transfer.row?.draftSource||""}if(!this.exePath){this.sendPage(this.originPage);return true}return true}this.setStatus(this.profiles.length?"":"nextGameProfiles.noProfiles");return true}'+
        'openAddPage(){if(this.loaded&&!this.busy)this.sendPage("running",null,true)}pickSaved(row){if(this.loaded&&!this.busy)this.sendPage("detail",row,false,"main")}pickRunning(row){if(this.loaded&&!this.busy)this.sendPage("detail",{...row,draftSource:"running"},false,"running")}async pickExecutable(){await this.browse();if(this.alive&&this.showEditor&&this.exePath)this.sendPage("detail",{exePath:this.exePath,name:this.name,iconDataUri:this.selectedIcon,draftSource:"browse"},false,"running")}afterAdded(){this.sendPage("main")}afterRemoved(){this.sendPage("main")}'+
        'removeSelected(){if(this.confirmRemove)return this.remove();this.askRemove();if(this.confirmRemove)this.setStatus("nextGameProfiles.confirmRemove")}'+
        stateMethods+
        'static{this.\\u0275fac=function(Jt){return new(Jt||rn)(i.rXU(f.o_p),i.rXU(l.nX),i.rXU(f.gZv),i.rXU(i.zZn))}}'+
        'static{this.\\u0275cmp=i.VBU({type:rn,selectors:[["igo-next-game-profiles"]],features:[i.Vt3],decls:'+decls+',vars:'+vars+',consts:'+JSON.stringify(consts)+','+
        'template:function(Jt,Rt){if(1&Jt){const ei=i.RV6();'+create.join(',')+'}2&Jt&&('+updateCode+')},'+
        'dependencies:[n.YU,n.Sq,n.bT,a.$,c.j,m.DJ,m.sA,m.UI,Be.D9,s(83486).T,s(21254).Q,s(47973).iV],styles:['+JSON.stringify(css)+']})}}return rn})();';
    const anchor='let yo=(()=>{class rn extends r{constructor(Te,Jt,Rt,ei,tr,Ur,lo,wo,Lr,ns)';
    add('owned native Game Profiles child page',anchor,page+anchor);
    const routes='{path:"overlay-settings",component:NextOverlaySettingsPage,data:{level:2}},{path:"general",component:G';
    add('register native Game Profiles child route',routes,
        '{path:"overlay-settings",component:NextOverlaySettingsPage,data:{level:2}},{path:"game-profiles",component:NextGameProfilesPage,data:{level:1,gpPage:"main"}},{path:"game-profiles-running",component:NextGameProfilesPage,data:{level:2,gpPage:"running"}},{path:"game-profiles-detail",component:NextGameProfilesPage,data:{level:3,gpPage:"detail"}},{path:"general",component:G');
};
