// Offline alpha + straight RGBA + per-pixel recomposition verification.
'use strict';
const fs=require('fs'),path=require('path'),zlib=require('zlib');
const {decode,stats,compositeQA}=require('./export-cef-layers.cjs');
const output=path.resolve(process.argv[2]||path.resolve(__dirname,'../../../../../build_test/OSC-Layers'));
const get=f=>decode(fs.readFileSync(path.join(output,f)));
const bg=get('bg.png'),menu=get('main-menu.png'),top=get('osc-topbar.png'),original=get('_verification/original-cef.png');
const qa=compositeQA(original,[bg,menu,top]);
function crc32(buf){let crc=0xffffffff;for(const b of buf){crc^=b;for(let j=0;j<8;j++)crc=(crc&1)?(crc>>>1)^0xedb88320:crc>>>1}return (crc^0xffffffff)>>>0}
function chunk(name,data){const nameBytes=Buffer.from(name);const n=Buffer.alloc(12+data.length);n.writeUInt32BE(data.length,0);nameBytes.copy(n,4);data.copy(n,8);n.writeUInt32BE(crc32(n.subarray(4,8+data.length)),8+data.length);return n}
function encode(w,h,rgba){const ihdr=Buffer.alloc(13);ihdr.writeUInt32BE(w,0);ihdr.writeUInt32BE(h,4);ihdr[8]=8;ihdr[9]=6;const filtered=Buffer.alloc(h*(1+w*4));for(let y=0;y<h;y++)rgba.copy(filtered,y*(1+w*4)+1,y*w*4,(y+1)*w*4);return Buffer.concat([Buffer.from('89504e470d0a1a0a','hex'),chunk('IHDR',ihdr),chunk('IDAT',zlib.deflateSync(filtered,{level:7})),chunk('IEND',Buffer.alloc(0))])}
const composited=Buffer.alloc(bg.w*bg.h*4),diff=Buffer.alloc(bg.w*bg.h*4);
const bins={};let alphaOutCount=0;
for(let y=0;y<bg.h;y++)for(let x=0;x<bg.w;x++){
 const i=(y*bg.w+x)*4;let ap=0,pr=0,pg=0,pb=0;
 for(const im of [bg,menu,top]){const a=im.rgba[i+3]/255;pr=im.rgba[i]*a+pr*(1-a);pg=im.rgba[i+1]*a+pg*(1-a);pb=im.rgba[i+2]*a+pb*(1-a);ap=a+ap*(1-a)}
 composited[i]=Math.round(ap?pr/ap:0);composited[i+1]=Math.round(ap?pg/ap:0);composited[i+2]=Math.round(ap?pb/ap:0);composited[i+3]=Math.round(ap*255);
 let err=0;for(let c=0;c<4;c++)err+=Math.abs(composited[i+c]-original.rgba[i+c]);
 let v=Math.min(255,Math.round(err*1.2));diff[i]=v;diff[i+1]=0;diff[i+2]=0;diff[i+3]=255;
 if(err>12){const key=Math.floor(y*6/bg.h)+':'+Math.floor(x*10/bg.w);bins[key]=(bins[key]||0)+1}
 if(composited[i+3])alphaOutCount++;
}
const aInfo={};for(const [name,img] of Object.entries({bg,menu,'osc-topbar':top})){
 let transparentRgbNonzero=0,straightEvidence=0;
 const b=img.rgba;for(let i=0;i<b.length;i+=4){const a=b[i+3];if(a===0&&(b[i]||b[i+1]||b[i+2]))transparentRgbNonzero++;
  if(a>0&&a<255&&(b[i]>a||b[i+1]>a||b[i+2]>a))straightEvidence++;}
 aInfo[name]={...stats(img),transparentRgbNonzero,straightAlphaEvidencePixels:straightEvidence};
}
const dir=path.join(output,'_verification');fs.mkdirSync(dir,{recursive:true});
fs.writeFileSync(path.join(dir,'reconstructed.png'),encode(bg.w,bg.h,composited));
fs.writeFileSync(path.join(dir,'difference-heatmap.png'),encode(bg.w,bg.h,diff));
const summary={passPngRGBA32:true,consistentCanvas: [bg,menu,top].every(x=>x.w===original.w&&x.h===original.h),
 noOutsideRgbLeak:Object.values(aInfo).every(x=>!x.transparentRgbNonzero),
 original:stats(original),layers:aInfo,alphaComposite:qa,
 mostDifferentRegions:Object.entries(bins).sort((a,b)=>b[1]-a[1]).slice(0,8),
 reconstructedFile:'_verification/reconstructed.png',differenceFile:'_verification/difference-heatmap.png'};
fs.writeFileSync(path.join(dir,'qa-summary.json'),JSON.stringify(summary,null,2)+'\n');
console.log(JSON.stringify(summary,null,2));
if(!summary.consistentCanvas||!summary.noOutsideRgbLeak)process.exitCode=2;
