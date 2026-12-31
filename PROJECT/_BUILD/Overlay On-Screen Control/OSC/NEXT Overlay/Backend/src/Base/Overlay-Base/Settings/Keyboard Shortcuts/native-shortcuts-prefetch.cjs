'use strict';
// Local NEXT only: warm the native HotkeyService cache as soon as Settings is
// entered. A single read-only Backend snapshot preserves legacy/dormant rows.
module.exports=function(add){
 const readMethods='nextRefreshShortcuts(){if(this.nextShortcutRead)return this.nextShortcutRead;const names=[...new Set(Object.values(E).filter(x=>typeof x==="string"&&/^[A-Za-z0-9_]{1,64}$/.test(x)))];if(!names.length||names.length>128)return Promise.resolve(!1);const revision=this.nextShortcutRevision||0;const pending=window.fetch("/__crimson/ShareServer/GetHotkeyShortcuts",{method:"POST",headers:{"Content-Type":"application/json"},body:JSON.stringify({hotkeys:names}),cache:"no-store"}).then(r=>{if(!r.ok)throw Error("Shortcuts snapshot unavailable");return r.json()}).then(result=>{const values=result?.shortcuts;if(!values||names.some(n=>!Object.prototype.hasOwnProperty.call(values,n)||!Array.isArray(values[n])||values[n].length>8||!values[n].every(k=>Number.isInteger(k)&&k>=0&&k<=255)))return !1;if((this.nextShortcutRevision||0)!==revision)return !1;for(const name of names)this.hotkeyList[name]=values[name].slice();this.nextShortcutLoaded=!0;return !0}).catch(()=>!1).finally(()=>{if(this.nextShortcutRead===pending)this.nextShortcutRead=null});this.nextShortcutRead=pending;return pending}'+
 'nextWarmShortcuts(){if(this.nextShortcutDeviceOS===undefined&&!this.nextDeviceOSRead){this.nextDeviceOSRead=!0;this.systemInfoService.getDeviceOSType().subscribe({next:value=>{this.nextShortcutDeviceOS=value},error:()=>{this.nextDeviceOSRead=!1}})}return this.nextRefreshShortcuts()}';
 const start='getAllHotkeys(){const H=Object.keys(E).map(re=>E[re]),J=[];';
 add('NEXT shortcuts shared native cache and coalesced snapshot',start,readMethods+start.replace('getAllHotkeys(){','getAllHotkeys(){if(this.igoConfig.branding==="GFE")return this.nextRefreshShortcuts();'));
 const settingsInit='ngOnInit(){super.ngOnInit(),"GFE"===this.igoConfig.branding&&(this.showAudio=!0,this.showGFEExtensions=!0)';
 add('NEXT warm keyboard shortcuts when entering Settings',settingsInit,settingsInit.replace('this.showGFEExtensions=!0','this.showGFEExtensions=!0,this.injector.get(f.QSC).nextWarmShortcuts()'));
 const write='setHotkeyString(H,J){return this.checkIfValidGfnHotkey(J)';
 add('NEXT snapshot guard while native shortcut edit starts',write,write.replace('{return','{this.nextShortcutRevision=(this.nextShortcutRevision||0)+1;return'));
 const success='this.hotkeyList[H]=J,this.hotkeyChanged$.next(H),g.Valid';
 add('NEXT snapshot guard after confirmed native shortcut edit',success,'this.nextShortcutRevision=(this.nextShortcutRevision||0)+1,'+success);
 const reset='resetToDefaults(){return this.logger.info("resetToDefaults")';
 add('NEXT snapshot guard when resetting shortcuts',reset,reset.replace('{return','{this.nextShortcutRevision=(this.nextShortcutRevision||0)+1;return'));
 const resetDone='()=>{this.hotkeyList={},Object.keys(E)';
 add('NEXT invalidate cache when native reset completes',resetDone,'()=>{this.nextShortcutRevision=(this.nextShortcutRevision||0)+1,this.nextShortcutRead=null,this.nextShortcutLoaded=!1,this.hotkeyList={},Object.keys(E)');
 // The previous native page deferred its entire lifecycle until an asynchronous
 // hotkey-monitor ACK and then device OS query. Render the real native page on
 // route activation; edit controls are inert until Backend confirms the lease.
 const pageInit='ngOnInit(){this.hotkeyService.blockAllHotkeys(!0).subscribe(()=>{super.ngOnInit(),this.init()})}';
 add('NEXT shortcuts first frame independent of capture lease',pageInit,
 'ngOnInit(){if(this.featureSupportService.isGFEMode()){this.nextLeaseReady=!1;super.ngOnInit();this.deviceOS=this.hotkeyService.nextShortcutDeviceOS??"Windows";this.renderTemplate=!0;this.init();this.hotkeyService.blockAllHotkeys(!0).pipe((0,P.Q)(this.destroy$)).subscribe(ready=>{if(!this.nextShortcutDestroyed)this.nextLeaseReady=ready===!0});return;}this.hotkeyService.blockAllHotkeys(!0).subscribe(()=>{super.ngOnInit(),this.init()})}');
 const lease='(0,S.T)(J=>(this.logger.info("setHotkeyMonitoring returned: ",J),!0))';
 add('NEXT keyboard capture ACK must be successful',lease,lease.replace(',!0))',',this.igoConfig.branding==="GFE"?J?._return_internal===0:!0))'));
 const pageVars='i.DNE(0,Ut,8,3,"div",0),2&Jt&&i.Y8G("ngIf",Rt.renderTemplate)';
 add('NEXT shortcuts first frame inert binding allocation',pageVars,pageVars.replace('Ut,8,3','Ut,8,4'));
 const bodyUpdate='if(2&rn){const Te=i.XpG();i.R7$(3),i.Y8G("ngForOf",Te.hotkeys)';
 add('NEXT shortcuts visible editor inert pending actual lease',bodyUpdate,bodyUpdate.replace('i.R7$(3)','i.BMQ("inert",Te.featureSupportService.isGFEMode()&&!Te.nextLeaseReady?"":null),i.R7$(3)'));
 const editGuard='onShortcutChanged(Te,Jt){if(this.featureSupportService.isGFEMode()){if(!Te.length)return;';
 add('NEXT shortcut edit blocked before lease acknowledgement',editGuard,editGuard.replace('if(!Te.length)','if(!this.nextLeaseReady||!Te.length)'));
 const resetGuard='resetClicked(){this.dialogHelper.openAlertDialog({title:"confirmation.resetToDefaultsTitle"';
 add('NEXT shortcut reset blocked before lease acknowledgement',resetGuard,resetGuard.replace('resetClicked(){','resetClicked(){if(this.featureSupportService.isGFEMode()&&!this.nextLeaseReady)return;'));
 const init='init(){if(this.systemInfoService.getDeviceOSType()';
 add('NEXT shortcut page uses warm native device OS',init,init.replace('init(){if','init(){if(this.featureSupportService.isGFEMode()&&this.hotkeyService.nextShortcutDeviceOS!==undefined){this.deviceOS=this.hotkeyService.nextShortcutDeviceOS;this.renderTemplate=!0}if'));
 const get='getAllHotkeys(){this.hotkeys.forEach(Te=>{Te.name&&!Te.hide&&this.hotkeyService.getHotkeyString(Te.name)';
 const apply='nextApplyShortcutCache(){this.hotkeys.forEach(row=>{if(!row.name||row.hide||this.nextOrderedSaves?.get(row.name)?.pending||!Object.prototype.hasOwnProperty.call(this.hotkeyService.hotkeyList,row.name))return;const text=this.hotKeyHelper.shortcutToString(this.hotkeyService.hotkeyList[row.name]);if(text==="None"||!text){row.disabled=!0;this.translate.get("settings.None").pipe((0,P.Q)(this.destroy$)).subscribe(v=>{if(!this.nextOrderedSaves?.get(row.name)?.pending)row.key=v})}else{row.key=text.split("+").join(" + ");row.disabled=!1}})}'+
 'nextRefreshShortcutRows(){this.nextApplyShortcutCache();const pending=this.hotkeyService.nextShortcutRead||(!this.hotkeyService.nextShortcutLoaded?this.hotkeyService.nextRefreshShortcuts():null);if(!pending)return;pending.then(ok=>{if(this.nextShortcutDestroyed)return;if(ok){this.nextApplyShortcutCache();return}this.hotkeys.forEach(row=>{if(!row.name||row.hide||Object.prototype.hasOwnProperty.call(this.hotkeyService.hotkeyList,row.name))return;this.hotkeyService.getHotkeyString(row.name).pipe((0,P.Q)(this.destroy$)).subscribe(text=>{if(text&&text!=="None"){row.key=text.split("+").join(" + ");row.disabled=!1}else{row.disabled=!0;this.translate.get("settings.None").pipe((0,P.Q)(this.destroy$)).subscribe(value=>row.key=value)}})})})}';
 add('NEXT shortcut page renders cache and follows in-flight refresh',get,apply+get.replace('getAllHotkeys(){','getAllHotkeys(){if(this.featureSupportService.isGFEMode()){this.nextRefreshShortcutRows();return;}'));
 const destroy='ngOnDestroy(){this.hotkeyService.blockAllHotkeys(!1).subscribe(()=>{super.ngOnDestroy()})}';
 add('NEXT skip async shortcut refresh for destroyed page',destroy,destroy.replace('ngOnDestroy(){','ngOnDestroy(){this.nextShortcutDestroyed=!0;'));
};