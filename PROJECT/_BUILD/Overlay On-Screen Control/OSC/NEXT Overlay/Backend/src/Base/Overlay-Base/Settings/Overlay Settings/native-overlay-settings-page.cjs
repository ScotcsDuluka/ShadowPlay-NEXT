'use strict';

// Build-time exact-anchor patch for the owned Overlay Settings page.
// The original reference remains immutable. The vendor's native Settings base,
// item-button, Angular slider, change detection, and Router are reused directly.
module.exports = function buildNativeOverlaySettingsPage(add, referenceEdits, referenceText, vendorText) {
    // Undo only the six inline FPS presentation/runtime edits of the historical
    // reference. Its feature flags remain; the exact reference output was verified.
    for (const edit of referenceEdits.slice(1).reverse()) {
        add('retire inline reference '+edit.label,edit.replacement,edit.anchor);
    }
    add('native Settings parent row count',
        'selectors:[["igo-settings"]],features:[i.Vt3],decls:14,vars:16',
        'selectors:[["igo-settings"]],features:[i.Vt3],decls:15,vars:18');
    const createTail='i.DNE(7,V,1,0,"nv-divider",7)(8,T,1,1,"nv-item-button",8)(9,N,1,1,"nv-item-button",9)(10,L,1,1,"nv-item-button",10)(11,E,1,1,"nv-item-button",11)(12,g,1,0,"nv-divider",7)(13,R,1,1,"nv-item-button",12),i.k0s()),2&Jt&&(';
    add('parent settings native Overlay Settings item',createTail,createTail.replace('i.k0s()),2&Jt&&(', 'i.j41(14,"nv-item-button",22),i.bIt("clicked",function(){return Rt.onOverlaySettingsClicked()}),i.k0s(),i.k0s()),2&Jt&&('));
    const updateTail='i.R7$(),i.Y8G("ngIf",Rt.showDebug),i.R7$(),i.Y8G("ngIf",Rt.showDebug))}';
    add('parent settings item native chevron',updateTail,updateTail.replace('Rt.showDebug))}', 'Rt.showDebug),i.R7$(),i.Y8G("chevron",!0)("tvRightIconExtraPadding",!1))}'));
    add('parent settings item native constant',
        '["svgIcon","wrench","titleString","settings.Debug",3,"clicked","chevron"]],template:function(Jt,Rt){1&Jt&&(i.j41(0,"div",0),i.DNE(1,M,1,2,"nv-item-button",1)',
        '["svgIcon","wrench","titleString","settings.Debug",3,"clicked","chevron"],["svgIcon","desktop","titleString","Overlay Settings",3,"chevron","tvRightIconExtraPadding","clicked"]],template:function(Jt,Rt){1&Jt&&(i.j41(0,"div",0),i.DNE(1,M,1,2,"nv-item-button",1)');
    add('parent settings navigate to owned child',
        'systemClicked(){this.logger.info("System clicked"),this.navigationService.navigate(["../settings/system"],{relativeTo:this.route.parent,skipLocationChange:!0},f.jby.system)}',
        'onOverlaySettingsClicked(){return this.navigationService.navigate(["../settings/overlay-settings"],{relativeTo:this.route.parent,skipLocationChange:!0},f.jby.settings)}systemClicked(){this.logger.info("System clicked"),this.navigationService.navigate(["../settings/system"],{relativeTo:this.route.parent,skipLocationChange:!0},f.jby.system)}');
    const ref = referenceEdits.find(x=>x.label==='native FPS runtime');
    const begin=ref.replacement.indexOf('(function () { var proto = B.prototype;');
    const end=ref.replacement.indexOf('})();var X=s(65706)',begin);
    if(begin<0||end<0) throw Error('Cannot isolate confirmed native FPS runtime');
    const runtime=ref.replacement.slice(begin,end+5)
        .replace('var proto = B.prototype;','var proto = NextOverlaySettingsPage.prototype;')
        .replace('proto.onOverlaySettingsClicked = function () { this.loadOverlayFpsSetting(); };','')
        .replace('this.loadOverlayFpsSetting(); };','this.loadOverlayFpsSetting(); this.loadHookFpsSetting(); };')
        .replace('})();',' function readHookState(raw){var result=readState(raw);if(result.state.scope!=="hook"||result.fps<60||result.fps>240)throw Error("Host returned invalid Hook FPS");return result;}'+
        ' function hookLabel(result){return "Hook renderer limit: "+result.fps+" FPS"+(result.state.active?"":" (inactive)")+(result.state.effectiveFps<result.fps?" · CEF ceiling "+result.state.effectiveFps+" FPS":"");}'+
        ' proto.loadHookFpsSetting=function(){var self=this;self.hookFps=60;self.hookFpsBusy=true;self.hookFpsReady=false;self.hookFpsStatus="Reading current Host Hook setting...";'+
        ' request("QUERY_OSC_GET_HOOK_FPS",null,function(raw){later(self,function(){try{var result=readHookState(raw);self.hookFps=result.fps;self.hookFpsReady=true;self.hookFpsStatus=hookLabel(result);}catch(error){self.hookFpsStatus="Unable to read Hook FPS: "+error.message;}self.hookFpsBusy=false;});},'+
        ' function(message){later(self,function(){self.hookFpsBusy=false;self.hookFpsStatus="Host Hook connection failed: "+message;});});};'+
        ' proto.onHookFpsChange=function(value){if(this.hookFpsBusy||this.overlayFpsBusy||!this.hookFpsReady)return;var fps=Math.round(Number(value));if(!Number.isFinite(fps))return;fps=Math.max(60,Math.min(240,fps));var self=this,previous=self.hookFps;self.hookFps=fps;self.hookFpsBusy=true;self.hookFpsStatus="Applying "+fps+" FPS...";'+
        ' request("QUERY_OSC_SET_HOOK_FPS",fps,function(raw){later(self,function(){try{var result=readHookState(raw);if(result.fps!==fps)throw Error("Host did not confirm requested Hook FPS");self.hookFps=result.fps;self.hookFpsStatus=hookLabel(result);}catch(error){self.hookFps=previous;self.hookFpsStatus="Apply failed: "+error.message;}self.hookFpsBusy=false;});},'+
        ' function(message){later(self,function(){self.hookFps=previous;self.hookFpsBusy=false;self.hookFpsStatus="Apply failed: "+message;});});};})();');
    const css=referenceText.match(/const FPS_STYLES = '([^']+)';/)?.[1];
    if(!css)throw Error('Cannot isolate confirmed native FPS styles');
    // Native sidebar animates the entering/leaving component HOST's left/right
    // offset; the vendor route hosts are absolutely positioned. Reuse that exact
    // unmodified layout declaration rather than introducing any CSS animation.
    const nativeAudioAt=vendorText.indexOf('selectors:[["igo-audio"]]');
    const nativeAudioEnd=vendorText.indexOf('return rn})();',nativeAudioAt);
    const nativeHostLayout='[_nghost-%COMP%]{flex:1;position:absolute;width:100%;height:100%;box-sizing:border-box}';
    if(nativeAudioAt<0||nativeAudioEnd<0||!vendorText.slice(nativeAudioAt,nativeAudioEnd).includes(nativeHostLayout))throw Error('Native Settings host layout unavailable');
    const component='let NextOverlaySettingsPage=(()=>{class rn extends r{' +
        'constructor(Jt,Rt,ei,lo){super(Jt,Rt,ei),this.injector=lo,super.bar("Overlay Settings")}' +
        'ngOnInit(){super.ngOnInit()}' +
        'onBackClicked(){return this.navigationService.navigate(["../settings/settings"],{relativeTo:this.route.parent,skipLocationChange:!0},f.jby.settings)}' +
        'static{this.\\u0275fac=function(Jt){return new(Jt||rn)(i.rXU(f.o_p),i.rXU(l.nX),i.rXU(f.gZv),i.rXU(i.zZn))}}' +
        'static{this.\\u0275cmp=i.VBU({type:rn,selectors:[["igo-next-overlay-settings"]],features:[i.Vt3],decls:16,vars:16,' +
        'consts:[["fxLayout","column",1,"overlay-fps-panel"],[1,"font-body1","font-color-primary","overlay-fps-title"],[1,"font-body2","font-color-secondary","overlay-fps-description"],["fxFlex","","valueEntry","true","formatTextAs","integer",1,"overlay-fps-slider",3,"valueChange","min","max","step","value","disabled"],[1,"font-body2","font-color-secondary","overlay-fps-status"]],' +
        'template:function(Jt,Rt){1&Jt&&(i.j41(0,"div",0)(1,"div",1),i.EFF(2,"Desktop FPS render"),i.k0s(),' +
        'i.j41(3,"div",2),i.EFF(4,"Set the Desktop Overlay rendering frame-rate limit."),i.k0s(),' +
        'i.j41(5,"nv-hig-slider",3),i.bIt("valueChange",function(value){return Rt.onOverlayFpsChange(value)}),i.k0s(),' +
        'i.j41(6,"div",4),i.EFF(7),i.k0s(),i.nrm(8,"nv-divider"),i.j41(9,"div",1),i.EFF(10,"Hook FPS render"),i.k0s(),'+
        'i.j41(11,"div",2),i.EFF(12,"Set the Hook Overlay rendering frame-rate limit."),i.k0s(),'+
        'i.j41(13,"nv-hig-slider",3),i.bIt("valueChange",function(value){return Rt.onHookFpsChange(value)}),i.k0s(),'+
        'i.j41(14,"div",4),i.EFF(15),i.k0s(),i.k0s()),2&Jt&&(i.R7$(5),i.Y8G("min",60)("max",240)("step",1)("value",Rt.overlayFps)("disabled",Rt.overlayFpsBusy||Rt.hookFpsBusy)("valueEntry",!0)("formatTextAs","integer"),i.R7$(2),i.JRh(Rt.overlayFpsStatus),'+
        'i.R7$(6),i.Y8G("min",60)("max",240)("step",1)("value",Rt.hookFps)("disabled",Rt.hookFpsBusy||Rt.overlayFpsBusy||!Rt.hookFpsReady)("valueEntry",!0)("formatTextAs","integer"),i.R7$(2),i.JRh(Rt.hookFpsStatus))},' +
        'dependencies:[n.bT,a.$,c.j,m.DJ,m.BO,m.UI,s(5428).t],styles:['+JSON.stringify(nativeHostLayout+css)+']})}}return rn})();';
    add('native owned Overlay Settings child class',
        'return rn})();var X=s(65706),H=s(89284),J=s(78812),re=s(20924),ie=s(29370),ve=',
        'return rn})();'+component+runtime+'var X=s(65706),H=s(89284),J=s(78812),re=s(20924),ie=s(29370),ve=');
    add('register owned Overlay Settings child route',
        'po=[{path:"settings",component:B,data:{level:1}},{path:"general",component:G',
        'po=[{path:"settings",component:B,data:{level:1}},{path:"overlay-settings",component:NextOverlaySettingsPage,data:{level:2}},{path:"general",component:G');
};
