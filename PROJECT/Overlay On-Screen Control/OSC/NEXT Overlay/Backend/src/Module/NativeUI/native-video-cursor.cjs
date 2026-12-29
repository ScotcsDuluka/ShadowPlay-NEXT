'use strict';
// NEXT Capture is not wired yet. Keep this native row disabled until the real provider exposes capability.
module.exports=function(add){
 add("native NEXT main-menu branding",
  "this.appBarService.setAll({title:\"GFN\"===pi.branding?this.featureSupportService.showTitle()?\"product.GFN\":\"\":\"product.NVIDIA\",icons:[{id:\"closeIgo\"",
  "this.appBarService.setAll({title:\"GFN\"===pi.branding?this.featureSupportService.showTitle()?\"product.GFN\":\"\":\"NEXT\",icons:[{id:\"closeIgo\"");
 add("native Capture Cursor template uses original Angular slide toggle and honest unavailable status",
  "function Xs(rn,Di){if(1&rn){const Te=i.RV6();i.j41(0,\"div\",7)(1,\"div\",8)",
  "function nextCaptureCursor(rn,Di){1&rn&&(i.j41(0,\"div\",3)(1,\"div\",8)(2,\"div\",9),i.EFF(3,\"Capture Mouse Cursor\"),i.k0s(),i.nrm(4,\"mat-slide-toggle\",57),i.k0s(),i.j41(5,\"div\",15),i.EFF(6),i.nI1(7,\"translate\"),i.k0s()()),2&rn&&(i.R7$(4),i.Y8G(\"disabled\",!0)(\"checked\",!1),i.R7$(2),i.SpI(\" \",i.bMT(7,3,\"mainMenu.NotAvailable\"),\" (NEXT Capture)\"))}function Xs(rn,Di){if(1&rn){const Te=i.RV6();i.j41(0,\"div\",7)(1,\"div\",8)");
 add("native Capture Cursor adds row just before Desktop Capture divider",
  "i.DNE(7,kr,3,3,\"div\",12)(8,pa,3,3,\"div\",12)(9,ka,8,3,\"div\",13),i.nrm(10,\"nv-divider\",14),i.k0s()",
  "i.DNE(7,kr,3,3,\"div\",12)(8,pa,3,3,\"div\",12)(9,ka,8,3,\"div\",13)(10,nextCaptureCursor,8,5,\"div\",58),i.nrm(11,\"nv-divider\",14),i.k0s()");
 add("native Capture Cursor shown only in NEXT native storage UI",
  "i.R7$(),i.Y8G(\"ngIf\",!Te.enableDTCapture)}}function ys(rn,Di)",
  "i.R7$(),i.Y8G(\"ngIf\",!Te.enableDTCapture),i.R7$(),i.Y8G(\"ngIf\",window.__CRIMSON_CONFIG__?.nativeStorageReal===!0)}}function ys(rn,Di)");
 add("native Capture Cursor extends video desktop template slots",
  "i.DNE(2,Xs,11,10,\"div\",2),i.j41(3,\"div\",3)",
  "i.DNE(2,Xs,12,11,\"div\",2),i.j41(3,\"div\",3)");
 add("native Capture Cursor toggle and conditional metadata",
  "[1,\"font-body2\",\"recording-disable-msg\",\"font-color-tertiary\"]],template:function(Jt,Rt){1&Jt&&(i.j41(0,\"div\",0)(1,\"div\",1),i.DNE(2,Xs,",
  "[1,\"font-body2\",\"recording-disable-msg\",\"font-color-tertiary\"],[\"aria-label\",\"Capture Mouse Cursor\",1,\"settings-padding\",3,\"disabled\",\"checked\"],[\"fxLayout\",\"column\",4,\"ngIf\"]],template:function(Jt,Rt){1&Jt&&(i.j41(0,\"div\",0)(1,\"div\",1),i.DNE(2,Xs,");
 // In the real Capture lane, display only the owner's verified fields using
 // the existing native Angular video-settings layout. No simulated quality,
 // resolution, FPS or bitrate, and closing the page must never save defaults.
 const real="window.__CRIMSON_CONFIG__?.nativeStorageReal===!0";
 const init='init(){this.gfeMode="GFE"===this.igoConfig.branding,this.gfeMode&&(this.showVideoSpecs=!0';
 add("native Capture settings read actual owner on open",init,
 'init(){if('+real+'){this.gfeMode=!0;this.showVideoSpecs=!0;this.showDTCapture=!0;this.enableDTCapture=!1;this.dtCaptureState=!1;this.disableUI=!0;this.nextCaptureDetails=["Loading Capture settings...","","",""];window.cefQuery({request:JSON.stringify({command:"QUERY_IPC_EXTENSION_MESSAGE",system:"CrimsonNative",module:"Duluka",method:"GetCaptureSettings",payload:{}}),onSuccess:raw=>{try{const d=JSON.parse(raw);this.nextCaptureDetails=d.configKnown===!0?["Engine: "+(d.engineId==="duluka"?"Duluka Capture":d.engineId),"Encoder: "+(d.encoder==="nvenc"?"NVIDIA NVENC":d.encoder||"Not available"),"Codec: "+(d.profile==="h264"?"H.264":d.profile.toUpperCase())+" | Source: "+(d.source==="Synthetic"?"Synthetic (TEST only)":d.source),"System audio: "+(d.systemAudio?"On":"Off")+" | Microphone: "+(d.microphone?"On":"Off")]:["Capture settings unavailable","","",""]}catch(_){this.nextCaptureDetails=["Capture settings unavailable","","",""]}},onFailure:()=>{this.nextCaptureDetails=["Capture settings unavailable","","",""]}});return}this.gfeMode="GFE"===this.igoConfig.branding,this.gfeMode&&(this.showVideoSpecs=!0');
 add("native Capture format read-only native Angular section",
 'function Hn(rn,Di){if(1&rn){const Te=i.RV6();i.j41(0,"div",3),i.nrm(1,"nv-divider"),i.j41(2,"span",37)',
 'function Hn(rn,Di){if('+real+'){if(1&rn){i.j41(0,"div",3),i.j41(1,"span",37),i.EFF(2),i.nI1(3,"translate"),i.k0s(),i.j41(4,"span",38),i.EFF(5),i.k0s(),i.j41(6,"span",38),i.EFF(7),i.k0s(),i.j41(8,"span",38),i.EFF(9),i.k0s(),i.j41(10,"span",38),i.EFF(11),i.k0s(),i.j41(12,"span",38),i.EFF(13,"Quality, resolution, frame rate and bit rate are not configurable by NEXT Capture yet."),i.k0s()()}if(2&rn){const Te=i.XpG(),D=Te.nextCaptureDetails||["Capture settings unavailable","","",""];i.R7$(2),i.JRh(i.bMT(3,24,"capture.OutputFormat")),i.R7$(3),i.JRh(D[0]),i.R7$(2),i.JRh(D[1]),i.R7$(2),i.JRh(D[2]),i.R7$(2),i.JRh(D[3])}return}if(1&rn){const Te=i.RV6();i.j41(0,"div",3),i.nrm(1,"nv-divider"),i.j41(2,"span",37)');
 add("native Capture hides unsupported legacy replay length",
 'i.Y8G("ngIf",Rt.recordSpecialCase.RECORD_SPECIAL_CASE_NONE===Rt.disableRecordSpecialCase),i.R7$(),i.Y8G("ngIf",Rt.showVideoSpecs)',
 'i.Y8G("ngIf",!('+real+')&&Rt.recordSpecialCase.RECORD_SPECIAL_CASE_NONE===Rt.disableRecordSpecialCase),i.R7$(),i.Y8G("ngIf",Rt.showVideoSpecs)');
 add("native Capture close never writes legacy video defaults",
 'menuClosed(){this.updateVideoSpecs(!1,!1,!1)}static{this.\\u0275fac=function(Jt){return new(Jt||rn)',
 'menuClosed(){if(!('+real+'))this.updateVideoSpecs(!1,!1,!1)}static{this.\\u0275fac=function(Jt){return new(Jt||rn)');
 add("native Capture prevents unsupported video mutations",
 'updateVideoSpecs(Te=!1,Jt=!1,Rt=!1,ei=!0,tr=!1){this.shadowPlayService.setVideoSpecs(this.videoSpecs,this.gfeMode)',
 'updateVideoSpecs(Te=!1,Jt=!1,Rt=!1,ei=!0,tr=!1){if('+real+')return;this.shadowPlayService.setVideoSpecs(this.videoSpecs,this.gfeMode)');
 add("native Capture prevents unsupported desktop mutation",
 'dtCaptureChanged(Te){this.logger.info("DT Capture changed: ",Te.checked)',
 'dtCaptureChanged(Te){if('+real+')return;this.logger.info("DT Capture changed: ",Te.checked)');

 add("native Capture desktop help says unavailable rather than misleading recording lock",
 'i.SpI(" ",i.bMT(2,1,"capture.DesktopHelp1")," "))}function pa(rn,Di)',
 'i.SpI(" ",'+real+'?"Live desktop capture is not enabled in NEXT Capture yet.":i.bMT(2,1,"capture.DesktopHelp1")," "))}function pa(rn,Di)');
 add("native Capture hides stale desktop stop-recording hint",
 'i.Y8G("ngIf",!Te.enableDTCapture),i.R7$(),i.Y8G("ngIf",window.__CRIMSON_CONFIG__?.nativeStorageReal===!0)}}function ys(rn,Di)',
 'i.Y8G("ngIf",!Te.enableDTCapture&&!('+real+')),i.R7$(),i.Y8G("ngIf",window.__CRIMSON_CONFIG__?.nativeStorageReal===!0)}}function ys(rn,Di)');
};
