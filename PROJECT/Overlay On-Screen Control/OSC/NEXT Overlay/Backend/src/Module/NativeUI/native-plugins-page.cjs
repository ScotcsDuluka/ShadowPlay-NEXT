'use strict';
// Reuse the existing native Settings sidebar and the same read-only PawnIO
// state as the Statistics main page. No driver installation or new endpoint.
module.exports=(add)=>{
    add('Settings Plugins parent row count','selectors:[["igo-settings"]],features:[i.Vt3],decls:15,vars:18',
        'selectors:[["igo-settings"]],features:[i.Vt3],decls:19,vars:21');
    const current='["svgIcon","desktop","titleString","Overlay Settings",3,"chevron","tvRightIconExtraPadding","clicked"]],template:function(Jt,Rt){1&Jt&&(i.j41(0,"div",0),i.DNE(1,M,1,2,"nv-item-button",1)';
    add('Settings Plugins native constant',current,current.replace(']],template:','],["svgIcon","devices","titleString","Plugins","subTitle","Manage plugins",3,"chevron","subtitleVisible","clicked"],["fxLayout","column","fxFlex","","style","min-height:0;overflow-x:hidden;overflow-y:auto;overscroll-behavior:contain",3,"fxLayoutGap"],["style","display:flex;flex-direction:column;flex:0 0 auto"]],template:').replace('i.j41(0,"div",0),i.DNE(1,M','i.j41(0,"div",0)(15,"div",24),i.DNE(1,M'));
    const tail='i.j41(14,"nv-item-button",22),i.bIt("clicked",function(){return Rt.onOverlaySettingsClicked()}),i.k0s(),i.k0s()),2&Jt&&(';
    add('Settings Plugins last native item',tail,tail.replace('i.k0s(),i.k0s()),2&Jt&&(', 'i.k0s(),i.k0s(),i.j41(16,"div",25),i.nrm(17,"nv-divider"),i.j41(18,"nv-item-button",23),i.bIt("clicked",function(){return Rt.onPluginsClicked()}),i.k0s(),i.k0s(),i.k0s()),2&Jt&&('));
    const update='i.R7$(),i.Y8G("ngIf",Rt.showDebug),i.R7$(),i.Y8G("chevron",!0)("tvRightIconExtraPadding",!1))}';
    add('Settings Plugins native chevron',update,update.replace('("tvRightIconExtraPadding",!1))}', '("tvRightIconExtraPadding",!1),i.R7$(),i.Y8G("fxLayoutGap",Rt.tvMode?"24px":"8px"),i.R7$(3),i.Y8G("chevron",!0)("subtitleVisible",!0))}'));
    const navigate='onOverlaySettingsClicked(){return this.navigationService.navigate(["../settings/overlay-settings"],{relativeTo:this.route.parent,skipLocationChange:!0},f.jby.settings)}';
    add('Settings Plugins open native child',navigate,navigate+'onPluginsClicked(){return this.navigationService.navigate(["../settings/plugins"],{relativeTo:this.route.parent,skipLocationChange:!0},f.jby.settings)}');
    const component='let NextPluginsPage=(()=>{class rn extends r{'+
        'constructor(Jt,Rt,ei){super(Jt,Rt,ei),super.bar("Plugins")}'+
        'ngOnInit(){super.ngOnInit(),window.__nextStatsUi?.open()}'+
        'onBackClicked(){return this.navigationService.navigate(["../settings/settings"],{relativeTo:this.route.parent,skipLocationChange:!0},f.jby.settings)}'+
        'get pluginStatus(){return window.__nextStatsUi?.plugin||"Status unavailable"}'+
        'get pluginDetails(){return window.__nextStatsUi?.details||""}'+
        'get pluginIcon(){return window.__nextStatsUi?.expanded?"keyboard_arrow_up":"chevron_right"}'+
        'togglePlugin(){return window.__nextStatsUi?.togglePlugin()}'+
        'static{this.\u0275fac=function(Jt){return new(Jt||rn)(i.rXU(f.o_p),i.rXU(l.nX),i.rXU(f.gZv))}}'+
        'static{this.\u0275cmp=i.VBU({type:rn,selectors:[["igo-next-plugins"]],features:[i.Vt3],decls:4,vars:3,'+
        'consts:[["fxLayout","column","fxFlex",""],["titleString","PawnIO",3,"clicked","subTitle","urlIcon"],[1,"font-body2","font-color-secondary","next-plugin-details"]],'+
        'template:function(Jt,Rt){1&Jt&&(i.j41(0,"div",0)(1,"nv-item-button",1),i.bIt("clicked",function(){return Rt.togglePlugin()}),i.k0s(),i.j41(2,"div",2),i.EFF(3),i.k0s(),i.k0s()),2&Jt&&(i.R7$(),i.Y8G("subTitle",Rt.pluginStatus)("urlIcon",Rt.pluginIcon),i.R7$(2),i.JRh(Rt.pluginDetails))},'+
        'dependencies:[n.bT,a.$,c.j,m.DJ,m.BO,m.UI],styles:['+JSON.stringify('[_nghost-%COMP%]{flex:1;position:absolute;width:100%;height:100%;box-sizing:border-box}.next-plugin-details[_ngcontent-%COMP%]{padding-inline:16px;padding-block:8px;line-height:20px}.next-plugin-details[_ngcontent-%COMP%]:empty{display:none}')+']})}}return rn})();';
    const classAnchor='var X=s(65706),H=s(89284),J=s(78812),re=s(20924),ie=s(29370),ve=';
    add('Settings Plugins native child class',classAnchor,component+classAnchor);
    const route='{path:"overlay-settings",component:NextOverlaySettingsPage,data:{level:2}},{path:"game-profiles",';
    add('Settings Plugins native child route',route,route.replace('{path:"game-profiles",','{path:"plugins",component:NextPluginsPage,data:{level:2}},{path:"game-profiles",'));
};
