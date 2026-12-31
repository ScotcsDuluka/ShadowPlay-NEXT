'use strict';

const crypto = require('crypto');
const EXPECTED_SHA256 = '45cd035a32677a23232e94a016101bab981bd39064c0e0998af82f59b99f0c7c';

const ANCHOR = 'const n={igo:!0,shadowPlay:!0,webcam:!1,nvcamera:!0,ppe:!0,graphics:!0,clientInput:!1,hotkey:!0,oscDisplay:!0,os:!0,oscNotification:!0,cache:!0,gallery:!0,sdkGallery:!0,telemetryHelper:!0,meme:!1,trim:!1,gfnInfo:!1,osd:!0,gfnMicrophone:!1,statistics:!1,gamepadOrientedMode:!1,enableInputControl:!1,controlUGC:!1,connectionStatus:!1,isKBMGameSupported:!0,nvKeyboardSupported:!1,clientIME:!1,useGamepadLSControl:!1,shortcutControls:!1,title:!0,feedback:!0,links:!0,gameplay:!0,virtualKeyboardOnMobile:!0,perfMon:!0,reflexAnalyzer:!0,inStreamPaste:!1,appTheming:!0},l={initData:{},...n};';
const UNLOCKED = 'const n={igo:!0,shadowPlay:!0,webcam:!0,nvcamera:!0,ppe:!0,graphics:!0,clientInput:!0,hotkey:!0,oscDisplay:!0,os:!0,oscNotification:!0,cache:!0,gallery:!0,sdkGallery:!0,telemetryHelper:!0,meme:!0,trim:!0,gfnInfo:!1,osd:!0,gfnMicrophone:!1,statistics:!0,gamepadOrientedMode:!1,enableInputControl:!1,controlUGC:!1,connectionStatus:!1,isKBMGameSupported:!0,nvKeyboardSupported:!1,clientIME:!1,useGamepadLSControl:!1,shortcutControls:!1,title:!0,feedback:!0,links:!0,gameplay:!0,virtualKeyboardOnMobile:!0,perfMon:!0,reflexAnalyzer:!0,inStreamPaste:!1,appTheming:!0},l={initData:{},...n};';

const SETTINGS_TEMPLATE =
    'template:function(Jt,Rt){1&Jt&&(i.j41(0,"div",0),i.DNE(1,M,1,2,"nv-item-button",1)(2,D,1,2,"nv-item-button",2)(3,I,1,2,"nv-item-button",3)(4,U,1,2,"nv-item-button",4),i.j41(5,"nv-item-button",5),i.bIt("clicked",function(){return Rt.headsupClicked()}),i.k0s(),i.j41(6,"nv-item-button",6),i.bIt("clicked",function(){return Rt.notificationsClicked()}),i.k0s(),i.DNE(7,V,1,0,"nv-divider",7)(8,T,1,1,"nv-item-button",8)(9,N,1,1,"nv-item-button",9)(10,L,1,1,"nv-item-button",10)(11,E,1,1,"nv-item-button",11)(12,g,1,0,"nv-divider",7)(13,R,1,1,"nv-item-button",12),i.k0s()),2&Jt&&(i.Y8G("fxLayoutGap",Rt.tvMode?"24px":"8px"),i.R7$(),i.Y8G("ngIf",Rt.showGeneral),i.R7$(),i.Y8G("ngIf",Rt.showGameplay),i.R7$(),i.Y8G("ngIf",Rt.showSystem),i.R7$(),i.Y8G("ngIf",Rt.showShortcutControls),i.R7$(),i.Y8G("chevron",!0)("tvRightIconExtraPadding",!1),i.R7$(),i.Y8G("chevron",!0)("tvRightIconExtraPadding",!1),i.R7$(),i.Y8G("ngIf",Rt.galleryEnabled||Rt.shadowPlayEnable),i.R7$(),i.Y8G("ngIf",Rt.galleryEnabled&&Rt.isGfn),i.R7$(),i.Y8G("ngIf",Rt.showAudio&&Rt.shadowPlayEnable),i.R7$(),i.Y8G("ngIf",Rt.shadowPlayEnable),i.R7$(),i.Y8G("ngIf",Rt.shadowPlayEnable),i.R7$(),i.Y8G("ngIf",Rt.showDebug),i.R7$(),i.Y8G("ngIf",Rt.showDebug))}';
const SETTINGS_FPS_TEMPLATE =
    SETTINGS_TEMPLATE.replace('i.DNE(1,M,1,2,"nv-item-button",1)(2,D,1,2,"nv-item-button",2)(3,I,1,2,"nv-item-button",3)(4,U,1,2,"nv-item-button",4),i.j41(5,"nv-item-button",5),i.bIt("clicked",function(){return Rt.headsupClicked()}),i.k0s(),i.j41(6,"nv-item-button",6),i.bIt("clicked",function(){return Rt.notificationsClicked()}),i.k0s(),i.DNE(7,V,1,0,"nv-divider",7)(8,T,1,1,"nv-item-button",8)(9,N,1,1,"nv-item-button",9)(10,L,1,1,"nv-item-button",10)(11,E,1,1,"nv-item-button",11)(12,g,1,0,"nv-divider",7)(13,R,1,1,"nv-item-button",12),i.k0s())',
        'i.DNE(1,M,1,2,"nv-item-button",1)(2,D,1,2,"nv-item-button",2)(3,I,1,2,"nv-item-button",3)(4,U,1,2,"nv-item-button",4),i.j41(5,"nv-item-button",5),i.bIt("clicked",function(){return Rt.headsupClicked()}),i.k0s(),i.j41(6,"nv-item-button",6),i.bIt("clicked",function(){return Rt.notificationsClicked()}),i.k0s(),i.DNE(7,V,1,0,"nv-divider",7)(8,T,1,1,"nv-item-button",8)(9,N,1,1,"nv-item-button",9)(10,L,1,1,"nv-item-button",10)(11,E,1,1,"nv-item-button",11)(12,g,1,0,"nv-divider",7)(13,R,1,1,"nv-item-button",12),i.j41(14,"nv-item-button",22),i.bIt("clicked",function(){return Rt.systemClicked()}),i.k0s(),i.k0s())')
        .replace('i.Y8G("ngIf",Rt.showDebug))}', 'i.Y8G("ngIf",Rt.showDebug))}');

const SYSTEM_TEMPLATE =
    'template:function(Jt,Rt){1&Jt&&(i.j41(0,"div",0),i.DNE(1,va,11,24,"div",1)(2,Tn,7,15,"div",2),i.k0s()),2&Jt&&(i.R7$(),i.Y8G("ngIf",Rt.isClipboardPasteEnable),i.R7$(),i.Y8G("ngIf",Rt.isKeyboardLayoutEnabled))}';

const FPS_TEMPLATE =
    'template:function(Jt,Rt){1&Jt&&(i.j41(0,"div",0),i.DNE(1,va,11,24,"div",1)(2,Tn,7,15,"div",2),' +
    'i.j41(3,"div",17)(4,"span",18),i.EFF(5,"Overlay FPS render"),i.k0s(),' +
    'i.j41(6,"span",19),i.EFF(7,"Set the Desktop Overlay rendering frame-rate limit."),i.k0s(),' +
    'i.j41(8,"nv-hig-slider",20),i.bIt("valueChange",function(tr){return Rt.onOverlayFpsChange(tr)}),i.k0s(),' +
    'i.j41(9,"span",21),i.EFF(10),i.k0s()(),i.k0s()),' +
    '2&Jt&&(i.R7$(),i.Y8G("ngIf",Rt.isClipboardPasteEnable),i.R7$(),i.Y8G("ngIf",Rt.isKeyboardLayoutEnabled),' +
    'i.R7$(6),i.Y8G("min",60)("max",240)("step",1)("value",Rt.overlayFps)("disabled",Rt.overlayFpsBusy)' +
    '("valueEntry",!0)("formatTextAs","integer"),i.R7$(2),i.JRh(Rt.overlayFpsStatus))}';

const FPS_STYLES = '.overlay-fps-panel[_ngcontent-%COMP%]{box-sizing:border-box;width:100%;min-width:0;padding:16px;display:flex;flex-direction:column;gap:8px}.overlay-fps-title[_ngcontent-%COMP%]{font-family:NVIDIA,sans-serif;font-size:16px;line-height:24px;font-weight:500;color:var(--hig-ui-text-primary-color,#fff)}.overlay-fps-description[_ngcontent-%COMP%]{font-family:NVIDIA,sans-serif;font-size:14px;line-height:20px;color:var(--hig-ui-text-secondary-color,#ffffffb3)}.overlay-fps-slider[_ngcontent-%COMP%]{box-sizing:border-box;width:100%;min-width:0;padding:8px 8px 0}.overlay-fps-slider[_ngcontent-%COMP%] nv-hig-slider{display:block;width:100%}.overlay-fps-status[_ngcontent-%COMP%]{padding:0 8px 8px;font-family:NVIDIA,sans-serif;font-size:12px;line-height:18px;color:var(--hig-ui-text-secondary-color,#ffffffb3)}';

const FPS_RUNTIME =
'(function () {' +
' var proto = B.prototype; var originalOnInit = proto.ngOnInit;' +
' function later(self, callback) { window.setTimeout(function () { var apply = function () { callback(); }; try { var zone = self.injector && self.injector.get(i.SKi); if (zone && typeof zone.run === "function") { zone.run(apply); return; } } catch (ignored) {} apply(); }, 0); }' +
' function request(command, fps, onSuccess, onFailure) {' +
'   if (typeof window.cefQuery !== "function") { onFailure("Native CEF query bridge is unavailable"); return; }' +
'   var payload = { command: command }; if (typeof fps === "number") payload.fps = fps;' +
'   try { window.cefQuery({ request: JSON.stringify(payload), persistent: false, onSuccess: onSuccess,' +
'     onFailure: function (code, message) { onFailure(message || ("CEF query failed: " + code)); } });' +
'   } catch (error) { onFailure(error && error.message ? error.message : String(error)); }' +
' }' +
' function readState(raw) {' +
'   var state; try { state = JSON.parse(raw); } catch (error) { throw new Error("Host returned invalid FPS data"); }' +
'   if (!state || state.error) throw new Error(state && state.error ? state.error : "Host returned no FPS state");' +
'   var fps = Number(state.fps); if (!Number.isFinite(fps)) throw new Error("Host FPS value is invalid");' +
'   return { state: state, fps: Math.round(fps) };' +
' }' +
' proto.onOverlaySettingsClicked = function () { this.systemClicked(); };' +
' proto.ngOnInit = function () { if (typeof originalOnInit === "function") originalOnInit.apply(this, arguments); this.loadOverlayFpsSetting(); };' +
' proto.loadOverlayFpsSetting = function () {' +
'   var self = this; this.overlayFps = 60; this.overlayFpsBusy = true; this.overlayFpsStatus = "Reading current Host setting...";' +
'   request("QUERY_OSC_GET_FPS", null, function (raw) { later(self, function () {' +
'     try { var result = readState(raw); self.overlayFps = Math.max(60, Math.min(240, result.fps)); self.overlayFpsBusy = false;' +
'       self.overlayFpsStatus = Number(result.state.effectiveFps) < result.fps ? ("Saved: " + result.fps + " FPS · effective cap: " + result.state.effectiveFps + " FPS") : ("Host renderer limit: " + result.fps + " FPS");' +
'     } catch (error) { self.overlayFpsBusy = false; self.overlayFpsStatus = "Unable to read FPS: " + error.message; }' +
'   }); }, function (message) { later(self, function () { self.overlayFpsBusy = false; self.overlayFpsStatus = "Host connection failed: " + message; }); });' +
' };' +
' proto.onOverlayFpsChange = function (value) {' +
'   if (this.overlayFpsBusy) return; var fps = Math.round(Number(value)); if (!Number.isFinite(fps)) return;' +
'   fps = Math.max(60, Math.min(240, fps)); var self = this; var previous = this.overlayFps;' +
'   this.overlayFps = fps; this.overlayFpsBusy = true; this.overlayFpsStatus = "Applying " + fps + " FPS...";' +
'   request("QUERY_OSC_SET_FPS", fps, function (raw) { later(self, function () {' +
'     try { var result = readState(raw); self.overlayFps = Math.max(60, Math.min(240, result.fps)); self.overlayFpsBusy = false;' +
'       self.overlayFpsStatus = Number(result.state.effectiveFps) < result.fps ? ("Saved: " + result.fps + " FPS · effective cap: " + result.state.effectiveFps + " FPS") : ("Applied: " + result.fps + " FPS");' +
'     } catch (error) { self.overlayFps = previous; self.overlayFpsBusy = false; self.overlayFpsStatus = "Apply failed: " + error.message; }' +
'   }); }, function (message) { later(self, function () { self.overlayFps = previous; self.overlayFpsBusy = false; self.overlayFpsStatus = "Apply failed: " + message; }); });' +
' };' +
'})();';

function replaceOnce(source, anchor, replacement, label) {
    const first = source.indexOf(anchor);
    if (first === -1 || source.indexOf(anchor, first + anchor.length) !== -1) {
        const error = new Error('NEXT Overlay native FPS patch anchor mismatch: ' + label);
        error.code = 'FEATURE_SUPPORT_PATCH_ANCHOR_MISMATCH';
        throw error;
    }
    return source.slice(0, first) + replacement + source.slice(first + anchor.length);
}

function patchNativeOverlaySettings(source) {
    source = replaceOnce(
        source,
        'selectors:[["igo-settings"]],features:[i.Vt3],decls:14,vars:16',
        'selectors:[["igo-settings"]],features:[i.Vt3],decls:23,vars:26',
        'igo-settings declaration/binding count'
    );

    const createTail = 'i.DNE(7,V,1,0,"nv-divider",7)(8,T,1,1,"nv-item-button",8)(9,N,1,1,"nv-item-button",9)(10,L,1,1,"nv-item-button",10)(11,E,1,1,"nv-item-button",11)(12,g,1,0,"nv-divider",7)(13,R,1,1,"nv-item-button",12),i.k0s()),2&Jt&&(';
    const createTailWithFps = 'i.DNE(7,V,1,0,"nv-divider",7)(8,T,1,1,"nv-item-button",8)(9,N,1,1,"nv-item-button",9)(10,L,1,1,"nv-item-button",10)(11,E,1,1,"nv-item-button",11)(12,g,1,0,"nv-divider",7)(13,R,1,1,"nv-item-button",12),' +
        'i.j41(14,"nv-item-button",22),i.bIt("clicked",function(){return Rt.onOverlaySettingsClicked()}),i.k0s(),' +
        'i.j41(15,"div",23)(16,"div",24),i.EFF(17,"Overlay FPS render"),i.k0s(),' +
        'i.j41(18,"div",25),i.EFF(19,"Set the Desktop Overlay rendering frame-rate limit."),i.k0s(),' +
        'i.j41(20,"nv-hig-slider",26),i.bIt("valueChange",function(value){return Rt.onOverlayFpsChange(value)}),i.k0s(),' +
        'i.j41(21,"div",27),i.EFF(22),i.k0s(),i.k0s(),i.k0s()),2&Jt&&(';
    const updateTail = 'i.R7$(),i.Y8G("ngIf",Rt.showDebug))}';
    const updateTailWithFps = 'i.R7$(),i.Y8G("ngIf",Rt.showDebug),' +
        'i.R7$(),i.Y8G("chevron",!1)("tvRightIconExtraPadding",!1),' +
        'i.R7$(6),i.Y8G("min",60)("max",240)("step",1)("value",Rt.overlayFps)("disabled",Rt.overlayFpsBusy)' +
        '("valueEntry",!0)("formatTextAs","integer"),i.R7$(),i.JRh(Rt.overlayFpsStatus))}';

    const expandedTemplate = SETTINGS_TEMPLATE
        .replace(createTail, createTailWithFps)
        .replace(updateTail, updateTailWithFps);
    if (expandedTemplate === SETTINGS_TEMPLATE ||
        expandedTemplate.indexOf('nv-hig-slider') === -1 ||
        expandedTemplate.indexOf('Rt.onOverlaySettingsClicked()') === -1) {
        const error = new Error('NEXT Overlay igo-settings native FPS template anchors are missing or ambiguous');
        error.code = 'FEATURE_SUPPORT_PATCH_ANCHOR_MISMATCH';
        throw error;
    }
    source = replaceOnce(source, SETTINGS_TEMPLATE, expandedTemplate, 'igo-settings native FPS template');

    const settingsSelector = 'selectors:[["igo-settings"]]';
    const settingsAt = source.indexOf(settingsSelector);
    const constStart = source.indexOf('consts:[', settingsAt);
    const constEnd = source.indexOf('],template:function(Jt,Rt)', constStart);
    if (settingsAt === -1 || constStart === -1 || constEnd === -1) {
        const error = new Error('NEXT Overlay igo-settings constants are unavailable');
        error.code = 'FEATURE_SUPPORT_PATCH_ANCHOR_MISMATCH';
        throw error;
    }
    const extraConstants =
        ',["svgIcon","desktop","titleString","Overlay Settings",3,"chevron","tvRightIconExtraPadding","clicked"]' +
        ',["fxLayout","column",1,"overlay-fps-panel"]' +
        ',[1,"font-body1","font-color-primary","overlay-fps-title"]' +
        ',[1,"font-body2","font-color-secondary","overlay-fps-description"]' +
        ',["fxFlex","","valueEntry","true","formatTextAs","integer",1,"overlay-fps-slider",3,"valueChange","min","max","step","value","disabled"]' +
        ',[1,"font-body2","font-color-secondary","overlay-fps-status"]';
    source = source.slice(0, constEnd) + extraConstants + source.slice(constEnd);

    const depsAt = source.indexOf('dependencies:[', settingsAt);
    const depsEnd = source.indexOf(']', depsAt);
    if (depsAt === -1 || depsEnd === -1 || depsEnd > source.indexOf('styles:[', depsAt)) {
        const error = new Error('NEXT Overlay igo-settings dependencies are unavailable');
        error.code = 'FEATURE_SUPPORT_PATCH_ANCHOR_MISMATCH';
        throw error;
    }
    source = source.slice(0, depsEnd) + ',s(5428).t' + source.slice(depsEnd);

    const stylesAt = source.indexOf('styles:[', settingsAt);
    const stylesArrayStart = source.indexOf('[', stylesAt);
    if (stylesAt === -1 || stylesArrayStart === -1) {
        const error = new Error('NEXT Overlay igo-settings styles array is unavailable');
        error.code = 'FEATURE_SUPPORT_PATCH_ANCHOR_MISMATCH';
        throw error;
    }
    source = source.slice(0, stylesArrayStart + 1) + '"' + FPS_STYLES.replace('.overlay-fps-panel[_ngcontent-%COMP%]{', '.overlay-fps-panel[_ngcontent-%COMP%]{display:none!important;') + '",' + source.slice(stylesArrayStart + 1);

    const classStart = source.indexOf('let B=(()=>{class rn');
    const classEnd = source.indexOf('return rn})();var X=s(65706)', classStart);
    if (classStart === -1 || classEnd === -1) {
        const error = new Error('NEXT Overlay igo-settings class initialization boundary is unavailable');
        error.code = 'FEATURE_SUPPORT_PATCH_ANCHOR_MISMATCH';
        throw error;
    }
    const runtimeOffset = classEnd + 'return rn})();'.length;
    source = source.slice(0, runtimeOffset) + FPS_RUNTIME + source.slice(runtimeOffset);
    return source;
}


function patchNativeSystemSettings(source) {
    const selector = 'selectors:[["igo-system"]]';
    const selectorAt = source.indexOf(selector);
    const classStart = source.lastIndexOf('let tn=(()=>{class rn', selectorAt);
    const classEnd = source.indexOf('return rn})();', selectorAt);
    if (selectorAt === -1 || classStart === -1 || classEnd === -1) throw new Error('igo-system component boundary unavailable');
    const componentEnd = source.indexOf('var ', classEnd);
    const end = componentEnd === -1 ? source.length : componentEnd;
    let component = source.slice(classStart, end);
    if (!component.includes('decls:3,vars:2')) throw new Error('igo-system declaration counts unavailable');
    component = component.replace('decls:3,vars:2', 'decls:11,vars:10');
    const templateAt = component.indexOf(SYSTEM_TEMPLATE);
    if (templateAt === -1 || component.indexOf(SYSTEM_TEMPLATE, templateAt + SYSTEM_TEMPLATE.length) !== -1) throw new Error('igo-system template anchor mismatch');
    component = component.slice(0, templateAt) + FPS_TEMPLATE + component.slice(templateAt + SYSTEM_TEMPLATE.length);
    const constStart = component.indexOf('consts:[');
    const constEnd = component.indexOf('],template:function(Jt,Rt)', constStart);
    if (constStart === -1 || constEnd === -1) throw new Error('igo-system constants unavailable');
    const extra = ',["fxLayout","column",1,"overlay-fps-panel"],[1,"font-body1","font-color-primary","overlay-fps-title"],[1,"font-body2","font-color-secondary","overlay-fps-description"],["fxFlex","","valueEntry","true","formatTextAs","integer",1,"overlay-fps-slider",3,"valueChange","min","max","step","value","disabled"],[1,"font-body2","font-color-secondary","overlay-fps-status"]';
    component = component.slice(0, constEnd) + extra + component.slice(constEnd);
    const depsAt = component.indexOf('dependencies:[');
    const stylesAt = component.indexOf('styles:[', depsAt);
    const depsEnd = component.lastIndexOf(']', stylesAt);
    if (depsAt === -1 || stylesAt === -1 || depsEnd <= depsAt) throw new Error('igo-system dependencies unavailable');
    component = component.slice(0, depsEnd) + ',s(5428).t' + component.slice(depsEnd);
    const newStylesAt = component.indexOf('styles:[', depsAt);
    const styleArrayAt = component.indexOf('[', newStylesAt);
    if (newStylesAt === -1 || styleArrayAt === -1) throw new Error('igo-system styles unavailable');
    component = component.slice(0, styleArrayAt + 1) + '"' + FPS_STYLES + '",' + component.slice(styleArrayAt + 1);
    const runtime = FPS_RUNTIME.replace('var proto = B.prototype;', 'var proto = tn.prototype;');
    const localClassEnd = component.indexOf('return rn})();');
    if (localClassEnd === -1) throw new Error('igo-system runtime insertion point unavailable');
    const insertAt = localClassEnd + 'return rn})();'.length;
    component = component.slice(0, insertAt) + runtime + component.slice(insertAt);
    return source.slice(0, classStart) + component + source.slice(end);
}

function patchMainBundle(contents) {
    if (!Buffer.isBuffer(contents)) {
        throw new TypeError('NEXT Overlay main bundle must be supplied as a Buffer');
    }

    const digest = crypto.createHash('sha256').update(contents).digest('hex');
    if (digest !== EXPECTED_SHA256) {
        const error = new Error('Unsupported NEXT Overlay main bundle SHA-256: ' + digest);
        error.code = 'FEATURE_SUPPORT_BUNDLE_UNSUPPORTED';
        throw error;
    }

    let source = contents.toString('utf8');
    source = replaceOnce(source, ANCHOR, UNLOCKED, 'feature support flags');
    source = patchNativeOverlaySettings(source);
    source = patchNativeSystemSettings(source);

    return Buffer.from(source, 'utf8');
}

module.exports = {patchMainBundle: patchMainBundle};
