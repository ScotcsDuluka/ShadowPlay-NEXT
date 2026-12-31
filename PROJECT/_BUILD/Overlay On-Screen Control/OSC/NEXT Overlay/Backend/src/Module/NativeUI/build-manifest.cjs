
'use strict';

// Derive exact anchor edits from the user-confirmed native Angular FPS patch.
// The vendor bundle on disk is never modified; Rust applies these at serve time.
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');
const crypto = require('node:crypto');
const here = __dirname;
const vendor = path.join(here, '../../../../Frontend/osc/main.497d57969ef1c036.js');
const pageDir = path.join(here, '../../Base/Overlay-Base/Settings/Overlay Settings');
const refPath = path.join(pageDir, 'native-fps-reference.cjs');
const sha = bytes => crypto.createHash('sha256').update(bytes).digest('hex');
const expectedRef = '653e5d191a06c00ba28b1bad8d06aa23fffece03506ddbbb9df6d43dc9d35953';
const expectedVendor = '45cd035a32677a23232e94a016101bab981bd39064c0e0998af82f59b99f0c7c';
const input = fs.readFileSync(vendor);
const reference = fs.readFileSync(refPath);
if (sha(input) !== expectedVendor || sha(reference) !== expectedRef) {
    throw new Error('Unapproved vendor or confirmed reference SHA-256');
}
const edits = [];
function unique(input, anchor, replacement, label) {
    const i = input.indexOf(anchor);
    if (i < 0 || input.indexOf(anchor, i + anchor.length) !== -1) {
        throw new Error('Missing or ambiguous anchor: ' + label);
    }
    edits.push({label, anchor, replacement});
    return input.slice(0, i) + replacement + input.slice(i + anchor.length);
}
function insert(input, offset, extra, label) {
    if (!Number.isInteger(offset) || offset < 0 || offset > input.length) {
        throw new Error('Invalid offset: ' + label);
    }
    for (const size of [64, 128, 256, 512, 1024]) {
        const start = Math.max(0, offset - size);
        const end = Math.min(input.length, offset + size);
        const anchor = input.slice(start, end);
        const i = input.indexOf(anchor);
        if (i === start && input.indexOf(anchor, i + anchor.length) === -1) {
            return unique(input, anchor,
                input.slice(start, offset) + extra + input.slice(offset, end), label);
        }
    }
    throw new Error('No unique insertion anchor: ' + label);
}
function instrument(source, from, to) {
    const i = source.indexOf(from);
    if (i < 0 || source.indexOf(from, i + from.length) !== -1) {
        throw new Error('Reference instrumentation mismatch: ' + from);
    }
    return source.slice(0, i) + to + source.slice(i + from.length);
}
let executable = reference.toString('utf8');
executable = instrument(executable,
    "return source.slice(0, first) + replacement + source.slice(first + anchor.length);",
    "return __recordReplacement(source, anchor, replacement, label);");
executable = instrument(executable,
    "source = source.slice(0, constEnd) + extraConstants + source.slice(constEnd);",
    "source = __recordInsertion(source, constEnd, extraConstants, 'native settings consts');");
executable = instrument(executable,
    "source = source.slice(0, depsEnd) + ',s(5428).t' + source.slice(depsEnd);",
    "source = __recordInsertion(source, depsEnd, ',s(5428).t', 'native settings Angular dependency');");
executable = instrument(executable,
    "source = source.slice(0, stylesArrayStart + 1) + '\"' + FPS_STYLES + '\",' + source.slice(stylesArrayStart + 1);",
    "source = __recordInsertion(source, stylesArrayStart + 1, '\"' + FPS_STYLES + '\",', 'native settings styles');");
executable = instrument(executable,
    "source = source.slice(0, runtimeOffset) + FPS_RUNTIME + source.slice(runtimeOffset);",
    "source = __recordInsertion(source, runtimeOffset, FPS_RUNTIME, 'native FPS runtime');");
const sandbox = {require, Buffer, module: {exports:{}}, __recordReplacement: unique, __recordInsertion: insert};
vm.runInNewContext(executable, sandbox, {filename: 'native-fps-reference.instrumented.cjs'});
const exact = sandbox.module.exports.patchMainBundle(input);
const untouchedReference = require(refPath).patchMainBundle(input);
if (!exact.equals(untouchedReference)) throw new Error('Instrumented FPS output must exactly equal confirmed patch');
let output = exact.toString('utf8');
const referenceEditCount = edits.length;
const playground = '(window.__CRIMSON_CONFIG__?.nativeUiPlayground===!0)';
const preview = '(window.__CRIMSON_CONFIG__?.nativeUiPreview===!0&&!window.__CRIMSON_CONFIG__?.nativeUiPlayground)';
const local = obj => '(' + preview + '&&!' + obj + '.isGfn)';
const localGameFilter = obj => '(('+preview+'||'+playground+')&&!'+obj+'.isGfn)';
const localSettings = '(' + preview + '&&"GFN"!==this.igoConfig.branding)';
const add = (label, anchor, replacement) => { output = unique(output, anchor, replacement, label); };
require(path.join(pageDir,'native-overlay-settings-page.cjs'))(add, edits.slice(0,referenceEditCount), reference.toString('utf8'), input.toString('utf8'));
require('../../Base/Overlay-Base/Settings/Keyboard Shortcuts/native-keyboard-shortcuts.cjs')(add);
require('../../Base/Overlay-Base/Settings/Keyboard Shortcuts/native-shortcuts-prefetch.cjs')(add);
require('../../Base/Overlay-Base/Settings/Notifications/native-obs-settings-page.cjs')(add,input.toString('utf8'));
require('../../Base/Overlay-Base/Settings/Notifications/Customize Notifier/native-customize-notifier-page.cjs')(add,input.toString('utf8'));
require('../../Base/Overlay-Base/!Notifier/native-notifier.cjs')(add);
require('../../Base/Overlay-Base/Settings/Theme/native-theme.cjs')(add);
require('../../Base/Overlay-Base/Game Profiles/native-game-profiles-page.cjs')(add,input.toString('utf8'));
require('./native-plugins-page.cjs')(add);
// The real capture clock survives a delayed event or Helper restart; native animation is unchanged.
add("manual capture timer uses authoritative start timestamp","this.oscNotificationService.show(V.Ed.RecordStarted),this.$mrState.next(!0),this._mrStartTime=Date.now()","this.oscNotificationService.show(V.Ed.RecordStarted),this.$mrState.next(!0),this._mrStartTime=((now)=>{if(W.nativeState!==\"Recording\"||typeof W.jobId!==\"string\"||typeof W.sessionId!==\"string\")return now;const start=typeof W.startedAt===\"string\"?Date.parse(W.startedAt):NaN;return Number.isFinite(start)&&start<=now?start:Number.isSafeInteger(W.elapsedMs)&&W.elapsedMs>=0&&W.elapsedMs<=now?now-W.elapsedMs:now})(Date.now())");
require('./native-storage-page.cjs')(add);
require('./native-gallery-contract.cjs')(add);
require('./native-flex-layout-optimization.cjs')(add);

// The native default is already off, but it restores a previously visible HUD
// from persisted PerfMon data at startup. Keep the menu/provider available;
// only suppress that initial restore in local DEV, so explicit toggles still work.
 // The native 500ms throttle discards legitimate distinct Alt+R presses.
 // The SPHelper already suppresses key-repeat and the event stream deduplicates
 // event IDs. Only Statistics toggle must preserve each delivered intent.
 add('native Statistics hotkey consumes each discrete press',
     'registerHotkey(Z,Se){this.hotkeyService.listen(Z).pipe((0,a.c)(this.throttleDuration)).subscribe(()=>{Se()})}',
     'registerHotkey(Z,Se){if(window.__nextStatsUi&&Z===U.g8.PMOCOverlay){this.__nextPerfHotkeyHandler=Se;return}this.hotkeyService.listen(Z).pipe((0,a.c)(this.throttleDuration)).subscribe(()=>{Se()})}__nextArmPerfHotkey(){if(!window.__nextStatsUi||!this.__nextPerfHotkeyHandler||this.__nextPerfHotkeySub&&!this.__nextPerfHotkeySub.closed)return;this.__nextPerfHotkeySub=this.hotkeyService.listen(U.g8.PMOCOverlay).subscribe(()=>{if(!this.perfmonData)return;try{this.__nextPerfHotkeyHandler()}catch(e){this.logger.error("NEXT Statistics hotkey",e)}})}');
add('Statistics HUD restores saved visibility; defaults OFF',
    'this.perfmonData.isPerfOverlayVisible&&(this.perfmonData.isPerfOverlayVisible=!1,this.togglePerfOverlay(!0,!1)),setTimeout',
    '(window.__nextStatsUi?(this.isPerfOverlayEnabled=!1,this.perfmonData.isPerfOverlayVisible=window.__nextStatsUi.restoreVisible(),this.perfmonData.isPerfOverlayVisible?(this.perfmonData.isPerfOverlayVisible=!1,this.togglePerfOverlay(!0,!1)):this.perfOverlayVisibilityChanged$.next(!1)):this.perfmonData.isPerfOverlayVisible&&(this.perfmonData.isPerfOverlayVisible=!1,this.togglePerfOverlay(!0,!1))),this.__nextArmPerfHotkey(),setTimeout');
add('Statistics saved visibility used before startup consumers',
    'this.perfmonData=Z,this.perfmonData.isLogging=!1,this.perfmonData.version',
    'this.perfmonData=window.__nextStatsUi?{...Z,isPerfOverlayVisible:window.__nextStatsUi.savedVisible()}:Z,window.__nextStatsUi&&(this.isPerfOverlayEnabled=!1),this.perfmonData.isLogging=!1,this.perfmonData.version');
add('Statistics persists actual HUD visibility',
    'savePersistedData(Z=null){this.dBStore.setItem(this.PerfMonStorageKeyName,Z=Z||this.perfmonData).subscribe',
    'savePersistedData(Z=null){Z=Z||this.perfmonData;window.__nextStatsUi?.saveVisible(Z.isPerfOverlayVisible);this.dBStore.setItem(this.PerfMonStorageKeyName,Z).subscribe');
// The reference enabled the GFN-only internal Statistics service. On GFE this
// service has no logger, crashes during selective initialization, and prevents
// the native PerfMon service from initializing. Keep the original capability.
add('restore local GFE native service capability', 'gfnMicrophone:!1,statistics:!0,gamepadOrientedMode:!1', 'gfnMicrophone:!1,statistics:!1,gamepadOrientedMode:!1');

// Reveal local menu and settings sections without turning capability probes into successes.
// The real ShareServer/GetInitData and feature providers remain untouched.
add('local main menu gallery and capture visibility',
    'f.Y8G("ngIf",gn.isGalleryEnabled),f.R7$(),f.Y8G("ngIf",gn.isShadowPlayEnabled)',
    'f.Y8G("ngIf",gn.isGalleryEnabled||'+local('gn')+'),f.R7$(),f.Y8G("ngIf",gn.isShadowPlayEnabled||'+local('gn')+')');
add('local main menu webcam visibility',
    'f.Y8G("ngIf",gn.isWebcamEnabled&&gn.showWebcamControls)',
    'f.Y8G("ngIf",gn.isGfn&&gn.isWebcamEnabled&&gn.showWebcamControls)');
add('local main menu performance visibility',
    'f.Y8G("ngIf",gn.isPerformanceAvailable)',
    'f.Y8G("ngIf",gn.isPerformanceAvailable||'+local('gn')+')');
add('local photo highlights and game filter visibility',
    'f.Y8G("ngIf",Pt.photoMode),f.R7$(),f.Y8G("ngIf",Pt.isNgxAvailable),f.R7$(),f.Y8G("ngIf",Pt.isGalleryEnabled&&!Pt.isGfn),f.R7$(),f.Y8G("ngIf",Pt.gameFilter)',
    'f.Y8G("ngIf",Pt.photoMode||'+local('Pt')+'),f.R7$(),f.Y8G("ngIf",Pt.isNgxAvailable||('+playground+'&&!Pt.isGfn)),f.R7$(),f.Y8G("ngIf",(Pt.isGalleryEnabled||'+local('Pt')+'||'+playground+')&&!Pt.isGfn),f.R7$(),f.Y8G("ngIf",Pt.gameFilter||'+localGameFilter('Pt')+')');
add('native settings capture and gallery navigation visibility',
    'this.shadowPlayEnable=this.featureSupportService.isShadowPlayEnabled(),this.galleryEnabled=this.featureSupportService.isGalleryEnabled()',
    'this.shadowPlayEnable=this.featureSupportService.isShadowPlayEnabled()||'+localSettings+',this.galleryEnabled=this.featureSupportService.isGalleryEnabled()||'+localSettings);

// // Open the genuine local Angular entry routes; unsupported actions remain nonfunctional.
const navigate = (route, key, params='') => 'this.navigationService.navigate(["../'+route+'"'+params+'],{relativeTo:this.route.parent,skipLocationChange:!0},M.jby.'+key+')';
const previewEntry = (anchor, route, key, extra='') => add('local preview entry '+route, anchor, anchor+'if('+local('this')+'){'+extra+'return '+navigate(route,key)+';}');
const menu = (label, anchor, replacement) => add(label, anchor, replacement);
menu('open capture settings rather than disable record',
    'f.Y8G("urlIcon",Pt.isRecording?"stop":"play_arrow")("subTitle",Pt.mrHotkeyText)("subTitleArg",f.eq3(6,le,Pt.mrHotkey))("mainMenuUse",!0)("subText",Pt.mrTime)("disabled",Pt.recordSpecialCase.RECORD_SPECIAL_CASE_NONE!==Pt.disableRecordSpecialCase)',
    'f.Y8G("urlIcon",'+local('Pt')+'?"settings":Pt.isRecording?"stop":"play_arrow")("subTitle",'+local('Pt')+'?"settings.VideoCapture":Pt.mrHotkeyText)("subTitleArg",f.eq3(6,le,Pt.mrHotkey))("mainMenuUse",!0)("subText",'+local('Pt')+'?"":Pt.mrTime)("disabled",!'+local('Pt')+'&&Pt.recordSpecialCase.RECORD_SPECIAL_CASE_NONE!==Pt.disableRecordSpecialCase)');
menu('open instant replay panel',
    'f.Y8G("subTitle",Pt.irHotkeyText)("subTitleArg",f.sMw(5,Pe,Pt.irHotkey,Pt.irMin,Pt.irSec))("secondButton",Pt.isSaveEnabled)("chevron",!0)("disabled",Pt.recordSpecialCase.RECORD_SPECIAL_CASE_NONE!==Pt.disableRecordSpecialCase)',
    'f.Y8G("subTitle",'+local('Pt')+'?"mainMenu.VideoCaptureShortcut":Pt.irHotkeyText)("subTitleArg",f.sMw(5,Pe,Pt.irHotkey,Pt.irMin,Pt.irSec))("secondButton",!'+local('Pt')+'&&Pt.isSaveEnabled)("chevron",!0)("disabled",!'+local('Pt')+'&&Pt.recordSpecialCase.RECORD_SPECIAL_CASE_NONE!==Pt.disableRecordSpecialCase)');
menu('open screenshot settings rather than disable screenshot',
    'f.Y8G("subTitle",Pt.screenShotSubTitle)("subTitleArg",f.eq3(18,le,Pt.screenshotHotkey))("subtitleVisible",!Pt.isGamepadOrientedMode)("urlIcon",Pt.screenShotUrlIcon)("mainMenuUse",Pt.screenShotMainMenuUse)("disabled",Pt.recordSpecialCase.RECORD_SPECIAL_CASE_PLAYTEST===Pt.disableRecordSpecialCase)',
    'f.Y8G("subTitle",'+local('Pt')+'?"settings.KeyboardShortcuts":Pt.screenShotSubTitle)("subTitleArg",f.eq3(18,le,Pt.screenshotHotkey))("subtitleVisible",!Pt.isGamepadOrientedMode)("urlIcon",Pt.screenShotUrlIcon)("mainMenuUse",Pt.screenShotMainMenuUse)("disabled",!'+local('Pt')+'&&Pt.recordSpecialCase.RECORD_SPECIAL_CASE_PLAYTEST===Pt.disableRecordSpecialCase)');
menu('open native photo mode', '("disabled",Pt.photoModeDisabled)}}function xe', '("disabled",!'+local('Pt')+'&&Pt.photoModeDisabled)}}function xe');
menu('open native game filter', 'f.Y8G("chevron",!0)("subTitle",Pt.getGameFilterSubTitle().subTitle)("subTitleArg",Pt.getGameFilterSubTitle().args)("subtitleVisible",!(Pt.isGamepadOrientedMode&&"None"!==Pt.gfStyleToggleHotkey))("disabled",Pt.gameFilterDisabled)',
    'f.Y8G("chevron",!0)("subTitle",'+localGameFilter('Pt')+'?"nvcamera.NotCurrentlyAvailable":Pt.getGameFilterSubTitle().subTitle)("subTitleArg",'+localGameFilter('Pt')+'?{}:Pt.getGameFilterSubTitle().args)("subtitleVisible",!(Pt.isGamepadOrientedMode&&"None"!==Pt.gfStyleToggleHotkey))("disabled",!'+localGameFilter('Pt')+'&&Pt.gameFilterDisabled)');
menu('local gallery entry stays navigable', 'f.Y8G("chevron",!Pt.lowDiskSpace)("disabled",Pt.lowDiskSpace)', 'f.Y8G("chevron",'+local('Pt')+'||!Pt.lowDiskSpace)("disabled",!'+local('Pt')+'&&Pt.lowDiskSpace)');
// Restore the genuine native Highlights row in actual DEV, but do not
// claim the missing highlights provider is operating. This also keeps
// provider-dependent controls from triggering unsupported service calls.
menu('DEV native Highlights visible with unavailable status',
    'f.Y8G("chevron",!0)("subTitle",Pt.hlL0Text)("subtitleVisible",!0)("disabled",!1)',
    'f.Y8G("chevron",!0)("subTitle",'+playground+'?"mainMenu.NotAvailable":Pt.hlL0Text)("subtitleVisible",!0)("disabled",!1)');
// Both controls use vendor rotary components. In preview selection opens settings, never changes device state.
menu('show native webcam selector', 'f.Y8G("subTitle",Pt.camHotkeyText)("subTitleArg",f.eq3(4,le,Pt.camHotkeyArg))("subtitleVisible",!(Pt.isGamepadOrientedMode&&Pt.camHotkeyArg.length>0)),f.R7$(),f.Y8G("ngIf",Pt.showWebcamRotary)',
    'f.Y8G("subTitle",'+playground+'&&!Pt.isWebcamEnabled?"mainMenu.NotAvailable":'+local('Pt')+'?"settings.HeadsUpDisplay":Pt.camHotkeyText)("subTitleArg",f.eq3(4,le,Pt.camHotkeyArg))("subtitleVisible",!(Pt.isGamepadOrientedMode&&Pt.camHotkeyArg.length>0)),f.R7$(),f.Y8G("ngIf",(Pt.showWebcamRotary||'+local('Pt')+')&&(!'+playground+'||Pt.isWebcamEnabled))');
menu('show native microphone selector', 'f.Y8G("ngIf",!Pt.isGfnMicEnabled&&!Pt.showMicRotary),f.R7$(2),f.Y8G("ngIf",!Pt.isGfnMicEnabled&&Pt.showMicRotary)',
    'f.Y8G("ngIf",!Pt.isGfnMicEnabled&&!Pt.showMicRotary&&!'+local('Pt')+'),f.R7$(2),f.Y8G("ngIf",!Pt.isGfnMicEnabled&&(Pt.showMicRotary||'+local('Pt')+'))');
menu('microphone selector links to audio settings', 'f.Y8G("input",Pt.micRotaryOptions)("initialState",Pt.micRotaryInit)("subTitle",Pt.micHotkeyText)', 'f.Y8G("input",Pt.micRotaryOptions)("initialState",'+local('Pt')+'?0:Pt.micRotaryInit)("subTitle",'+local('Pt')+'?"audio.Audio":Pt.micHotkeyText)');
menu('webcam selector starts off without provider', 'f.Y8G("input",Pt.webcamRotaryOptions)("initialState",Pt.webcamRotaryInit)', 'f.Y8G("input",Pt.webcamRotaryOptions)("initialState",'+local('Pt')+'?0:Pt.webcamRotaryInit)');
menu('show highlights settings locally', 'i.Y8G("ngIf",Rt.galleryEnabled&&Rt.isGfn)', 'i.Y8G("ngIf",Rt.galleryEnabled&&Rt.isGfn||'+local('Rt')+'||('+playground+'&&!Rt.isGfn))');
menu('show capture and gallery HUD settings', 'this.galleryEnabled=this.featureSupportService.isGalleryEnabled(),this.shadowPlayEnabled=this.featureSupportService.isShadowPlayEnabled(),this.micEnabled=this.featureSupportService.isMicrophoneEnabled()', 'this.galleryEnabled=this.featureSupportService.isGalleryEnabled()||'+localSettings+',this.shadowPlayEnabled=this.featureSupportService.isShadowPlayEnabled()||'+localSettings+',this.micEnabled=this.featureSupportService.isMicrophoneEnabled()');
previewEntry('onClickManualRecord(){','settings/video','videoCapture','this.shadowPlayService.videoCaptureReturnLocation="../main-menu";');
previewEntry('onScreenshotClicked(){','settings/shortcuts','shortcuts');
previewEntry('onRotaryMic(Pt){','settings/audio','audioCapture');
previewEntry('onToggleMicSwitch(Pt){','settings/audio','audioCapture');
previewEntry('onChangeWebcam(Pt){','settings/hud','headsup');
// Keep the native nvcamera route's built-in no-session screen; never start a fake session.
for(const [method,route,params] of [['onPhotoModeClicked(){','nvcamera/photo-mode',', {showError:"true",errorType:"Supported game required",isAIUpresEnabled:!1}'],['onGamesFilterClicked(){','nvcamera/game-filters',', {showError:"true",errorType:"Supported game required",nvCameraSessionExists:!1,nextUiOnly:"true"}']]){
    add('open native no-session '+route,method,method+'if('+(route==='nvcamera/game-filters'?localGameFilter('this'):local('this'))+'){this.nvcameraService.sourceTrigger=M.onG.Ui;return '+navigate(route,'mainMenu',params)+';}');
}
// Guard the no-session Game Filter path before it tries to start PPE/NvCamera even in preview.
menu('game filter no-provider panel uses static empty slots', 'this.nvCameraSessionExists=this.route.snapshot.params.nvCameraSessionExists,this.isPPEEnabled=this.ppeService.isPpeFeaturesEnabled', 'this.nvCameraSessionExists=this.route.snapshot.params.nvCameraSessionExists,this.isPPEEnabled=!'+localSettings+'&&this.ppeService.isPpeFeaturesEnabled');
// Use the genuine native Game Filter page and its native no-game placeholders,
// but skip provider initialization, preview requests, and exit-side filter writes
// when arriving from the explicitly local UI-only menu entry.
const gameFilterUiOnly='this.route.snapshot.params.nextUiOnly==="true"&&'+ '('+preview+'||'+playground+')&&"GFN"!==this.igoConfig.branding';
const gameFilterInit='ngOnInit(){return this.logger.info("Game filter INIT")';
add('game filter UI-only route skips provider initialization',gameFilterInit,
    'ngOnInit(){if('+gameFilterUiOnly+'){this.nextUiOnly=!0;this.showError=!0;this.errorMsg="notification.WarningGameRequired";this.nvCameraSessionExists=!1;this.isGFNClient=!1;this.isAppStartedReceived=!1;this.isPPEEnabled=!1;this.isPpeSupportedGame=!1;this.isPpeFiltersVisible=!1;this.isNvCameraReady=!1;this.restartGame=!1;this.disabledDueToGlobalToggle=!0;this.emptySlots=new i.naB;this.slots=this.emptySlots.modsSlotsInfo.slots;this.navigationService.escapeEvent().pipe((0,_.Q)(this.destroy$)).subscribe(()=>this.onBackClicked());return;}return this.logger.info("Game filter INIT")');
add('game filter UI-only route cleanup skips provider operations',
    'ngOnDestroy(){this.logger.info("Game filter destroying");',
    'ngOnDestroy(){if(this.nextUiOnly){this.destroy$.next(!0);this.destroy$.unsubscribe();return;}this.logger.info("Game filter destroying");');
add('game filter UI-only passes to actual filter section',
    'r.DNE(10,Yn,1,0,"nv-divider",4)(11,Ci,8,13,"div",5)(12,ln,1,0,"nv-divider",4)(13,bi,2,3,"div",6)',
    'r.DNE(10,Yn,1,0,"nv-divider",4)(11,Ci,8,13,"div",5)(12,ln,1,0,"nv-divider",4)(13,bi,2,4,"div",6)');
add('game filter UI-only binds before filter stack refresh',
    'r.Y8G("setUseCase",!1)("currentSlotIndex",Ut.activeSlotIndex)("filterStack",Ut.getFilterStack())',
    'r.Y8G("nextUiOnly",!!Ut.nextUiOnly)("setUseCase",!1)("currentSlotIndex",Ut.activeSlotIndex)("filterStack",Ut.getFilterStack())');
add('native Game Filter section binding metadata',
    '[3,"setUseCase","currentSlotIndex","filterStack"]],template:function(qn,Wn){1&qn&&(r.j41(0,"div",0),r.bIt("keydown"',
    '[3,"nextUiOnly","setUseCase","currentSlotIndex","filterStack"]],template:function(qn,Wn){1&qn&&(r.j41(0,"div",0),r.bIt("keydown"');
add('native filter section UI-only input',
    'inputs:{filterStack:"filterStack",currentSlotIndex:"currentSlotIndex",setUseCase:"setUseCase"}',
    'inputs:{nextUiOnly:"nextUiOnly",filterStack:"filterStack",currentSlotIndex:"currentSlotIndex",setUseCase:"setUseCase"}');
add('native filter section no provider initialization for UI-only',
    'ngOnInit(){this.isNewFilterUI=!this.igoConfig.GFNCefClient,this.isPpeFiltersVisible=',
    'ngOnInit(){if(this.nextUiOnly){this.isNewFilterUI=!0;this.isAppStartedReceived=!1;this.isPpeSupportedGame=!1;this.isPpeFiltersVisible=!1;this.nvCameraReady=!1;this.disabledDueToGlobalToggle=!0;this.filterListRender=[];return;}this.isNewFilterUI=!this.igoConfig.GFNCefClient,this.isPpeFiltersVisible=');
add('native filter section no provider list refresh for UI-only',
    'refreshFilterList(Ut){this.multiFilterInstanceAvailable||',
    'refreshFilterList(Ut){if(this.nextUiOnly){this.filterListRender=[];return;}this.multiFilterInstanceAvailable||');
add('native filter section UI-only cleanup skips provider settings writes',
    'ngOnDestroy(){this.logger.info("ngOnDestroy"),this.ppeService.isPpeFeaturesEnabled&&',
    'ngOnDestroy(){if(this.nextUiOnly){this.destroy$.next(!0);this.destroy$.unsubscribe();return;}this.logger.info("ngOnDestroy"),this.ppeService.isPpeFeaturesEnabled&&');
add('native UI-only unavailable notice',
    'r.i5U(4,4,"nvcamera.AvailableFilters",r.eq3(7,Ze,Ut.filterListRender.length))',
    'r.i5U(4,4,Ut.nextUiOnly?"notification.WarningGameRequired":"nvcamera.AvailableFilters",r.eq3(7,Ze,Ut.filterListRender.length))');
require('./native-panel-intent.cjs')(add);
require('./native-local-unavailable-pages.cjs')(add,playground);
// Main menu is absolutely positioned within the height-limited native sidebar.
// Its content used to overflow a clipped parent; let this host own native scrolling.
add('native main menu vertical scroll with fixed app bar',
    '[_nghost-%COMP%]{flex:1;position:absolute;width:100%;height:100%;box-sizing:border-box}.gallery-container[_ngcontent-%COMP%]',
    '[_nghost-%COMP%]{flex:1;position:absolute;width:100%;height:100%;box-sizing:border-box;overflow-y:auto;overflow-x:hidden;overscroll-behavior-y:contain}[_nghost-%COMP%]>div[_ngcontent-%COMP%]:first-child{min-width:0;align-self:flex-start;height:max-content!important;min-height:100%!important}[_nghost-%COMP%]>div[_ngcontent-%COMP%]:first-child>div[fxflex]{flex:0 0 auto!important;max-height:none!important}[_nghost-%COMP%]>div[_ngcontent-%COMP%]:first-child>nv-divider[_ngcontent-%COMP%]{margin-top:auto!important}.gallery-container[_ngcontent-%COMP%]');
require('./native-sdk-statistics.cjs').main(add,output);
require('./native-video-cursor.cjs')(add);
require('./native-audio-settings.cjs')(add);
require('./native-screenshot-mode.cjs')(add,output);
// Ensure both the generated and the Rust-applied bytes are deterministic.
// The native Instant Replay page is a lazy chunk; pin and transform only its actual unsupported toggle.
const replayFile = '832.bd2a3a59d362eb64.js';
const replayRaw = fs.readFileSync(path.join(path.dirname(vendor), replayFile));
const replayHash = '80ca9664a59174326e910268d50476d649374e0fba438e2fc02f01fffd1b8fb5';
if (sha(replayRaw) !== replayHash) throw new Error('Unapproved replay chunk SHA-256');
let replayOutput = replayRaw.toString('utf8');
const replayEdits = [];
const replayLocal = '('+preview+'&&"GFN"!==this.igoConfig.branding)';
function replayEdit(label, anchor, replacement) {
    const i = replayOutput.indexOf(anchor);
    if (i < 0 || replayOutput.indexOf(anchor,i+anchor.length) !== -1) throw new Error('Missing or ambiguous replay anchor: '+label);
    replayEdits.push({label,anchor,replacement});
    replayOutput = replayOutput.slice(0,i)+replacement+replayOutput.slice(i+anchor.length);
}
replayEdit('native replay preview initially off', 'this.irEnabled=!0,this.gfeMode=!0,this.irRunning=!1,this.irStatusString=""', 'this.irEnabled=!'+replayLocal+',this.gfeMode=!0,this.irRunning=!1,this.irStatusString='+replayLocal+'?"mainMenu.NotAvailable":""');
replayEdit('keep native navigation, do not query a nonexistent replay provider', 'this.navigationService.escapeEvent().pipe((0,g.Q)(this.destroy$)).subscribe(()=>{this.onBackClicked()}),(0,y.p)([this.shadowPlayService.getInstantReplayEnableStatus()', 'this.navigationService.escapeEvent().pipe((0,g.Q)(this.destroy$)).subscribe(()=>{this.onBackClicked()});if('+replayLocal+')return;(0,y.p)([this.shadowPlayService.getInstantReplayEnableStatus()');
replayEdit('native replay action disabled only within the panel', 't.Y8G("disabled",i.recordSpecialCase.RECORD_SPECIAL_CASE_NONE!==i.disableRecordSpecialCase)', 't.Y8G("disabled",('+preview+'&&"GFN"!==i.igoConfig.branding)||i.recordSpecialCase.RECORD_SPECIAL_CASE_NONE!==i.disableRecordSpecialCase)');
replayEdit('guard direct toggle against fake recording', 'irToggleEvent(o){', 'irToggleEvent(o){if('+replayLocal+')return;');
new vm.Script(replayOutput,{filename:replayFile});
const replayManifest = {vendorFile:replayFile,inputSha256:replayHash,outputSha256:sha(Buffer.from(replayOutput)),edits:replayEdits};
const manifest = {
    vendorFile: path.basename(vendor),
    inputSha256: expectedVendor,
    referenceSha256: expectedRef,
    nativeFpsOutputSha256: sha(exact),
    referenceEditCount,
    outputSha256: sha(Buffer.from(output, 'utf8')),
    edits,
    additionalBundles: [replayManifest,...require("./native-deep-ui-chunks.cjs")({fs,path,vm,sha,inputDir:path.dirname(vendor)})],
};
for (const arg of process.argv.slice(2)) {
    if (arg === '--write') fs.writeFileSync(path.join(here, 'native-overlay-edits.json'), JSON.stringify(manifest, null, 2)+'\n');
    else if (arg.startsWith('--output=')) fs.writeFileSync(arg.slice('--output='.length), output);
    else if (arg === '--check') {
        const prior = JSON.parse(fs.readFileSync(path.join(here, 'native-overlay-edits.json'), 'utf8'));
        if (JSON.stringify(prior) !== JSON.stringify(manifest)) throw new Error('Native overlay manifest drift');
    }
    else throw new Error('Unknown argument: ' + arg);
}
console.log('Native Angular FPS exact reference verified: ' + manifest.referenceEditCount + ' edits; full UI patch: '+edits.length+' edits; transformed SHA-256 '+manifest.outputSha256);





