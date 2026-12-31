'use strict';
// Real local folder preferences. Capture inventory/migration remain unavailable.
module.exports=function(add){
 const start='startupInit(){const Te=this.myRoute.snapshot.paramMap.get("folder"),Jt=this.myRoute.snapshot.paramMap.get("source");if(';
 add('native real Storage folder selection saves preference without fake migration',start,
   'startupInit(){const Te=this.myRoute.snapshot.paramMap.get("folder"),Jt=this.myRoute.snapshot.paramMap.get("source");'+
   'if(window.__CRIMSON_CONFIG__?.nativeStorageReal===!0&&Te&&(Jt===f.QAj.Highlights||Jt===f.QAj.Temporary)){'+
   'this.dirSeparator=this.osService.getDirSeparator(),this.fileBaseSize=this.osService.getFileBaseSize(),this.externalDrivesValid=!0;'+
   'const settings=Jt===f.QAj.Temporary?{tempFolderPath:Te}:{path:Te};this.bridgeService.executeCommand(re.Ts.Common.Gallery.SetSettings,{settings}).pipe((0,P.Q)(this.destroy$)).subscribe({next:()=>{this.currentStorageLocation=void 0;this.tempStorageLocation=void 0;this.initializing=!1;this.init()},error:()=>{this.currentStorageLocation=void 0;this.tempStorageLocation=void 0;this.initializing=!1;this.init();this.translate.get("mainMenu.NotAvailable").subscribe(msg=>this.dialog.openSnackBar(msg))}});return}if(');
 const init='this.totalMB=Te.settings.capacity.totalDiskSpaceMB,this.diskSpaceSliderValue=Te.settings.capacity.capacityPercent,this.diskSpaceUsage=Math.floor(Te.settings.capacity.usageMB),';
 add('native real Storage disk metrics omit unavailable capture usage',init,
  'this.totalMB=Te.settings.capacity.totalDiskSpaceMB,this.diskSpaceSliderValue=Te.settings.capacity.capacityPercent,this.diskSpaceUsage=Te.settings.capacity.usageAvailable===!1?NaN:Math.floor(Te.settings.capacity.usageMB),'+
  'this.nextStorageLimitUnavailable=Te.settings.capacity.limitAvailable===!1,this.nextStorageSummary=window.__CRIMSON_CONFIG__?.nativeStorageReal===!0&&Number.isFinite(Te.settings.capacity.freeSpaceMB)&&Number.isFinite(Te.settings.capacity.totalDiskSpaceMB)?((String(this.translate.currentLang||"").toLowerCase().startsWith("th")?"ว่าง ":"Free ")+this.formatDiskSpaceString(Te.settings.capacity.freeSpaceMB)+" / "+this.formatDiskSpaceString(Te.settings.capacity.totalDiskSpaceMB)):"",');
 const label='i.SpI(" ",i.bMT(3,1,"settings.DiskSpaceLimitGeneric")," ")';
 add('native real Storage free and total disk subtitle',label,
  'i.SpI(" ",window.__CRIMSON_CONFIG__?.nativeStorageReal===!0?(i.XpG().nextStorageSummary||""):i.bMT(3,1,"settings.DiskSpaceLimitGeneric")," ")');
 const toggle='availDiskSpaceSwitchChange(Te){this.logger.info("availDiskSpace switch changed: ",this.availDiskSpaceSwitchModel),';
 add('native real Storage limit is unavailable without capture provider',toggle,
  'availDiskSpaceSwitchChange(Te){if(window.__CRIMSON_CONFIG__?.nativeStorageReal===!0&&this.nextStorageLimitUnavailable){this.availDiskSpaceSwitchModel=!1;this.translate.get("mainMenu.NotAvailable").subscribe(msg=>this.dialog.openSnackBar(msg));return}this.logger.info("availDiskSpace switch changed: ",this.availDiskSpaceSwitchModel),');
};
