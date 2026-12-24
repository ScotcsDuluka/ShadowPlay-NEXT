'use strict';
// Keep the native AppThemeService (body, material styles, theme definitions).
// A Windows-authoritative resolved System value supersedes browser media only
// when actually provided. Native media remains the fallback if unavailable.
module.exports=function(add){
    const branch='this.systemTheme=this.getSystemTheme(),this.applyThemeToBody(this.systemTheme),this.listenToSystemThemeChanges()';
    const resolved='this.systemTheme=Sd.find(Dt=>Dt.key===oe.effectiveTheme&&("light"===Dt.key||"dark"===Dt.key))||this.getSystemTheme(),this.applyThemeToBody(this.systemTheme),("light"===oe.effectiveTheme||"dark"===oe.effectiveTheme)?this.listeningToSystemThemeChanges&&this.unsubscribeFromSystemThemeChanges():this.listenToSystemThemeChanges()';
    // Guard each native method uniquely; both original flows use the same branch.
    const marker='this.currentTheme?.isSystemTheme&&Re?('+branch+'):(';
    const repl='this.currentTheme?.isSystemTheme&&Re?('+resolved+'):(';
    const init='initialize(){return this.logger.info("Initializing"),this.fetchThemePreferenceFromStorage().pipe((0,ue.s)(1),(0,c.T)(oe=>{if(this.logger.info("Response from fetchThemePreference: ",oe),oe)if(oe.value){this.currentTheme=Sd.find(Dt=>Dt.key===oe.value);const Re=Sd.some(Dt=>Dt.isSystemTheme);'+marker;
    const live='listenAndApplyTheme(){return this.listenToThemePreferenceFromStorage().pipe((0,c.T)(oe=>{if(oe)if(oe.value){this.currentTheme=Sd.find(Dt=>Dt.key===oe.value);const Re=Sd.some(Dt=>Dt.isSystemTheme);'+marker;
    add('native initial theme resolves shared Windows System preference',init,init.replace(marker,repl));
    add('native live theme resolves shared Windows System preference',live,live.replace(marker,repl));
    const a='this.currentTheme||(this.currentTheme=Sd.find(Dt=>Dt.isDefaultTheme)),this.applyThemeToBody(this.currentTheme))}else this.currentTheme=Sd.find(Re=>Re.isDefaultTheme)}))}getThemeValToSendInTelemetry';
    add('native initial explicit theme clears obsolete system listener',a,a.replace('this.applyThemeToBody(this.currentTheme)','this.listeningToSystemThemeChanges&&this.unsubscribeFromSystemThemeChanges(),this.applyThemeToBody(this.currentTheme)'));
    const b='this.currentTheme||(this.currentTheme=Sd.find(Dt=>Dt.isDefaultTheme)),this.applyThemeToBody(this.currentTheme))}else this.currentTheme=Sd.find(Re=>Re.isDefaultTheme),this.applyThemeToBody(this.currentTheme);return oe';
    add('native live explicit theme clears obsolete system listener',b,b.replace('this.applyThemeToBody(this.currentTheme))','this.listeningToSystemThemeChanges&&this.unsubscribeFromSystemThemeChanges(),this.applyThemeToBody(this.currentTheme))'));
    const full='this.functionCallingService?.init()):this.statisticsService.init()}initSelectiveServices(ot)';
    // Local GFE's fallback service initialization previously omitted theming.
    add('native fallback GFE startup initializes original theme service',full,full.replace('):this.statisticsService.init()', ',this.appThemingService.init()):this.statisticsService.init()'));
    // A save response may arrive after the authoritative theme notification.
    for(const [label,anchor] of [
      ['dark','this.logger.info("Success calling  deleteThemePreferenceFromStorage: ",Dt),this.applyThemeToBody(Re)'],
      ['preference','this.logger.info("Success calling  saveThemePreferenceInStorage: ",Dt),this.applyThemeToBody(Re)']
    ])add('native '+label+' save respects latest authoritative theme',anchor,anchor.replace('this.applyThemeToBody(Re)','this.applyThemeToBody(this.getCurrentAppliedTheme()||Re)'));
};
