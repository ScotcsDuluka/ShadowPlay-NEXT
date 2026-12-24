'use strict';

const crypto = require('crypto');

const EXPECTED_MAIN_SHA256 = '45cd035a32677a23232e94a016101bab981bd39064c0e0998af82f59b99f0c7c';

// NVIDIA App (GFE branding) default UI gates. Unlock the available overlay
// surfaces without changing any native/host capability response. GFN-only
// features stay gated because this build is the NVIDIA App overlay.
const FEATURE_SUPPORT_UI_UNLOCK_ANCHOR =
    'const n={igo:!0,shadowPlay:!0,webcam:!1,nvcamera:!0,ppe:!0,graphics:!0,clientInput:!1,hotkey:!0,oscDisplay:!0,os:!0,oscNotification:!0,cache:!0,gallery:!0,sdkGallery:!0,telemetryHelper:!0,meme:!1,trim:!1,gfnInfo:!1,osd:!0,gfnMicrophone:!1,statistics:!1,gamepadOrientedMode:!1,enableInputControl:!1,controlUGC:!1,connectionStatus:!1,isKBMGameSupported:!0,nvKeyboardSupported:!1,clientIME:!1,useGamepadLSControl:!1,shortcutControls:!1,title:!0,feedback:!0,links:!0,gameplay:!0,virtualKeyboardOnMobile:!0,perfMon:!0,reflexAnalyzer:!0,inStreamPaste:!1,appTheming:!0},l={initData:{},...n};';
const FEATURE_SUPPORT_UI_UNLOCK_REPLACEMENT =
    'const n={igo:!0,shadowPlay:!0,webcam:!0,nvcamera:!0,ppe:!0,graphics:!0,clientInput:!0,hotkey:!0,oscDisplay:!0,os:!0,oscNotification:!0,cache:!0,gallery:!0,sdkGallery:!0,telemetryHelper:!0,meme:!0,trim:!0,gfnInfo:!1,osd:!0,gfnMicrophone:!1,statistics:!0,gamepadOrientedMode:!1,enableInputControl:!1,controlUGC:!1,connectionStatus:!1,isKBMGameSupported:!0,nvKeyboardSupported:!1,clientIME:!1,useGamepadLSControl:!1,shortcutControls:!1,title:!0,feedback:!0,links:!0,gameplay:!0,virtualKeyboardOnMobile:!0,perfMon:!0,reflexAnalyzer:!0,inStreamPaste:!1,appTheming:!0},l={initData:{},...n};';

// Private selection ID for this hash-pinned patch; it is not a native notification ID.
const GENERAL_NOTIFICATION_ANCHOR =
    'handleGeneralNotification(W){if(this.logger.info("General Event: ",W),W.captureFailed)';
const GENERAL_NOTIFICATION_REPLACEMENT =
    'handleGeneralNotification(W){if(this.logger.info("General Event: ",W),W.obsNotification&&/^(RECORD_STARTED|RECORD_STOPPED|RECORD_PAUSED|RECORD_RESUMED|INSTANT_REPLAY_STARTED|INSTANT_REPLAY_STOPPED|INSTANT_REPLAY_SAVED|BROADCAST_STARTED|BROADCAST_STOPPED)$/.test(W.obsNotification.selection)){const N=W.obsNotification,E={RECORD_STARTED:128,RECORD_PAUSED:128,RECORD_RESUMED:128,RECORD_STOPPED:129,INSTANT_REPLAY_STARTED:130,INSTANT_REPLAY_STOPPED:130,INSTANT_REPLAY_SAVED:131,BROADCAST_STARTED:132,BROADCAST_STOPPED:132}[N.selection];this.oscNotificationService.show(E,N.selection,N.arg1,void 0,N.arg2,{durationUnavailable:N.durationUnavailable===!0})}else if(W.captureFailed)';

const NOTIFICATION_CONTROLS_ANCHOR =
    '{saveStr:"noteSaveHLToGallery",control:P.SaveHLFromTempToGallery,enable:this.initialState,controlledNotifiers:[O.HighlightsSavedToGallery]}],this.logger=';
const NOTIFICATION_CONTROLS_REPLACEMENT =
    '{saveStr:"noteSaveHLToGallery",control:P.SaveHLFromTempToGallery,enable:this.initialState,controlledNotifiers:[O.HighlightsSavedToGallery]},{saveStr:"obsRecordStarted",control:1001,enable:this.initialState,controlledNotifiers:[128]},{saveStr:"obsRecordSaved",control:1002,enable:this.initialState,controlledNotifiers:[129]},{saveStr:"obsReplayState",control:1003,enable:this.initialState,controlledNotifiers:[130]},{saveStr:"obsReplaySaved",control:1004,enable:this.initialState,controlledNotifiers:[131]},{saveStr:"obsBroadcastState",control:1005,enable:this.initialState,controlledNotifiers:[132]}],this.logger=';

const NOTIFIER_COMPONENT_ANCHOR =
    'setupNotifier(ae){const st=(0,Va.find)(La,Sr=>Sr.id===ae.selection);';
const NOTIFIER_COMPONENT_REPLACEMENT =
    'setupNotifier(ae){if(ae&&ae.selection>=128&&ae.selection<=132){const Se=ae.arg1,T=this.translateService.currentLang||"",n="th"===String(T).toLowerCase().slice(0,2);let message="",icon="",color="icon-highlighted";switch(Se){case"RECORD_STARTED":message=n?"OBS เริ่มบันทึกแล้ว":"OBS recording started";icon="record";break;case"RECORD_STOPPED":message=n?"OBS หยุดบันทึกแล้ว":"OBS recording stopped";icon="record";color="icon-normal";break;case"RECORD_PAUSED":message=n?"OBS พักการบันทึกแล้ว":"OBS recording paused";icon="record";color="icon-normal";break;case"RECORD_RESUMED":message=n?"OBS กลับมาบันทึกแล้ว":"OBS recording resumed";icon="record";break;case"INSTANT_REPLAY_STARTED":message=n?"OBS เริ่ม Replay Buffer แล้ว":"OBS Replay Buffer started";icon="replay";break;case"INSTANT_REPLAY_STOPPED":message=n?"OBS หยุด Replay Buffer แล้ว":"OBS Replay Buffer stopped";icon="replay";color="icon-normal";break;case"INSTANT_REPLAY_SAVED":message=n?"OBS บันทึก Replay Buffer แล้ว":"OBS replay saved";icon="replay";break;case"BROADCAST_STARTED":message=n?"OBS เริ่มถ่ายทอดสดแล้ว":"OBS stream started";icon="broadcast";break;case"BROADCAST_STOPPED":message=n?"OBS หยุดถ่ายทอดสดแล้ว":"OBS stream stopped";icon="broadcast";color="icon-normal";break}if(!message)return;const durationUnavailable=ae.alternateNotificationData&&ae.alternateNotificationData.durationUnavailable===!0;if("INSTANT_REPLAY_SAVED"===Se&&!durationUnavailable){const mins=Number(ae.arg2),secs=Number(ae.thumb);Number.isInteger(mins)&&mins>=0&&Number.isInteger(secs)&&secs>=0&&secs<60&&(message+=n?" ("+mins+" นาที "+secs+" วินาที)":" ("+mins+"m "+secs+"s)")}this.notifierMessage=message;this.notifierIcon=icon;this.notifierIconColor=color;this.notifierIconBackground="";this.notifierIconPath="";this.notifierWordBreak=!1;this.doFlip=!1;this.countDown=this.countDownStart;this.open();return}const st=(0,Va.find)(La,Sr=>Sr.id===ae.selection);';

const OBS_SETTINGS_ROUTE_ANCHOR =
    '{path:"notifications",component:yo,data:{level:2}},{path:"shortcuts"';
const OBS_SETTINGS_ROUTE_REPLACEMENT =
    '{path:"notifications",component:yo,data:{level:2}},{path:"obs",component:(()=>{class rn extends yo{ngOnInit(){this.caller="../settings/notifications",this.bar("OBS Settings"),this.loadObsSettings()}static{this.\\u0275fac=function(Jt){return new(Jt||rn)(i.rXU(v.J6),i.rXU(f.o_p),i.rXU(l.nX),i.rXU(f.mbZ),i.rXU(f.gZv),i.rXU(f.k$F),i.rXU(f.Rvq),i.rXU(f.xRl),i.rXU(W.S),i.rXU(f.x_y))}}static{this.\\u0275cmp=i.VBU({type:rn,selectors:[["igo-obs-settings"]],standalone:!0,decls:31,vars:16,consts:[["fxLayout","column","fxFlex","","class","nv-hig","style","width:100%;min-width:0;box-sizing:border-box"],["fxFlex","none","fxLayout","row","fxLayoutAlign","start center"],["fxFlex","grow",1,"font-color-primary"],["fxFlex","none",3,"ngModelChange","change","ngModel"],["textChange","text","placeholderText","disabled","textMaxLength","inputType"],["svgIcon","save","titleString","Save settings",3,"clicked","disabled"],["svgIcon","replay","titleString","Test connection",3,"clicked","disabled"],["svgIcon","close","titleString","Clear saved password",3,"clicked","disabled"],[1,"font-color-secondary","notification-label","font-body2"],["fxLayout","column","fxFlex","","style","width:100%;min-width:0;box-sizing:border-box"],["fxFlex","grow",1,"font-color-secondary","notification-label"]],template:function(Jt,Rt){if(1&Jt){const ei=i.RV6();i.j41(0,"div",0),i.j41(1,"div",8),i.EFF(2,"OBS WebSocket connection"),i.k0s(),i.j41(3,"div",8),i.EFF(4,"Connect OBS WebSocket for OBS notifications."),i.k0s(),i.j41(5,"div",1)(6,"div",10),i.EFF(7,"Enable OBS notifications"),i.k0s(),i.j41(8,"mat-slide-toggle",3),i.mxI("ngModelChange",function(Ur){i.eBV(ei);const Ve=i.XpG();return i.DH7(Ve.obsEnabled,Ur)||(Ve.obsEnabled=Ur),i.Njj(Ur)}),i.bIt("change",function(Ur){i.eBV(ei);const Ve=i.XpG();return i.Njj(Ve.obsSettingsToggleChanged(Ur))}),i.k0s()(),i.j41(9,"div",9)(10,"div",8),i.EFF(11,"Host / IP address"),i.k0s(),i.j41(12,"nv-input",4),i.mxI("textChange",function(Ur){i.eBV(ei);const Ve=i.XpG();return i.DH7(Ve.obsHost,Ur)||(Ve.obsHost=Ur),i.Njj(Ur)}),i.k0s()(),i.j41(13,"div",9)(14,"div",8),i.EFF(15,"Port"),i.k0s(),i.j41(16,"nv-input",4),i.mxI("textChange",function(Ur){i.eBV(ei);const Ve=i.XpG();return i.DH7(Ve.obsPort,Ur)||(Ve.obsPort=Ur),i.Njj(Ur)}),i.k0s()(),i.j41(17,"div",9)(18,"div",8),i.EFF(19,"WebSocket password"),i.k0s(),i.j41(20,"nv-input",4),i.mxI("textChange",function(Ur){i.eBV(ei);const Ve=i.XpG();return i.DH7(Ve.obsPassword,Ur)||(Ve.obsPassword=Ur),i.Njj(Ur)}),i.k0s()(),i.j41(21,"div",8),i.EFF(22,"Leave blank to keep the current saved password."),i.k0s(),i.j41(23,"div",1)(24,"div",10),i.EFF(25,"Connection status"),i.k0s(),i.j41(26,"div",10),i.EFF(27),i.k0s()(),i.j41(28,"nv-item-button",5),i.bIt("clicked",function(){i.eBV(ei);const Ur=i.XpG();return i.Njj(Ur.saveObsSettings(!1))}),i.k0s(),i.j41(29,"nv-item-button",6),i.bIt("clicked",function(){i.eBV(ei);const Ur=i.XpG();return i.Njj(Ur.testObsConnection())}),i.k0s(),i.j41(30,"nv-item-button",7),i.bIt("clicked",function(){i.eBV(ei);const Ur=i.XpG();return i.Njj(Ur.clearObsPassword())}),i.k0s(),i.k0s()}if(2&Jt){const Ur=i.XpG();i.R7$(8),i.R50("ngModel",Ur.obsEnabled),i.Y8G("disabled",!Ur.obsSettingsLoaded||Ur.obsSettingsSaving),i.R7$(4),i.R50("text",Ur.obsHost),i.Y8G("disabled",!Ur.obsSettingsLoaded||Ur.obsSettingsSaving)("textMaxLength",253),i.R7$(4),i.R50("text",Ur.obsPort),i.Y8G("disabled",!Ur.obsSettingsLoaded||Ur.obsSettingsSaving)("textMaxLength",5),i.R7$(4),i.R50("text",Ur.obsPassword),i.Y8G("disabled",!Ur.obsSettingsLoaded||Ur.obsSettingsSaving)("textMaxLength",1024)("inputType","password"),i.R7$(7),i.JRh(Ur.obsStatus),i.R7$(),i.Y8G("disabled",!Ur.obsSettingsLoaded||Ur.obsSettingsSaving),i.R7$(),i.Y8G("disabled",!Ur.obsSettingsLoaded||Ur.obsTesting),i.R7$(),i.Y8G("disabled",!Ur.obsSettingsLoaded||!Ur.obsPasswordConfigured||Ur.obsSettingsSaving)}},dependencies:[n.YU,n.Sq,n.bT,a.$,m.DJ,m.sA,m.UI,Qe.PW,se.BC,se.vS,Ve.P2,Z.So,Se.tG,Ce.nM,Be.D9,s(43822).NvItemButton,s(21254).Q],styles:[]})}}return rn})(),data:{level:2}},{path:"shortcuts"';

const OBS_SETTINGS_PAGE_INIT_ANCHOR =
    'ngOnInit(){this.caller="../settings/notifications",this.bar("OBS Settings"),this.loadObsSettings()}';
const OBS_SETTINGS_PAGE_INIT_REPLACEMENT =
    'ngOnInit(){this.caller="../settings/notifications",this.bar("OBS Settings"),this.notifications=[{header:"OBS notifications",enable:!0},{control:1001,text:"settings.MRStatus",state:this.initialState,enable:!0},{control:1002,text:"notification.ManualRecordStopped",state:this.initialState,enable:!0},{control:1003,text:"settings.IRStatus",state:this.initialState,enable:!0},{control:1004,text:"notification.InstantReplaySaved",state:this.initialState,enable:!0},{control:1005,text:"settings.BCStatus",state:this.initialState,enable:!0}];const controls=this.notificationService.getNotificationControls();this.notifications.forEach(row=>{if(row.control){const current=controls.find(control=>control.control===row.control);current&&(row.state=current.enable)}});this.loadObsSettings()}ngOnDestroy(){this.obsPageActive=!1,this.obsStatusTimer&&window.clearInterval(this.obsStatusTimer)}';
const OBS_SETTINGS_ROUTE_HELPER_ANCHOR = 'component:(()=>{class rn extends yo{';
const OBS_SETTINGS_ROUTE_HELPER_REPLACEMENT =
    'component:(()=>{function obsRows(rn,Di){if(1&rn&&(i.nrm(0,"nv-divider",13),i.j41(1,"div",14),i.DNE(2,Fo,2,1,"div",15),i.k0s()),2&rn){const Te=i.XpG();i.R7$(2),i.Y8G("ngForOf",Te.notifications)}}class rn extends yo{';
const OBS_SETTINGS_ROUTE_DIMS_ANCHOR = 'decls:31,vars:16,consts:';
const OBS_SETTINGS_ROUTE_DIMS_REPLACEMENT = 'decls:33,vars:17,consts:';
const OBS_SETTINGS_ROUTE_ROOT_CLASS_ANCHOR =
    '"class","nv-hig","style","width:100%;min-width:0;box-sizing:border-box"';
const OBS_SETTINGS_ROUTE_ROOT_CLASS_REPLACEMENT =
    '"class","nv-hig obs-settings-page","style","width:100%;min-width:0;box-sizing:border-box"';
const OBS_SETTINGS_ROUTE_CONSTS_ANCHOR =
    '["fxFlex","grow",1,"font-color-secondary","notification-label"]],template:function(Jt,Rt){if(1&Jt)';
const OBS_SETTINGS_ROUTE_CONSTS_REPLACEMENT =
    '["fxFlex","grow",1,"font-color-secondary","notification-label"],[],["class","font-color-secondary notification-label",4,"ngIf"],["marginNotReq","true"],["fxFlex","grow",1,"obs-notifications-list"],[4,"ngFor","ngForOf"],[1,"font-color-secondary","notification-label"],[4,"ngIf"],["class","nv-gap-16",4,"ngIf"],["class","notification-label font-color-primary",3,"font-color-tertiary","ngClass",4,"ngIf"],[1,"nv-gap-16"],[1,"notification-label","font-color-primary",3,"ngClass"],[1,"font-color-primary",3,"ngModelChange","change","ngModel"],[1,"font-color-primary",3,"ngClass"],["fxFlex","none","fxLayout","row","fxLayoutAlign","start center","class","toggle-height"],["fxFlex","grow",1,"font-color-primary","font-body1"],["fxFlex","none",1,"settings-padding",3,"ngModelChange","change","ngModel"]],template:function(Jt,Rt){if(1&Jt)';
const OBS_SETTINGS_ROUTE_SUBTITLE_ANCHOR =
    'i.j41(3,"div",8),i.EFF(4,"Connect OBS WebSocket for OBS notifications.")';
const OBS_SETTINGS_ROUTE_SUBTITLE_REPLACEMENT =
    'i.j41(3,"div",16),i.EFF(4,"Connect OBS WebSocket for OBS notifications.")';
const OBS_SETTINGS_ROUTE_TOGGLE_ANCHOR =
    'i.j41(5,"div",1)(6,"div",10),i.EFF(7,"Enable OBS notifications"),i.k0s(),i.j41(8,"mat-slide-toggle",3),';
const OBS_SETTINGS_ROUTE_TOGGLE_REPLACEMENT =
    'i.j41(5,"div",24)(6,"div",25),i.EFF(7,"Enable OBS notifications"),i.k0s(),i.j41(8,"mat-slide-toggle",26),';
const OBS_SETTINGS_ROUTE_TEMPLATE_ANCHOR =
    'i.j41(30,"nv-item-button",7),i.bIt("clicked",function(){i.eBV(ei);const Ur=i.XpG();return i.Njj(Ur.clearObsPassword())}),i.k0s(),i.k0s()}if(2&Jt){const Ur=i.XpG();';
const OBS_SETTINGS_ROUTE_TEMPLATE_REPLACEMENT =
    'i.j41(30,"nv-item-button",7),i.bIt("clicked",function(){i.eBV(ei);const Ur=i.XpG();return i.Njj(Ur.clearObsPassword())}),i.k0s(),i.DNE(31,obsRows,3,1,"ng-container",12),i.nrm(32,"nv-divider",13),i.k0s()}if(2&Jt){const Ur=i.XpG();';
const OBS_SETTINGS_ROUTE_BINDING_ANCHOR =
    'i.Y8G("disabled",!Ur.obsSettingsLoaded||!Ur.obsPasswordConfigured||Ur.obsSettingsSaving)}},dependencies:';
const OBS_SETTINGS_ROUTE_BINDING_REPLACEMENT =
    'i.Y8G("disabled",!Ur.obsSettingsLoaded||!Ur.obsPasswordConfigured||Ur.obsSettingsSaving),i.R7$(),i.Y8G("ngIf",!0)}},dependencies:';
const OBS_SETTINGS_ROUTE_LEVEL_ANCHOR = 'data:{level:2}},{path:"shortcuts"';
const OBS_SETTINGS_ROUTE_LEVEL_REPLACEMENT = 'data:{level:3}},{path:"shortcuts"';

const OBS_SETTINGS_TILE_ANCHOR =
    'i.k0s()(),i.DNE(6,Pi,4,3,"ng-container",5)(7,no,4,2,"ng-template",null,0,i.C5r),i.k0s()}if(2&Jt){const ei=i.sdS(8);';
const OBS_SETTINGS_TILE_REPLACEMENT =
    'i.k0s()(),i.DNE(6,Pi,4,3,"ng-container",5)(7,no,4,2,"ng-template",null,0,i.C5r),i.nrm(9,"nv-divider",13),i.j41(10,"nv-item-button",24),i.bIt("clicked",function(){i.eBV(ei);const Ur=i.XpG();return i.Njj(Ur.obsSettingsClicked())}),i.k0s(),i.k0s()}if(2&Jt){const ei=i.sdS(8);';
const OBS_SETTINGS_TILE_STATIC_INPUTS_ANCHOR =
    '[1,"font-color-primary",3,"ngClass"]],template:function(Jt,Rt){if(1&Jt)';
const OBS_SETTINGS_TILE_STATIC_INPUTS_REPLACEMENT =
    '[1,"font-color-primary",3,"ngClass"],["svgIcon","record","titleString","OBS Settings","subTitle","Manage OBS notifications","chevron","true","class","obs-settings-entry"]],template:function(Jt,Rt){if(1&Jt)';
const OBS_SETTINGS_TILE_DECLS_ANCHOR =
    'selectors:[["igo-notifications"]],features:[i.Vt3],decls:9,vars:13';
const OBS_SETTINGS_TILE_DECLS_REPLACEMENT =
    'selectors:[["igo-notifications"]],features:[i.Vt3],decls:11,vars:13';
const OBS_SETTINGS_CLICK_METHOD_ANCHOR =
    'notificationsToggleEvent(Te){this.notificationSettingChanged=!0';
const OBS_SETTINGS_CLICK_METHOD_REPLACEMENT =
    'obsSettingsClicked(){this.navigationService.navigate(["../settings/obs"],{relativeTo:this.route.parent,skipLocationChange:!0},f.jby.notifications)}obsRequest(path,method,payload){return new Promise((resolve,reject)=>{const request=new XMLHttpRequest;request.open(method||"GET",path,!0),request.timeout=8e3,payload!==void 0&&request.setRequestHeader("Content-Type","application/json"),request.onload=()=>{let body={};try{body=request.responseText?JSON.parse(request.responseText):{}}catch(error){reject(new Error("Invalid OBS settings response"));return}if(!body||"object"!=typeof body)body={};if(request.status<200||request.status>=300){reject(new Error(body.message||body.error||"HTTP "+request.status));return}resolve(body)},request.onerror=()=>reject(new Error("Unable to reach the OBS settings service")),request.ontimeout=()=>reject(new Error("OBS settings request timed out")),request.send(payload===void 0?null:JSON.stringify(payload))})}loadObsSettings(){this.obsPageActive=!0,this.obsStatusTimer&&window.clearInterval(this.obsStatusTimer),this.obsSettingsLoaded=!1,this.obsSettingsSaving=!1,this.obsTesting=!1,this.obsEnabled=!1,this.obsSavedEnabled=!1,this.obsHost="127.0.0.1",this.obsPort="4455",this.obsPassword="",this.obsPasswordConfigured=!1,this.obsStatus="Loading OBS settings...";return this.obsRequest("/OBS/v.1.0/settings").then(settings=>{this.obsEnabled=settings.enabled===!0,this.obsSavedEnabled=this.obsEnabled,this.obsHost=settings.host||"127.0.0.1",this.obsPort=String(settings.port||4455),this.obsPassword="",this.obsPasswordConfigured=settings.passwordConfigured===!0,this.obsSettingsLoaded=!0;return this.refreshObsStatus()}).then(status=>{this.obsPageActive&&(this.obsStatusTimer=window.setInterval(()=>{this.obsPageActive&&this.obsSettingsLoaded&&!this.obsTesting&&this.refreshObsStatus()},3e3));return status}).catch(error=>{this.obsSettingsLoaded=!1,this.obsStatus="Unable to load OBS settings: "+error.message})}refreshObsStatus(){if(this.obsStatusRefreshing)return Promise.resolve(null);this.obsStatusRefreshing=!0;return this.obsRequest("/OBS/v.1.0/status").then(status=>{this.obsStatus=status.enabled?status.connected?"Connected · "+(status.host||this.obsHost)+":"+(status.port||this.obsPort):"Disconnected · "+(status.error||"waiting for OBS"):"Disabled";return status}).catch(error=>{this.obsStatus="Connection status unavailable: "+error.message;return null}).then(status=>{this.obsStatusRefreshing=!1;return status})}obsSettingsToggleChanged(event){this.obsEnabled=!!event.checked;return this.saveObsSettings(!1)}saveObsSettings(clearPassword){if(!this.obsSettingsLoaded||this.obsSettingsSaving)return;const host=String(this.obsHost||"").trim(),portText=String(this.obsPort||"").trim(),port=Number(portText),savedEnabled=this.obsSavedEnabled;if(!host||!/^[0-9]+$/.test(portText)||!Number.isInteger(port)||port<1||port>65535){this.obsEnabled=savedEnabled,this.obsStatus="Enter a valid host and port (1-65535).";return}const passwordProvided=!!this.obsPassword,payload={enabled:this.obsEnabled,host:host,port:port};this.obsPassword&&(payload.password=this.obsPassword),clearPassword&&(payload.clearPassword=!0),this.obsSettingsSaving=!0,this.obsStatus="Saving OBS settings...";return this.obsRequest("/OBS/v.1.0/settings","POST",payload).then(settings=>{this.obsHost=typeof settings.host==="string"?settings.host:host,this.obsPort=String(settings.port||port),typeof settings.enabled==="boolean"&&(this.obsEnabled=settings.enabled),this.obsSavedEnabled=this.obsEnabled,this.obsPassword="",this.obsPasswordConfigured=typeof settings.passwordConfigured==="boolean"?settings.passwordConfigured:clearPassword?!1:passwordProvided||this.obsPasswordConfigured,this.obsSettingsSaving=!1;return this.refreshObsStatus()}).catch(error=>{this.obsEnabled=savedEnabled,this.obsSettingsSaving=!1,this.obsStatus="Unable to save OBS settings: "+error.message})}testObsConnection(){if(!this.obsEnabled){this.obsStatus="Enable OBS notifications before testing the connection.";return}this.obsTesting=!0,this.obsStatus="Testing OBS connection...";return this.obsRequest("/OBS/v.1.0/test","POST",{}).then(result=>{if(result.ok!==!0)throw new Error(result.message||result.error||"OBS connection test failed");this.obsStatus="Connected · OBS "+(result.version||"version available");return this.refreshObsStatus().then(()=>result)}).catch(error=>{this.obsStatus="OBS connection test failed: "+error.message}).then(()=>{this.obsTesting=!1})}clearObsPassword(){this.obsPassword="",this.saveObsSettings(!0)}notificationsToggleEvent(Te){this.notificationSettingChanged=!0';
const OBS_SETTINGS_LIFECYCLE_ANCHOR =
    'ngOnDestroy(){this.isNvApp&&this.notificationSettingChanged?this.sendNotificationSettingsChangeTelemetry():this.logger.info("Notification settings telemetry will not be sent")}';
const OBS_SETTINGS_LIFECYCLE_REPLACEMENT =
    'ngOnDestroy(){this.obsPageActive=!1,this.obsStatusTimer&&window.clearInterval(this.obsStatusTimer),this.isNvApp&&this.notificationSettingChanged?this.sendNotificationSettingsChangeTelemetry():this.logger.info("Notification settings telemetry will not be sent")}';
const OBS_SETTINGS_BUTTON_EXPORT_ANCHOR =
    's.d(z,{j:()=>L});var n=s(58527)';
const OBS_SETTINGS_BUTTON_EXPORT_REPLACEMENT =
    's.d(z,{j:()=>L,NvItemButton:()=>L});var n=s(58527)';
const OBS_SETTINGS_BUTTON_DEPENDENCY_ANCHOR =
    'dependencies:[n.YU,n.Sq,n.bT,a.$,m.DJ,m.sA,m.UI,Qe.PW,se.BC,se.vS,Ve.P2,Z.So,Se.tG,Ce.nM,Be.D9],styles:';
const OBS_SETTINGS_BUTTON_DEPENDENCY_REPLACEMENT =
    'dependencies:[s(43822).NvItemButton,s(21254).Q,n.YU,n.Sq,n.bT,a.$,m.DJ,m.sA,m.UI,Qe.PW,se.BC,se.vS,Ve.P2,Z.So,Se.tG,Ce.nM,Be.D9],styles:';
const NV_INPUT_INPUTS_ANCHOR =
    'inputs:{textMaxLength:"textMaxLength",text:"text",disabled:"disabled",characterCounter:"characterCounter",readonly:"readonly",tabindex:"tabindex",placeholderText:"placeholderText",isColorCode:"isColorCode",defaultColorCode:"defaultColorCode"},outputs:';
const NV_INPUT_INPUTS_REPLACEMENT =
    'inputs:{textMaxLength:"textMaxLength",text:"text",disabled:"disabled",characterCounter:"characterCounter",readonly:"readonly",tabindex:"tabindex",placeholderText:"placeholderText",isColorCode:"isColorCode",defaultColorCode:"defaultColorCode",inputType:"inputType"},outputs:';
const NV_INPUT_TEMPLATE_ANCHOR =
    'n.Y8G("placeholder",n.i5U(4,6,null==D.placeholderText?null:D.placeholderText.text,n.eq3(9,P,null==D.placeholderText?null:D.placeholderText.arg))),n.R50("ngModel",D.text),n.Y8G("disabled",D.disabled)("readonly",D.readonly)("tabindex",D.tabindex),n.R7$(3)';
const NV_INPUT_TEMPLATE_REPLACEMENT =
    'n.Y8G("placeholder",n.i5U(4,6,null==D.placeholderText?null:D.placeholderText.text,n.eq3(9,P,null==D.placeholderText?null:D.placeholderText.arg))),n.Y8G("type",D.inputType||"text"),n.R50("ngModel",D.text),n.Y8G("disabled",D.disabled)("readonly",D.readonly)("tabindex",D.tabindex),n.R7$(3)';
const NV_INPUT_VARS_ANCHOR = 'decls:6,vars:11,consts:';
const NV_INPUT_VARS_REPLACEMENT = 'decls:6,vars:12,consts:';

function replaceExactlyOnce(source, anchor, replacement) {
    const first = source.indexOf(anchor);
    if (first === -1 || source.indexOf(anchor, first + anchor.length) !== -1) {
        const error = new Error('NEXT Overlay notifier patch anchor is missing or ambiguous');
        error.code = 'OBS_NOTIFIER_PATCH_ANCHOR_MISMATCH';
        throw error;
    }

    return source.slice(0, first) + replacement + source.slice(first + anchor.length);
}

function patchMainBundle(contents) {
    if (!Buffer.isBuffer(contents)) {
        throw new TypeError('NEXT Overlay main bundle must be supplied as a Buffer');
    }

    const digest = crypto.createHash('sha256').update(contents).digest('hex');
    if (digest !== EXPECTED_MAIN_SHA256) {
        const error = new Error('Unsupported NEXT Overlay main bundle SHA-256: ' + digest);
        error.code = 'OBS_NOTIFIER_BUNDLE_UNSUPPORTED';
        throw error;
    }

    let patched = contents.toString('utf8');
    patched = replaceExactlyOnce(
        patched,
        FEATURE_SUPPORT_UI_UNLOCK_ANCHOR,
        FEATURE_SUPPORT_UI_UNLOCK_REPLACEMENT);
    patched = replaceExactlyOnce(patched, GENERAL_NOTIFICATION_ANCHOR, GENERAL_NOTIFICATION_REPLACEMENT);
    patched = replaceExactlyOnce(patched, NOTIFICATION_CONTROLS_ANCHOR, NOTIFICATION_CONTROLS_REPLACEMENT);
    patched = replaceExactlyOnce(patched, OBS_SETTINGS_TILE_ANCHOR, OBS_SETTINGS_TILE_REPLACEMENT);
    patched = replaceExactlyOnce(patched, OBS_SETTINGS_TILE_STATIC_INPUTS_ANCHOR, OBS_SETTINGS_TILE_STATIC_INPUTS_REPLACEMENT);
    patched = replaceExactlyOnce(patched, OBS_SETTINGS_TILE_DECLS_ANCHOR, OBS_SETTINGS_TILE_DECLS_REPLACEMENT);
    let obsSettingsRoute = replaceExactlyOnce(
        OBS_SETTINGS_ROUTE_REPLACEMENT,
        OBS_SETTINGS_PAGE_INIT_ANCHOR,
        OBS_SETTINGS_PAGE_INIT_REPLACEMENT);
    obsSettingsRoute = replaceExactlyOnce(
        obsSettingsRoute,
        OBS_SETTINGS_ROUTE_HELPER_ANCHOR,
        OBS_SETTINGS_ROUTE_HELPER_REPLACEMENT);
    obsSettingsRoute = replaceExactlyOnce(
        obsSettingsRoute,
        OBS_SETTINGS_ROUTE_DIMS_ANCHOR,
        OBS_SETTINGS_ROUTE_DIMS_REPLACEMENT);
    obsSettingsRoute = replaceExactlyOnce(
        obsSettingsRoute,
        OBS_SETTINGS_ROUTE_ROOT_CLASS_ANCHOR,
        OBS_SETTINGS_ROUTE_ROOT_CLASS_REPLACEMENT);
    obsSettingsRoute = replaceExactlyOnce(
        obsSettingsRoute,
        OBS_SETTINGS_ROUTE_CONSTS_ANCHOR,
        OBS_SETTINGS_ROUTE_CONSTS_REPLACEMENT);
    obsSettingsRoute = replaceExactlyOnce(
        obsSettingsRoute,
        OBS_SETTINGS_ROUTE_TOGGLE_ANCHOR,
        OBS_SETTINGS_ROUTE_TOGGLE_REPLACEMENT);
    obsSettingsRoute = replaceExactlyOnce(
        obsSettingsRoute,
        OBS_SETTINGS_ROUTE_SUBTITLE_ANCHOR,
        OBS_SETTINGS_ROUTE_SUBTITLE_REPLACEMENT);
    obsSettingsRoute = replaceExactlyOnce(
        obsSettingsRoute,
        OBS_SETTINGS_ROUTE_TEMPLATE_ANCHOR,
        OBS_SETTINGS_ROUTE_TEMPLATE_REPLACEMENT);
    obsSettingsRoute = replaceExactlyOnce(
        obsSettingsRoute,
        OBS_SETTINGS_ROUTE_BINDING_ANCHOR,
        OBS_SETTINGS_ROUTE_BINDING_REPLACEMENT);
    obsSettingsRoute = replaceExactlyOnce(
        obsSettingsRoute,
        OBS_SETTINGS_ROUTE_LEVEL_ANCHOR,
        OBS_SETTINGS_ROUTE_LEVEL_REPLACEMENT);
    patched = replaceExactlyOnce(patched, OBS_SETTINGS_ROUTE_ANCHOR, obsSettingsRoute);
    patched = replaceExactlyOnce(patched, OBS_SETTINGS_CLICK_METHOD_ANCHOR, OBS_SETTINGS_CLICK_METHOD_REPLACEMENT);
    patched = replaceExactlyOnce(patched, OBS_SETTINGS_LIFECYCLE_ANCHOR, OBS_SETTINGS_LIFECYCLE_REPLACEMENT);
    patched = replaceExactlyOnce(patched, OBS_SETTINGS_BUTTON_EXPORT_ANCHOR, OBS_SETTINGS_BUTTON_EXPORT_REPLACEMENT);
    patched = replaceExactlyOnce(patched, OBS_SETTINGS_BUTTON_DEPENDENCY_ANCHOR, OBS_SETTINGS_BUTTON_DEPENDENCY_REPLACEMENT);
    patched = replaceExactlyOnce(patched, NV_INPUT_INPUTS_ANCHOR, NV_INPUT_INPUTS_REPLACEMENT);
    patched = replaceExactlyOnce(patched, NV_INPUT_TEMPLATE_ANCHOR, NV_INPUT_TEMPLATE_REPLACEMENT);
    patched = replaceExactlyOnce(patched, NV_INPUT_VARS_ANCHOR, NV_INPUT_VARS_REPLACEMENT);
    patched = replaceExactlyOnce(patched, NOTIFIER_COMPONENT_ANCHOR, NOTIFIER_COMPONENT_REPLACEMENT);
    return Buffer.from(patched, 'utf8');
}

module.exports = {patchMainBundle: patchMainBundle};
