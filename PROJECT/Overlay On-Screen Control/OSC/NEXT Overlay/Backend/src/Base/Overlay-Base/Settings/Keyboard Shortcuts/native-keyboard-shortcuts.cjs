'use strict';
// Build-time patch of the actual native Angular keyboard editor. Reuses its
// existing item, text binding, selected class, event emitters and snackbars.
module.exports=function(add){
    const local='this.featureSupportService.isGFEMode()';
    // Inject the same native HotkeyHelper used by the parent Settings page.
    add('keyboard native helper injection',
        'constructor(Te,Jt){this.loggingService=Te,this.featureSupportService=Jt,this.dimmed=!1,this.selected=!1,this.id=void 0,this.shortcutData=new i.bkB',
        'constructor(Te,Jt,helper){this.loggingService=Te,this.featureSupportService=Jt,this.nextKeyHelper=helper,this.dimmed=!1,this.selected=!1,this.id=void 0,this.shortcutData=new i.bkB');
    add('keyboard native helper factory',
        'this.\\u0275fac=function(Jt){return new(Jt||rn)(i.rXU(v.J6),i.rXU(f.Rvq))}}static{this.\\u0275cmp=i.VBU({type:rn,selectors:[["nv-shortcut"]]',
        'this.\\u0275fac=function(Jt){return new(Jt||rn)(i.rXU(v.J6),i.rXU(f.Rvq),i.rXU(v.Ho))}}static{this.\\u0275cmp=i.VBU({type:rn,selectors:[["nv-shortcut"]]');
    const select='selectShortcut(){this.logger.info("Select shortcut: ",this.scString),this.comboKeyHelper.resetCurrentKeyCombo()}';
    const nextMethods='nextKeyText(keys){return keys.length?this.nextKeyHelper.shortcutToString(keys).split("+").join(" + "):"Press any key"}' +
        'nextKeyCode(e){let k=e.keyCode||e.which||0;if(k===160||k===161)return 16;if(k===162||k===163)return 17;if(k===164||k===165)return 18;if(k===92)return 91;return k}' +
        'nextModifier(k){return k===16||k===17||k===18||k===91}' +
        'nextCancel(){if(this.selected){this.scString=this.nextOriginal;this.selected=!1}this.nextHeld=new Map;this.nextOrder=[]}' +
        'nextBegin(){if(this.selected)return;this.nextOriginal=this.scString;this.selected=!0;this.nextHeld=new Map;this.nextOrder=[];this.scString="Press any key"}' +
        'nextDown(e){if(!this.selected){if(e.key==="Enter"||e.key===" "){e.preventDefault();e.stopPropagation();this.nextBegin()}return}const k=this.nextKeyCode(e);if(k===27){this.nextCancel();return}e.preventDefault();e.stopPropagation();if(e.repeat||!k)return;const side=e.code||String(k);if(this.nextModifier(k)){if(!this.nextHeld.has(side)){this.nextHeld.set(side,k);if(!this.nextOrder.includes(k))this.nextOrder.push(k);this.scString=this.nextKeyText(this.nextOrder)}return}const keys=[...this.nextOrder,k];this.selected=!1;this.nextHeld.clear();this.nextOrder=[];this.scString=keys.length===1&&[8,32,46].includes(k)?this.nextOriginal:this.nextKeyText(keys);this.shortcutData.emit(keys)}' +
        'nextUp(e){if(!this.selected)return;const k=this.nextKeyCode(e);if(!this.nextModifier(k))return;e.preventDefault();e.stopPropagation();this.nextHeld.delete(e.code||String(k));if(![...this.nextHeld.values()].includes(k))this.nextOrder=this.nextOrder.filter(x=>x!==k);this.scString=this.nextKeyText(this.nextOrder)}';
    add('keyboard native live editor methods',select,nextMethods+select.replace('selectShortcut(){','selectShortcut(){if('+local+'){this.nextBegin();return;}'));
    add('keyboard commits on keydown, preserves original non-local path','processKeyDownEvent(Te){this.comboKeyHelper.setDown(),', 'processKeyDownEvent(Te){if('+local+'){this.nextDown(Te);return;}this.comboKeyHelper.setDown(),');
    add('keyboard keyup updates live modifier preview only','processKeyUpEvent(Te){this.comboKeyHelper.isMetaKey(Te)', 'processKeyUpEvent(Te){if('+local+'){this.nextUp(Te);return;}this.comboKeyHelper.isMetaKey(Te)');
    add('keyboard row blur cancels only uncommitted preview',
        '["tabindex","0",1,"shortcut-box","shortcut-hover",3,"click","keydown","keyup","ngClass"]',
        '["tabindex","0",1,"shortcut-box","shortcut-hover",3,"click","keydown","keyup","focusout","ngClass"]');
    add('keyboard row blur native binding',
        '("keyup",function(Ur){return i.eBV(ei),i.Njj(Rt.processKeyUpEvent(Ur))}),i.j41(6,"div",6,0)',
        '("keyup",function(Ur){return i.eBV(ei),i.Njj(Rt.processKeyUpEvent(Ur))})("focusout",function(){return i.eBV(ei),i.Njj(Rt.featureSupportService.isGFEMode()&&Rt.nextCancel())}),i.j41(6,"div",6,0)');
    add('keyboard entire page retains monitoring pause','itemToggled(){this.blocking=!this.blocking,this.logger.info(this.blocking?"Item Clicked - Block":"Item Unclicked - Unblock"),this.hotkeyService.blockAllHotkeys(this.blocking)',
        'itemToggled(){if('+local+'){this.blocking=!this.blocking;return;}this.blocking=!this.blocking,this.logger.info(this.blocking?"Item Clicked - Block":"Item Unclicked - Unblock"),this.hotkeyService.blockAllHotkeys(this.blocking)');
    // The native component is a 120px box around a 96px viewport. Spaced
    // ordered chords can wrap before the native width measurement detects overflow.
    // Keep the actual native input and text, only adjust the Shortcuts page geometry.
    const box='igo-shortcuts nv-shortcut[_nghost-%COMP%]   ';
    const nested=box+'.shortcut-box-nested[_ngcontent-%COMP%]';
    const span=box+'.shortcut-span[_ngcontent-%COMP%]';
    const nativeTail='.shortcut-keys-color[_ngcontent-%COMP%]{color:var(--nv-shortcut-box-keys-text-color)}';
    const fit=box+'.shortcut-box[_ngcontent-%COMP%]{width:184px;display:flex;align-items:center}' +
        nested+'{margin-top:0;width:160px;height:24px;align-items:center}' +
        span+'{white-space:nowrap;flex:0 0 auto;max-width:none}' +
        box+'.shortcut-scroll[_ngcontent-%COMP%]   span[_ngcontent-%COMP%]{position:static;white-space:nowrap;transform:translate(0);transition:1s}' +
        box+'.shortcut-scroll[_ngcontent-%COMP%]:hover   span[_ngcontent-%COMP%]{transform:translate(calc(160px - 100%))}';
    add('keyboard native one-line row geometry',nativeTail,nativeTail+fit);
    // Native helper itself preserves order. Render spacing on this page only.
    add('keyboard saved row text preserves native order','(Te.key=Jt,Te.disabled=!1))})})}isGAssistInstalled()', '(Te.key='+local+'?Jt.split("+").join(" + "):Jt,Te.disabled=!1))})})}isGAssistInstalled()');
    // Backend is the single validator. Do not use native unordered duplicate/identity
    // pre-check for GFE, otherwise an order-only edit is incorrectly discarded.
    add('keyboard local ordered commit uses real backend validation','onShortcutChanged(Te,Jt){if(!Te.length||this.hotkeyService.checkIdenticalEntry', 'onShortcutChanged(Te,Jt){if('+local+'){if(!Te.length)return;const row=this.hotkeys[Jt],reset=this.isResetKey(Te);if(reset&&row.protect)return;const keys=reset?[0]:Te.slice(),next=(0,zo.cloneDeep)(row);next.key=reset?"None":this.hotKeyHelper.shortcutToString(keys).split("+").join(" + ");next.disabled=reset;this.setHotkeyString(keys,Jt,next);return;}if(!Te.length||this.hotkeyService.checkIdenticalEntry');
    const save='setHotkeyString(Te,Jt,Rt){this.hotkeyService.setHotkeyString(Rt.name,Te)';
    const optimistic='if('+local+'){const map=this.nextOrderedSaves||(this.nextOrderedSaves=new Map),name=Rt.name;let slot=map.get(name);if(!slot){slot={confirmed:(0,zo.cloneDeep)(this.hotkeys[Jt]),confirmedVersion:0,version:0,pending:!1};map.set(name,slot)}const version=++slot.version;slot.pending=!0;this.hotkeys[Jt]=Rt;this.hotkeyService.setHotkeyString(name,Te).pipe((0,P.Q)(this.destroy$)).subscribe(ei=>{if(ei===f.DXY.Valid){if(version>slot.confirmedVersion){slot.confirmedVersion=version;slot.confirmed=(0,zo.cloneDeep)(Rt);slot.confirmedKeys=Te.slice()}if(version===slot.version){slot.pending=!1;this.hotkeys[Jt]=Rt}else if(!slot.pending){this.hotkeys[Jt]=(0,zo.cloneDeep)(slot.confirmed)}if(slot.confirmedKeys&&this.hotkeyService.hotkeyList)this.hotkeyService.hotkeyList[name]=slot.confirmedKeys.slice();return}if(version!==slot.version)return;slot.pending=!1;this.hotkeys[Jt]=(0,zo.cloneDeep)(slot.confirmed);const message=ei===f.DXY.InUse?"snacks.HotkeyInUseInternal":"snacks.HotkeyInvalid";this.translate.get(message).subscribe(tr=>{this.snackBarRef=this.dialogHelperService.openSnackBar(tr)})});return;}';
    add('keyboard optimistic native row and confirmed rollback',save,save.replace('setHotkeyString(Te,Jt,Rt){','setHotkeyString(Te,Jt,Rt){'+optimistic));
};
