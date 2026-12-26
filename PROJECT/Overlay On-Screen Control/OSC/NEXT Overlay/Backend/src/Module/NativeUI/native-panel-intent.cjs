'use strict';
// The DEV UI has no NvCamera session provider. Keep the genuine native pages,
// route locally to their explicit unavailable states, and let a single intent
// coordinator govern main/Photo/GameFilter transitions. Real-provider builds
// keep the vendor behavior until their own session lifecycle is integrated.
function attachPanelIntent(service, env=globalThis) {
    if (service.nextPanelIntent) return service.nextPanelIntent;
    let wanted=null, flight=null, timer=null, started=0, requestAt=0, intentId=0, retries=0;
    const route = {
        main: 'sidebar/main-menu',
        photo: 'sidebar/nvcamera/photo-mode',
        filter: 'sidebar/nvcamera/game-filters'
    };
    const now=()=>env.Date.now();
    const actual=()=>{
        if (!service.openWithInput) return 'closed';
        const path=String(service.router.url||'');
        if(path.includes('nvcamera/photo-mode')) return 'photo';
        if(path.includes('nvcamera/game-filters')) return 'filter';
        if(path.includes('sidebar/main-menu')) return 'main';
        return 'other';
    };
    const busy=()=>!!service.transitioning || !!service.router.getCurrentNavigation?.();
    const stop=()=>{if(timer!==null)env.clearTimeout(timer);timer=null;wanted=null;flight=null;retries=0;};
    function again(){if(timer===null)timer=env.setTimeout(()=>{timer=null;pump();},25);}
    function pump() {
        if(wanted===null)return;
        const current=actual();
        if (flight!==null) {
            // Navigation can be asynchronous before transitioning is set.
            // Never dispatch a second operation while the previous is pending.
            if (!busy() && current===flight) {flight=null;retries=0;}
            else if(now()-started<2500||busy()){if(now()-started>6000){service.logger?.warn?.('NEXT panel transition timed out',flight,wanted);stop();return;}again();return;}
            else {flight=null;if(++retries>1){service.logger?.warn?.('NEXT panel intent did not settle',wanted,current);stop();return;}}
        }
        if(busy()){if(now()-requestAt>6000){service.logger?.warn?.("NEXT panel blocked",intentId,wanted);stop();return;}again();return;}
        if(current===wanted){service.logger?.info?.("NEXT panel settled",intentId,current,now()-requestAt);stop();return;}
        flight=wanted;started=now();
        try {
            if(flight==='closed')service.closeOSC();
            else {
                const target=route[flight];
                const params=flight==='main'?{}:{showError:'true',errorType:'Supported game required',nextUiOnly:'true',nextHotkey:'true',nvCameraSessionExists:false,isAIUpresEnabled:false};
                if(service.openWithInput){
                    // Switch directly between genuine native routes, keeping
                    // the existing CEF window/input ownership and avoiding a
                    // GPU-alpha empty frame between two specialist panels.
                    const result=service.navigationService.navigate([...service.pathSegments,{outlets:{igo:[...target.split('/'),params]}}],{skipLocationChange:true},service.startingStateName);
                    Promise.resolve(result).catch(e=>service.logger?.warn?.('NEXT panel navigation rejected',String(e)));
                } else service.openOSC(target,params);
            }
        } catch(e){service.logger?.warn?.('NEXT panel intent rejected',String(e));flight=null;stop();return;}
        again();
    }
    const api={
        set(target){if(!(target==='closed'||Object.hasOwn(route,target)))return;wanted=target;requestAt=now();intentId++;service.logger?.info?.('NEXT panel requested',intentId,target);pump();},
        toggle(target){const current=wanted===null?actual():wanted;this.set(current===target?'closed':target);},
        snapshot(){return {wanted,flight,actual:actual()}}
    };
    service.nextPanelIntent=api;return api;
}
module.exports=function(add){
    const local='(window.__CRIMSON_CONFIG__?.nativeUiPlayground===!0&&"GFN"!==this.igoConfig.branding)';
    const attach='('+attachPanelIntent.toString()+')(this,window)';
    add('NEXT single-owner panel intent coordinator', 'windowEvent(me){if(null!=me)',
        'nextPanelController(){return '+attach+'}windowEvent(me){if('+local+'&&me?.nextIntent){this.nextPanelController().set(me.nextIntent==="open"?"main":"closed");return;}if(null!=me)');
    // Only the local no-provider runtime is redirected. Authentic provider
    // operations and legacy GFN behavior are untouched.
    add('NEXT local Photo hotkey routes without fake session', 'togglePhotoModeUI(){if(this.logger.info("UI running status PhotoModeUI"',
        'togglePhotoModeUI(){if('+local+'){this.oscDisplayService.nextPanelController().toggle("photo");return;}if(this.logger.info("UI running status PhotoModeUI"');
    add('NEXT local Game Filter hotkey routes without fake session', 'toggleGameFilterUI(){if(this.logger.info("UI running status GameFilterUI"',
        'toggleGameFilterUI(){if('+local+'){this.oscDisplayService.nextPanelController().toggle("filter");return;}if(this.logger.info("UI running status GameFilterUI"');
    add('NEXT physical panel hotkeys keep ordered intentions', 'registerHotkey(ot,Vt){this.hotkeyService.listen(ot).pipe((0,R.c)(this.throttleDuration)).subscribe(()=>{Vt()})}',
        'registerHotkey(ot,Vt){const nextHotkey=this.hotkeyService.listen(ot);('+local+'&&(ot===r.g8.OpenAnsel||ot===r.g8.OpenFreestyle)?nextHotkey:nextHotkey.pipe((0,R.c)(this.throttleDuration))).subscribe(()=>{Vt()})}');
    add('NEXT Game Filter hotkey escape closes current overlay', 'this.navigationService.escapeEvent().pipe((0,_.Q)(this.destroy$)).subscribe(()=>this.onBackClicked());return;}return this.logger.info("Game filter INIT")',
        'this.navigationService.escapeEvent().pipe((0,_.Q)(this.destroy$)).subscribe(()=>{if(this.route.snapshot.params.nextHotkey==="true")this.oscDisplayService.nextPanelController().set("closed");else this.onBackClicked()});return;}return this.logger.info("Game filter INIT")');
    // Fix the original expression for real Provider routes too: JS || inside
    // equality never matches PhotoModeLight when PhotoMode is truthy.
    add('native PhotoModeLight switching equality', 'this.currentUIMode===(On.O5.PhotoMode||On.O5.PhotoModeLight)',
        '(this.currentUIMode===On.O5.PhotoMode||this.currentUIMode===On.O5.PhotoModeLight)');
    add('NEXT Photo no-session uses genuine unavailable panel', 'ngOnInit(){if(this.logger.info("Initializing photo mode component")',
        'ngOnInit(){if('+local+'&&this.route.snapshot.params.nextUiOnly==="true"){this.nextUiOnly=!0;this.showError=!0;this.errorType="Supported game required";this.snapDisabled=!0;this.isGFNClient=!1;this.nvcameraService.sourceTrigger="HK";this.navigationService.escapeEvent().pipe((0,_.Q)(this.destroy$)).subscribe(()=>this.oscDisplayService.nextPanelController().set("closed"));this.showErrorMessage();this.createEmptySlots();return;}if(this.logger.info("Initializing photo mode component")');
    add('NEXT Photo no-session destructor skips unsupported NvCamera calls', 'ngOnDestroy(){this.logger.info("ngOnDestroy"),this.destroy$.next(!0),this.destroy$.complete(),(this.shouldReenableAiDvc',
        'ngOnDestroy(){if(this.nextUiOnly){this.destroy$.next(!0);this.destroy$.complete();return;}this.logger.info("ngOnDestroy"),this.destroy$.next(!0),this.destroy$.complete(),(this.shouldReenableAiDvc');
};
module.exports.attachPanelIntent=attachPanelIntent;

