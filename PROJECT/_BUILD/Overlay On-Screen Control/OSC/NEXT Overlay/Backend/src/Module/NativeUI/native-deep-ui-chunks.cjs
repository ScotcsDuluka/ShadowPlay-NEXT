'use strict';
// Preserve all original chunks. Generate deterministic, SHA-pinned UI-only changes.
module.exports=function buildDeepChunks({fs,path,vm,sha,inputDir}) {
 const local='(window.__CRIMSON_CONFIG__?.nativeUiPlayground===!0)';
 function build(vendorFile,inputSha256,fn){
   const raw=fs.readFileSync(path.join(inputDir,vendorFile));
   if(sha(raw)!==inputSha256)throw Error('Unapproved lazy bundle '+vendorFile);
   let output=raw.toString('utf8');const edits=[];
   const add=(label,anchor,replacement)=>{const i=output.indexOf(anchor);if(i<0||output.indexOf(anchor,i+anchor.length)!==-1)throw Error('Missing or ambiguous '+label);edits.push({label,anchor,replacement});output=output.slice(0,i)+replacement+output.slice(i+anchor.length);};
   fn(add,()=>output);new vm.Script(output,{filename:vendorFile});
   return {vendorFile,inputSha256,outputSha256:sha(Buffer.from(output)),edits};
 }
 const ngx=build('177.51c6c837ebd192b5.js','129dd911caee0211bd431c1654e229c7227edc799110fcfc3cde7c72322e3cbc',add=>{
   add('NGX title uses available native localization','title:"dlssoverride.performance"','title:"dlssoverride.dlssoverride"');
   add('NGX read-only no-provider route','),!this.ngxService.disabledDueToGlobalToggle&&this.ngxService.isValidGameRunning?this.getAllDlssFeatureStates():this.featuresDisabled=!0}',
   ');if('+local+'&&this.route.snapshot.params.nextUiOnly==="true"){this.nextUiOnly=!0;this.featuresDisabled=!0;this.dlsssr={enabled:!1};this.dlssrr={enabled:!1};this.dlssfg={enabled:!1};return;}!this.ngxService.disabledDueToGlobalToggle&&this.ngxService.isValidGameRunning?this.getAllDlssFeatureStates():this.featuresDisabled=!0}');
   add('NGX show three native state cards','n.Y8G("ngIf",!o.featuresDisabled)','n.Y8G("ngIf",o.nextUiOnly||!o.featuresDisabled)');
   add('NGX message no provider','"dlssoverride.info")," "),n.R7$(3)','o.nextUiOnly?"mainMenu.NotAvailable":"dlssoverride.info")," "),n.R7$(3)');
   for(const [oldKey,newKey] of [['dlsssr','tech.sr'],['dlssrr','tech.rr'],['dlssfg','tech.fg']])add('NGX native localization '+oldKey,'"dlssoverride.'+oldKey+'"','"dlssoverride.'+newKey+'"');
   for(const [fn,next] of [['R','y'],['S','I'],['E','L']]) {
     const a='function '+fn+'(e,r){1&e&&(n.j41(0,"span",18),n.EFF(1),n.nI1(2,"translate"),n.k0s()),2&e&&(n.R7$(),n.SpI(" ",n.bMT(2,1,"dlssoverride.inactive")," "))}function '+next;
     add('NGX unavailable native status '+fn,a,a.replace('"dlssoverride.inactive"',local+'?"mainMenu.NotAvailable":"dlssoverride.inactive"'));
   }
   for(const [label,anchor] of [['NGX no FG provider call','onFgChange(t,g=0){'],['NGX no FG toggle','fgxToggleEvent(t){'],['NGX no FG count update','countChanged(t){']])add(label,anchor,anchor+'if(this.nextUiOnly)return;');
 });
 const perf=build('137.b12ae6cf932a6e38.js','887493acfe5fc6c93634bf1a16accf8ded5cdf1ae97122360d67dcf233517c17',(add,current)=>{
   require('./native-sdk-statistics.cjs').menu(add,current());
   add('Local Statistics always offers native full metrics page','t.Y8G("ngIf",i.showMoreString)','t.Y8G("ngIf",i.showMoreString||'+local+')');
   add('Reflex Analyzer native entry visibility','t.Y8G("ngIf",i.isReflexAnayzerAvailable)','t.Y8G("ngIf",i.isReflexAnayzerAvailable||'+local+')');
   add('Reflex Analyzer UI-only navigation','this.navigationService.navigate(["reflex-analyzer-menu"],{relativeTo:this.route.parent,skipLocationChange:!0})','this.navigationService.navigate('+local+'?["reflex-analyzer-menu",{nextUiOnly:"true"}]:["reflex-analyzer-menu"],{relativeTo:this.route.parent,skipLocationChange:!0})');
   add('Reflex Analyzer native row subtitle metadata','"titleString","reflexAnalyzer.title","subTitle","reflexAnalyzer.subtitle",3,"clicked"','"titleString","reflexAnalyzer.title","subTitle","reflexAnalyzer.subtitle",3,"clicked","subTitle"');
   add('Reflex Analyzer native row binding','t.DNE(33,U,2,0,"ng-container",18)','t.DNE(33,U,2,1,"ng-container",18)');
   add('Reflex Analyzer status label','return t.Njj(i.onReflexAnalyzerClicked())}),t.k0s(),t.bVm()}}function H','return t.Njj(i.onReflexAnalyzerClicked())}),t.k0s(),t.bVm()}if(2&e){const n=t.XpG();t.R7$(),t.Y8G("subTitle",'+local+'?"mainMenu.NotAvailable":"reflexAnalyzer.subtitle")}}function H');
   add('Reflex Analyzer read-only state','this.isRLA=this.perfMonService.getIsRLAEnabled(),this.isRLASupportedDD=this.perfMonService.getIsRLASupportedDD(),this.latencySampleRotaryOptions=["20","50","100","200"],this.getRectAlignmentStatus(),this.getFlashIndicatorStatus(),this.getCustAvgSampleSize(),',
   'this.nextUiOnly='+local+'&&this.route.snapshot.params.nextUiOnly==="true",this.latencySampleRotaryOptions=["20","50","100","200"],this.nextUiOnly?(this.isRLA=!1,this.isRLASupportedDD=!1,this.rectAlignmentStatus=!1,this.flashIndicatorStatus=!1,this.currentCustAvgValue=0):(this.isRLA=this.perfMonService.getIsRLAEnabled(),this.isRLASupportedDD=this.perfMonService.getIsRLASupportedDD(),this.getRectAlignmentStatus(),this.getFlashIndicatorStatus(),this.getCustAvgSampleSize()),');
   add('Reflex Analyzer read-only show native controls','t.Y8G("ngIf",i.isRLA&&i.isRLASupportedDD),t.R7$(),t.Y8G("ngIf",i.isRLASupportedDD),t.R7$(),t.Y8G("ngIf",i.isRLA&&i.isRLASupportedDD),t.R7$(),t.Y8G("ngIf",i.isRLA&&i.isRLASupportedDD)','t.Y8G("ngIf",i.nextUiOnly||i.isRLA&&i.isRLASupportedDD),t.R7$(),t.Y8G("ngIf",i.nextUiOnly||i.isRLASupportedDD),t.R7$(),t.Y8G("ngIf",i.nextUiOnly||i.isRLA&&i.isRLASupportedDD),t.R7$(),t.Y8G("ngIf",i.nextUiOnly||i.isRLA&&i.isRLASupportedDD)');
   add('Reflex Analyzer native vars','t.DNE(1,at,9,7,"div",1)(2,gt,9,7,"div",2)(3,ct,2,2,"div",3)(4,lt,2,0,"div",4)','t.DNE(1,at,9,8,"div",1)(2,gt,9,8,"div",2)(3,ct,2,3,"div",3)(4,lt,2,1,"div",4)');
   add('Reflex Analyzer toggle metadata','"settings-padding",3,"ngModelChange","change","ngModel"],[1,"font-body2","font-color-tertiary"],["fxLayout","column",1,"padding-nvapp","reflex-menu-item"]','"settings-padding",3,"ngModelChange","change","ngModel","disabled"],[1,"font-body2","font-color-tertiary"],["fxLayout","column",1,"padding-nvapp","reflex-menu-item"]');
   add('Reflex Analyzer alignment disabled','t.bMT(4,3,"reflexAnalyzer.autoRectAlignmentTitle")," "),t.R7$(2),t.R50("ngModel",n.rectAlignmentStatus),t.R7$(2),t.SpI(" ",t.bMT(8,5,"reflexAnalyzer.autoRectAlignmentDesc")','t.bMT(4,4,"reflexAnalyzer.autoRectAlignmentTitle")," "),t.R7$(2),t.R50("ngModel",n.rectAlignmentStatus),t.Y8G("disabled",!!n.nextUiOnly),t.R7$(2),t.SpI(" ",t.bMT(8,6,"reflexAnalyzer.autoRectAlignmentDesc")');
   add('Reflex Analyzer flash disabled','t.bMT(4,3,"reflexAnalyzer.LDATSupport")," "),t.R7$(2),t.R50("ngModel",n.flashIndicatorStatus),t.R7$(2),t.SpI(" ",t.bMT(8,5,"reflexAnalyzer.LDATSupportDesc")','t.bMT(4,4,"reflexAnalyzer.LDATSupport")," "),t.R7$(2),t.R50("ngModel",n.flashIndicatorStatus),t.Y8G("disabled",!!n.nextUiOnly),t.R7$(2),t.SpI(" ",t.bMT(8,6,"reflexAnalyzer.LDATSupportDesc")');
   add('Reflex Analyzer rotary metadata','"subTitle","reflexAnalyzer.latencySampleDesc",3,"selectionChanged","input","initialState"','"subTitle","reflexAnalyzer.latencySampleDesc",3,"selectionChanged","input","initialState","disabled"');
   add('Reflex Analyzer sample disabled','t.Y8G("input",n.latencySampleRotaryOptions)("initialState",n.currentCustAvgValue)','t.Y8G("input",n.latencySampleRotaryOptions)("initialState",n.currentCustAvgValue)("disabled",!!n.nextUiOnly)');
   add('Reflex Analyzer reset metadata','"titleString","reflexAnalyzer.resetAverage","subtitle","reflexAnalyzer.resetAverageDesc",3,"clicked"','"titleString","reflexAnalyzer.resetAverage","subtitle","reflexAnalyzer.resetAverageDesc",3,"clicked","disabled"');
   add('Reflex Analyzer reset disabled','return t.Njj(i.resetAverages())}),t.k0s()()}}const dt','return t.Njj(i.resetAverages())}),t.k0s()()}if(2&e){const n=t.XpG();t.R7$(),t.Y8G("disabled",!!n.nextUiOnly)}}const dt');
   for(const [label,anchor] of [['alignment','toggleRectAlignmentStatus(){'],['flash','toggleFlashIndicatorStatus(){'],['sample size','updateCustAvgSampleSize(n){'],['reset','resetAverages(){this.logger.info("reset averages")']])add('Reflex Analyzer prevents '+label,anchor,anchor.startsWith('reset')?'resetAverages(){if(this.nextUiOnly)return;this.logger.info("reset averages")':anchor+'if(this.nextUiOnly)return;');
 });
 return [ngx,perf];
};
