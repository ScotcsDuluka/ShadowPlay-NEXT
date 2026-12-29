'use strict';
const fs=require('node:fs'),path=require('node:path'),assert=require('node:assert/strict');
const root=process.argv[2]||path.resolve(__dirname,'..','..','..');
let src=fs.readFileSync(path.join(root,'Frontend/osc/main.497d57969ef1c036.js'),'utf8');
const edits=[];require(path.join(root,'Backend/src/Module/NativeUI/native-video-cursor.cjs'))((n,f,t)=>edits.push({n,f,t}));
for(const e of edits){assert.equal(src.split(e.f).length-1,1,e.n);src=src.replace(e.f,()=>e.t)}
const vm=src.indexOf('selectors:[["igo-video"]]'),start=src.indexOf('consts:',vm)+7,end=src.indexOf(',template:function',start);
const c=JSON.parse(src.slice(start,end));assert.equal(c.length,59);assert(c[57].includes('Capture Mouse Cursor'));assert(c[57].includes('disabled'));assert(c[57].includes('checked'));assert(c[58].includes('ngIf'));assert(src.includes('i.DNE(2,Xs,12,11,"div",2)'));
const pos=src.indexOf('function nextCaptureCursor('),finish=src.indexOf('function Xs(rn,Di)',pos);assert(pos>=0&&finish>pos);
const calls=[];const i={};for(const name of ['j41','EFF','k0s','nrm','nI1','R7$','Y8G','SpI'])i[name]=(...args)=>{calls.push([name,...args]);return i[name]};i.bMT=(...args)=>{calls.push(['bMT',...args]);return 'Not available'};
const tpl=new Function('i','return '+src.slice(pos,finish))(i);tpl(1,{});tpl(2,{});assert(calls.some(x=>x[0]==='nrm'&&x[1]===4&&x[2]==='mat-slide-toggle'&&x[3]===57));assert(calls.some(x=>x[0]==='Y8G'&&x[1]==='disabled'&&x[2]===true));assert(calls.some(x=>x[0]==='Y8G'&&x[1]==='checked'&&x[2]===false));assert(calls.some(x=>x[0]==='bMT'&&x[3]==='mainMenu.NotAvailable'));
assert(src.includes('this.appBarService.setAll({title:"GFN"===pi.branding?this.featureSupportService.showTitle()?"product.GFN":"":"NEXT",icons:'));
assert(src.includes('const ne="GFE"===this.igoConfig.branding?"product.NVIDIA":"product.GFN"'),'Unrelated vendor notification unchanged');
assert(src.includes('method:"GetCaptureSettings"'),'real settings routes to owner');
assert(src.includes('Quality, resolution, frame rate and bit rate are not configurable by NEXT Capture yet.'));
assert(src.includes('menuClosed(){if(!(window.__CRIMSON_CONFIG__?.nativeStorageReal===!0))this.updateVideoSpecs(!1,!1,!1)}'));
assert(src.includes('this.enableDTCapture=!1;this.dtCaptureState=!1;this.disableUI=!0;this.nextCaptureDetails='));
console.log('PASS: native Capture Mouse Cursor unavailable row, no fake toggle, original main menu NEXT heading only');
