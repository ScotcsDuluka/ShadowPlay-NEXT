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
    // Keep native Back above scrolling Game Profile rows (verified hit-test).
    const sidebarContentStyle='.sidebar-content[_ngcontent-%COMP%]{background:var(--sidebar-content-bg-color);overflow:hidden;position:relative}';
    add('native Game Profiles app bar hit-test above scrolling rows',sidebarContentStyle,sidebarContentStyle+
        '.sidebar[_ngcontent-%COMP%]:has(igo-next-game-profiles)>nv-app-bar[_ngcontent-%COMP%]{position:relative;z-index:1001}'+
        '.sidebar-content[_ngcontent-%COMP%]:has(igo-next-game-profiles){isolation:isolate;z-index:0;overflow:hidden!important}');
    // Opt-in extension of the same NVIDIA dropdown used by Debug. All ordinary
    // dropdowns preserve their original layout; only GPU rows use secondary text.
    const gpuOptionAnchor='function U(T,N){if(1&T){const L=n.RV6();n.qex(0),n.j41(1,"button",10),n.bIt("click",function(){const g=n.eBV(L).index,R=n.XpG();return n.Njj(R.itemSelect(g))}),n.j41(2,"div",11),n.EFF(3),n.nI1(4,"translate"),n.k0s()(),n.DNE(5,I,1,0,"mat-divider",12),n.bVm()}if(2&T){const L=N.$implicit,E=N.index,g=n.XpG();n.R7$(),n.AVh("active",E==g.selection),n.Y8G("ngClass",n.l_i(8,D,!g.tvMode&&!g.isNvapp,!g.tvMode&&g.isNvapp)),n.R7$(),n.Y8G("ngClass",g.tvMode?"font-body2":"font-body1 font-color-primary subitem-left-padding"),n.R7$(),n.SpI(" ",n.bMT(4,6,L)," "),n.R7$(2),n.Y8G("ngIf",E===g.dividerIndex)}}';
    const gpuSubTemplate='function NextGPUOptionDetail(T,N){if(1&T){n.j41(0,"div",13),n.EFF(1),n.k0s()}if(2&T){n.R7$(),n.JRh(N.ngIf)}}';
    const gpuOption=gpuSubTemplate+gpuOptionAnchor.replace('n.nI1(4,"translate"),n.k0s()(),n.DNE(5,I','n.nI1(4,"translate"),n.DNE(5,NextGPUOptionDetail,2,1,"ng-container",12),n.k0s()(),n.DNE(6,I').replace('n.AVh("active",E==g.selection),','n.AVh("active",E==g.selection),n.AVh("next-gp-gpu-option",!!g.nextGpuDetails),').replace('n.l_i(8,D','n.l_i(11,D').replace('n.bMT(4,6,L)','n.bMT(4,9,L)').replace('n.R7$(2),n.Y8G("ngIf",E===g.dividerIndex)','n.R7$(2),n.Y8G("ngIf",g.nextGpuDetails?.[E]||null),n.R7$(),n.Y8G("ngIf",E===g.dividerIndex)');
    add("Native GPU dropdown option subtitle",gpuOptionAnchor,gpuOption);
    const gpuInputAnchor='dividerIndex:"dividerIndex",selection:"selection"},outputs:{selectionChanged:"selectionChanged"},decls:12,vars:17';
    add("Native GPU dropdown optional details input",gpuInputAnchor,gpuInputAnchor.replace('selection:"selection"}','selection:"selection",nextGpuDetails:"nextGpuDetails"}').replace('decls:12,vars:17','decls:13,vars:18'));
    const gpuConstsAnchor='["dir","auto",3,"ngClass"],[4,"ngIf"]],template:function(E,g){if(1&E){const R=n.RV6();n.j41(0,"div",2,0)(2,"button",3)';
    add("Native GPU dropdown secondary text element",gpuConstsAnchor,gpuConstsAnchor.replace('[4,"ngIf"]],','[4,"ngIf"],[1,"next-gp-dropdown-subtext","font-body2","font-color-secondary"]],'));
    const gpuSelectedAnchor='n.j41(3,"div",4),n.EFF(4),n.nI1(5,"translate"),n.k0s(),n.j41(6,"div",5),n.nrm(7,"mat-icon",6),n.k0s()(),n.j41(8,"mat-menu",7,1)(10,"div",8),n.DNE(11,U,6,11,"ng-container",9)';
    add("Native GPU dropdown selected subtitle",gpuSelectedAnchor,gpuSelectedAnchor.replace('n.nI1(5,"translate"),n.k0s()','n.nI1(5,"translate"),n.DNE(12,NextGPUOptionDetail,2,1,"ng-container",12),n.k0s()').replace('U,6,11','U,7,14'));
    const gpuSelectedBind='n.SpI(" ",n.bMT(5,13,g.entry)," "),n.R7$(6),n.Y8G("ngStyle",n.eq3(15,M,g.maxHeight)),n.R7$(),n.Y8G("ngForOf",g.input)';
    add("Native GPU dropdown selected subtitle binding",gpuSelectedBind,gpuSelectedBind.replace('bMT(5,13','bMT(5,14').replace('eq3(15,M','eq3(16,M')+',n.R7$(),n.Y8G("ngIf",g.nextGpuDetails?.[g.selection]||null)');
    const gpuStyleAnchor='button.nv-dropdown-menu div{padding:8px 16px;overflow:hidden;text-overflow:ellipsis}';
    add("Native GPU dropdown only remove menu indentation",gpuStyleAnchor,gpuStyleAnchor+'button.nv-dropdown-menu.next-gp-gpu-option{padding-inline:0!important}button.nv-dropdown-menu.next-gp-gpu-option>div{padding:8px 16px!important;min-width:0;max-width:100%;white-space:nowrap;line-height:20px}button.nv-dropdown-menu.next-gp-gpu-option .next-gp-dropdown-subtext,.nv-dropdown-label .next-gp-dropdown-subtext{padding:0!important;font-size:12px!important;line-height:16px!important;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;font-weight:400}');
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
    add("native Game Profiles main menu insert",mainTail,mainTail.replace('f.nrm(10,"nv-divider",7)','f.nrm(10,"nv-divider",7),f.DNE(18,NextGameProfilesMainRow,1,2,"ng-container",3)'));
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
        '.next-gp-heading-row[_ngcontent-%COMP%]{display:flex;align-items:center;justify-content:space-between;gap:8px}.next-gp-heading-row[_ngcontent-%COMP%] .next-gp-label[_ngcontent-%COMP%]{padding-top:0}.next-gp-heading-row[_ngcontent-%COMP%] button[_ngcontent-%COMP%]{min-width:0;padding-inline:12px}'+
        '.next-gp-game-row[_ngcontent-%COMP%]{display:flex;align-items:center;min-width:0;position:relative;min-height:56px}'+
        '.next-gp-game-icon[_ngcontent-%COMP%]{width:40px;height:40px;object-fit:contain;flex:none}.next-gp-icon-slot[_ngcontent-%COMP%]{width:40px;height:40px;display:flex;align-items:center;justify-content:center;position:absolute;inset-inline-start:12px;top:50%;transform:translateY(-50%);z-index:2;pointer-events:none}.next-gp-detail-icon[_ngcontent-%COMP%]{width:64px;height:64px;object-fit:contain;flex:none;align-self:center}.next-gp-detail-header[_ngcontent-%COMP%]{display:flex;align-items:stretch;gap:16px;min-width:0}.next-gp-detail-name[_ngcontent-%COMP%]{display:flex;flex:1;min-width:0;flex-direction:column;gap:8px}.next-gp-detail-name[_ngcontent-%COMP%] .next-gp-label[_ngcontent-%COMP%]{padding-top:0}.next-gp-editor[_ngcontent-%COMP%] nv-dropdown[_ngcontent-%COMP%]{display:block;width:100%}'+
        '.next-gp-game-row[_ngcontent-%COMP%] nv-item-button[_ngcontent-%COMP%]{flex:1;width:100%;min-height:56px}.next-gp-game-row[_ngcontent-%COMP%] nv-item-button[_ngcontent-%COMP%] button{min-height:56px;padding-inline-start:64px!important}'+
        '.next-gp-actions[_ngcontent-%COMP%]{display:flex;gap:8px;flex-wrap:wrap;align-items:center;padding:4px 0}'+
        '.next-gp-detail[_ngcontent-%COMP%]{overflow-wrap:anywhere;word-break:break-word}'+
        'nv-dropdown[_ngcontent-%COMP%],nv-input[_ngcontent-%COMP%]{min-width:0;flex:0 0 auto}'+
        '.next-gp-status[_ngcontent-%COMP%]{overflow-wrap:anywhere;white-space:pre-wrap}.next-gp-status[_ngcontent-%COMP%]:empty,.next-gp-detail[_ngcontent-%COMP%]:empty{display:none}';
    const consts=[
        ["fxLayout","column",1,"next-gp-panel","nv-hig"],
        [1,"font-body1","font-color-primary","next-gp-label"],
        [1,"font-body2","font-color-secondary","next-gp-detail"],
        [3,"selectionChanged","selection","input","disabled","maxHeight","nextGpuDetails"],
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
        [1,"next-gp-footer",3,"hidden"],
        [1,"next-gp-footer-action",3,"hidden"],
        ["svgIcon","add","titleString","nextGameProfiles.browseFile",3,"clicked","disabled","chevron","tvRightIconExtraPadding"],
        [1,"next-gp-icon-slot"],
        ["class","next-gp-detail-icon",3,"src",4,"ngIf"],
        [1,"next-gp-detail-icon",3,"src"],[1,"next-gp-detail-header"],[1,"next-gp-detail-name"]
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
        bind(idx,'i.Y8G("input",Rt.gpuDropdownNames())("selection",Rt.'+index+')("disabled",'+disabled+')("maxHeight",300)("nextGpuDetails",Rt.gpuDropdownDetails())',5);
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
    // Same native list layout as the first page: primary browse row, divider,
    // compact list heading and a real secondary refresh action.
    open('div',13);item(29,'pickExecutable');close();
    bare('nv-divider',8);
    open('div',25);label('nextGameProfiles.running',true);
    action(7,'nextGameProfiles.refresh','refreshRunningGames','Rt.busy||!Rt.loaded',true);close();
    open('div',13);
    rows('NextGPRunningRow','Rt.games',4,7);
    close();
    detail('statusText',9,true,'statusDetail');
    close();
    const editor=open('section',26);bind(editor,'i.Y8G("hidden",Rt.pageKind!=="detail"||!Rt.exePath)',1);
    open('div',33);const detailIcon=decls++;create.push('i.DNE('+detailIcon+',NextGPDetailIcon,1,1,"img",31)');bind(detailIcon,'i.Y8G("ngIf",Rt.safeIcon({iconDataUri:Rt.selectedIcon}))',1);
    open('div',34);label('nextGameProfiles.profileName',true);
    const name=open('nv-input',4);listen('stringChange','Rt.editName(value)');close();
    bind(name,'i.Y8G("text",Rt.name)("textMaxLength",128)("disabled",Rt.busy||!Rt.exePath||Rt.readOnlyProfile)',3);
    close();close();label('nextGameProfiles.path',true);
    detail('exePath');
    bare('nv-divider',8);
    label('nextGameProfiles.preference',true);
    dropdown('adapterLabels','adapterIndex','selectAdapter','Rt.busy||!Rt.loaded||Rt.readOnlyProfile');

    detail('statusText',9,true,'statusDetail');
    detail('statusNotice',2,true);
    detail('refreshNotice',2,true);
    detail('restartText',9,true);
    detail('restartDetail',9);
    // Native modal owns confirmation. Do not insert another confirmation block into the page.
    const readonlyHint=open('div',12);bind(readonlyHint,'i.Y8G("hidden",!Rt.readOnlyProfile)',1);caption('nextGameProfiles.storeReadOnly',true);close();const footer=open('div',27);bind(footer,'i.Y8G("hidden",Rt.readOnlyProfile)',1);
    const editActions=open('div',28);bind(editActions,'i.Y8G("hidden",!Rt.profileExists)',1);
    action(7,'confirmation.remove','removeSelected','!Rt.canRemove()||Rt.confirmRemove',true);
    action(6,'nextGameProfiles.apply','apply','!Rt.canSave()||Rt.confirmRemove',true);close();
    const addActions=open('div',28);bind(addActions,'i.Y8G("hidden",Rt.profileExists)',1);
    action(6,'nextGameProfiles.add','apply','!Rt.canSave()',true);close();
    close();close();close();
    const rowTemplates=
        'function NextGPDetailIcon(F,C){if(1&F)i.nrm(0,"img",32);if(2&F){const page=i.XpG();i.Y8G("src",page.selectedIcon)}}'+
        'function NextGPIcon(F,C){if(1&F)i.nrm(0,"img",23);if(2&F){const row=i.XpG().$implicit;i.Y8G("src",row.iconDataUri)}}'+
        'function NextGPProfileRow(F,C){if(1&F){const v=i.RV6();i.j41(0,"div",21);i.j41(1,"div",30);i.DNE(2,NextGPIcon,1,1,"img",22);i.k0s();i.j41(3,"nv-item-button",24);i.bIt("clicked",function(){const row=i.eBV(v).$implicit;return i.Njj(i.XpG().pickSaved(row))});i.k0s()()}if(2&F){const row=C.$implicit,p=i.XpG(),icon=p.safeIcon(row);i.R7$(2);i.Y8G("ngIf",icon);i.R7$();i.Y8G("svgIcon",undefined)("titleString",row.name||p.plainName(row.exePath))("subTitle",p.profileGpu(row))("chevron",!0)("disabled",p.busy)("tvRightIconExtraPadding",!1)}}'+
        'function NextGPRunningRow(F,C){if(1&F){const v=i.RV6();i.j41(0,"div",21);i.j41(1,"div",30);i.DNE(2,NextGPIcon,1,1,"img",22);i.k0s();i.j41(3,"nv-item-button",24);i.bIt("clicked",function(){const row=i.eBV(v).$implicit;return i.Njj(i.XpG().pickRunning(row))});i.k0s()()}if(2&F){const row=C.$implicit,p=i.XpG(),icon=p.safeIcon(row);i.R7$(2);i.Y8G("ngIf",icon);i.R7$();i.Y8G("svgIcon",undefined)("titleString",row.name||p.plainName(row.exePath))("subTitle",String(row.exePath||"").replaceAll(String.fromCharCode(92),"/").split("/").pop()||"")("chevron",!0)("disabled",p.busy)("tvRightIconExtraPadding",!1)}}'+
        'function NextGPGpuRow(F,C){if(1&F){const v=i.RV6();i.j41(0,"nv-item-button",16);i.bIt("clicked",function(){const row=i.eBV(v).$implicit;return i.Njj(i.XpG().selectAdapter(row.index))});i.k0s()}if(2&F){const row=C.$implicit,p=i.XpG();i.Y8G("titleString",row.label)("subText",p.adapterIndex===row.index?"✓":"")("disabled",p.busy||row.unavailable)("tvRightIconExtraPadding",!1)}}';
    let updateCode=update.join(',');
    pipes.forEach((placeholder,idx)=>{updateCode=updateCode.replace(placeholder,String(vars+idx*2))});
    vars+=pipes.length*2;
    const selectionLease='function NextGPSelectLease(){if(!window.__nextGameProfilePreview)return {acquire:async()=>true,adopt:()=>{},release:()=>{}};const leaseId=window.crypto?.randomUUID?.()||("gp-select-"+Date.now().toString(36)+"-"+Math.random().toString(36).slice(2));let sequence=0,active=true,timer=null,adopted=false;const send=enable=>window.fetch("/__crimson/ShareServer/SetHotkeyMonitoring",{method:"POST",headers:{"Content-Type":"application/json"},body:JSON.stringify({enable,leaseId,leaseSeq:++sequence}),keepalive:true}).then(async r=>r.ok&&(await r.json())?._return_internal===0).catch(()=>false);const release=()=>{if(!active)return;active=false;if(timer!==null)clearTimeout(timer);send(true)};const renew=()=>{if(!active)return;if(!adopted){release();return}send(false).then(ok=>{if(!active)return;if(!ok){release();return}timer=setTimeout(renew,8000)})};return {acquire:async()=>{const ok=await send(false);if(!ok||!active){release();return false}timer=setTimeout(renew,8000);return true},adopt:()=>{adopted=true},release}}';
    const page=rowTemplates+selectionLease+'let NextGPTransfer=null,NextGPActivePage=null;let NextGameProfilesPage=(()=>{class rn extends r{constructor(nav,route,appbar,injector,element){super(nav,route,appbar);this.nextGPElement=element;this.nextGPScroll={main:0,running:0};this.zone=injector?.get(i.SKi);this.dialogHelper=injector?.get(s(1229).eo6);this.pageKind=route.snapshot.data.gpPage||"main";this.originPage="main";super.bar(({main:"nextGameProfiles.title",running:"nextGameProfiles.running",detail:"nvcamera.Details"})[this.pageKind])}'+
        'ngOnInit(){NextGPActivePage=this;super.ngOnInit();this.initProfiles()}ngAfterViewInit(){this.restoreListScroll()}ngOnDestroy(){if(NextGPActivePage===this)NextGPActivePage=null;if(this.nextGPScrollFrame!=null)window.cancelAnimationFrame?.(this.nextGPScrollFrame);this.stopProfiles();this.nextRestartResolve?.(false);this.nextRestartOpen?.unsubscribe();this.nextRestartClose?.unsubscribe();this.nextRestartDialog?.close();this.nextGPSelectionLease?.release();this.nextRemoveOpen?.unsubscribe();this.nextRemoveClose?.unsubscribe();this.nextRemoveDialog?.close();super.ngOnDestroy()}'+
        'async onBackClicked(){if(NextGPActivePage!==this||this.nextGPNavigating||!this.alive)return;if(this.pageKind==="detail"){if(!this.busy)return this.sendPage(this.nextGPRemoved?"main":this.originPage,null,!!this.nextGPRemoved);return}if(this.pageKind==="running")return this.sendPage("main",null,false);NextGPTransfer=null;this.nextGPNavigating=true;try{return await this.navigationService.navigate(["../main-menu"],{relativeTo:this.route.parent,skipLocationChange:!0},f.jby.mainMenu)}finally{this.nextGPNavigating=false}}'+
        'rememberListScroll(){if(this.pageKind!=="main"&&this.pageKind!=="running")return;const top=this.nextGPElement?.nativeElement?.scrollTop;if(Number.isFinite(top))this.nextGPScroll[this.pageKind]=Math.max(0,top)}restoreListScroll(){if(!this.nextGPReturnScroll||this.pageKind==="detail")return;this.nextGPReturnScroll=false;const host=this.nextGPElement?.nativeElement,target=this.nextGPScroll[this.pageKind]||0;if(!host||!target)return;let retries=0;const apply=()=>{this.nextGPScrollFrame=null;if(!this.alive||NextGPActivePage!==this)return;if(host.clientHeight>0&&host.scrollHeight>0){host.scrollTop=Math.min(target,Math.max(0,host.scrollHeight-host.clientHeight));return}if(retries++<8&&window.requestAnimationFrame)this.nextGPScrollFrame=window.requestAnimationFrame(apply)};apply()}async sendPage(kind,row=null,refresh=false,origin=this.pageKind,listNotice=null){if(NextGPActivePage!==this||!this.alive||this.nextGPNavigating)return;this.nextGPNavigating=true;this.rememberListScroll();const scroll={...this.nextGPScroll};if(this.pageKind==="main"&&kind==="running")scroll.running=0;let lease=null,transfer=null;try{if(kind==="running"){lease=NextGPSelectLease();this.nextGPSelectionLease=lease;const ready=await lease.acquire();if(!this.alive||!ready){lease.release();this.nextGPSelectionLease=null;if(this.alive)this.setStatus("nextGameProfiles.failed");return false}this.nextGPSelectionLease=null;}transfer={kind,row,refresh,origin:kind==="detail"&&(origin==="running"||this.pageKind==="running")?"running":"main",profiles:this.profiles,adapters:this.adapters,games:this.games,loaded:this.loaded,lease,scroll,listNotice};NextGPTransfer=transfer;const result=await this.navigationService.navigate(["../settings/"+({main:"game-profiles",running:"game-profiles-running",detail:"game-profiles-detail"})[kind]],{relativeTo:this.route.parent,skipLocationChange:!0},f.jby.settings);if(result===false){lease?.release();if(NextGPTransfer===transfer)NextGPTransfer=null;}return result}catch(e){lease?.release();if(NextGPTransfer===transfer)NextGPTransfer=null;if(this.alive)this.setStatus("nextGameProfiles.failed");return false}finally{this.nextGPNavigating=false}}'+
        'restorePage(){const transfer=NextGPTransfer;NextGPTransfer=null;if(!transfer||transfer.kind!==this.pageKind){if(this.pageKind!=="main"){this.navigationService.navigate(["../settings/game-profiles"],{relativeTo:this.route.parent,skipLocationChange:!0},f.jby.settings);return true}return false}this.nextGPScroll={main:Math.max(0,Number(transfer.scroll?.main)||0),running:Math.max(0,Number(transfer.scroll?.running)||0)};this.nextGPReturnScroll=this.pageKind!=="detail";this.normalizeProfiles(transfer);this.loaded=transfer.loaded;this.games=transfer.games||[];this.gameLabels=["settings.None",...this.games.map(row=>row.name)];this.originPage=transfer.origin==="running"?"running":"main";if(this.pageKind==="running"){this.nextGPSelectionLease=transfer.lease;this.nextGPSelectionLease?.adopt();this.showRunning=true;if(transfer.refresh||!this.games.length)this.refreshRunningGames();else this.setStatus();return true}if(this.pageKind==="detail"){const existing=this.profiles.find(p=>this.samePath(p.exePath,transfer.row?.exePath));if(existing)this.openGame(existing);else {this.chooseRunning(transfer.row);this.draftSource=transfer.row?.draftSource||""}if(!this.exePath){this.sendPage(this.originPage);return true}return true}const note=transfer.listNotice;this.setStatus(note?.key||(this.profiles.length?"":"nextGameProfiles.noProfiles"),note?.detail,note?.notice);if(transfer.refresh)this.refreshReturnedList(note);return true}refreshReturnedList(note){this.requestProfile(window.__nextGameProfilePreview?"manager-fresh":"manager").then(state=>this.ui(()=>{if(this.pageKind!=="main")return;try{this.normalizeProfiles(state);this.loaded=true;this.setStatus(note?.key||(this.profiles.length?"":"nextGameProfiles.noProfiles"),note?.detail,note?.notice)}catch(_){this.refreshNotice="nextGameProfiles.refreshFailed"}})).catch(()=>this.ui(()=>{this.refreshNotice="nextGameProfiles.refreshFailed"}))}'+
        'openAddPage(){if(this.loaded&&!this.busy)return this.sendPage("running",null,true)}pickSaved(row){if(this.loaded&&!this.busy)return this.sendPage("detail",row,false,"main")}pickRunning(row){if(this.loaded&&!this.busy)return this.sendPage("detail",{...row,draftSource:"running"},false,"running")}async pickExecutable(){await this.browse();if(this.alive&&this.showEditor&&this.exePath)this.sendPage("detail",{exePath:this.exePath,name:this.name,iconDataUri:this.selectedIcon,draftSource:"browse"},false,"running")}afterAdded(){this.sendPage("main")}afterRemoved(note){return this.sendPage("main",null,true,"main",note)}'+
        'gpuDropdownView(){const key=this.adapterLabels;if(this.nextGpuDropdownKey!==key){this.nextGpuDropdownKey=key;this.nextGpuDropdownNames=key.map((label,index)=>this.adapters[index-1]?.name||label);this.nextGpuDropdownDetails=key.map((label,index)=>String(this.adapters[index-1]?.pciLocation||""));}return this}gpuDropdownNames(){return this.gpuDropdownView().nextGpuDropdownNames}gpuDropdownDetails(){return this.gpuDropdownView().nextGpuDropdownDetails}offerRestart(name){if(!this.alive||!this.dialogHelper)return Promise.resolve(false);return new Promise(resolve=>{const finish=value=>{this.nextRestartResolve=null;this.nextRestartDialog=null;resolve(value)};this.nextRestartResolve=finish;const escaped=String(name||"").replace(/[&<>]/g,ch=>({"&":"&amp;","<":"&lt;",">":"&gt;"})[ch]);this.nextRestartOpen=this.dialogHelper.openAlertDialog({title:"nextGameProfiles.restartRequired",query:"nextGameProfiles.restartPrompt",queryParam:{arg1:escaped},action1:"nextGameProfiles.restartNotNow",action2:"nextGameProfiles.restartNow"},true,false).subscribe({next:ref=>{if(!this.alive){ref.close();finish(false);return}this.nextRestartDialog=ref;this.nextRestartClose=ref.afterClosed().subscribe({next:result=>finish(result===s(1229).SFy.Action2),error:()=>finish(false),complete:()=>{if(this.nextRestartResolve)finish(false)}})},error:()=>finish(false)})})}removeSelected(){if(this.confirmRemove||!this.canRemove()||!this.dialogHelper)return;const target=this.exePath;this.askRemove();if(!this.confirmRemove)return;this.nextRemoveOpen=this.dialogHelper.openAlertDialog({title:"confirmation.remove",query:"nextGameProfiles.confirmRemove",queryParam:"",action1:"confirmation.cancel",action2:"confirmation.remove"},true,false).subscribe({next:ref=>{if(!this.alive){ref.close();return}this.nextRemoveDialog=ref;this.nextRemoveClose=ref.afterClosed().subscribe({next:result=>{this.nextRemoveDialog=null;if(!this.alive)return;if(result===s(1229).SFy.Action2&&this.confirmRemove&&this.samePath(this.exePath,target))this.remove();else this.cancelRemove()},error:()=>{this.nextRemoveDialog=null;this.cancelRemove()}})},error:()=>this.cancelRemove()})}'+
        stateMethods+
        'static{this.\\u0275fac=function(Jt){return new(Jt||rn)(i.rXU(f.o_p),i.rXU(l.nX),i.rXU(f.gZv),i.rXU(i.zZn),i.rXU(i.aKT))}}'+
        'static{this.\\u0275cmp=i.VBU({type:rn,selectors:[["igo-next-game-profiles"]],features:[i.Vt3],decls:'+decls+',vars:'+vars+',consts:'+JSON.stringify(consts)+','+
        'template:function(Jt,Rt){if(1&Jt){const ei=i.RV6();'+create.join(',')+'}2&Jt&&('+updateCode+')},'+
        'dependencies:[n.YU,n.Sq,n.bT,a.$,c.j,m.DJ,m.sA,m.UI,Be.D9,s(83486).T,s(21254).Q,s(47973).iV],styles:['+JSON.stringify(css)+']})}}return rn})();';
    const anchor='let yo=(()=>{class rn extends r{constructor(Te,Jt,Rt,ei,tr,Ur,lo,wo,Lr,ns)';
    add('owned native Game Profiles child page',anchor,page+anchor);
    const routes='{path:"overlay-settings",component:NextOverlaySettingsPage,data:{level:2}},{path:"general",component:G';
    add('register native Game Profiles child route',routes,
        '{path:"overlay-settings",component:NextOverlaySettingsPage,data:{level:2}},{path:"game-profiles",component:NextGameProfilesPage,data:{level:1,gpPage:"main"}},{path:"game-profiles-running",component:NextGameProfilesPage,data:{level:2,gpPage:"running"}},{path:"game-profiles-detail",component:NextGameProfilesPage,data:{level:3,gpPage:"detail"}},{path:"general",component:G');
};
