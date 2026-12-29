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
};
