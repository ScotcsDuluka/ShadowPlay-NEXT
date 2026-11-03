// Convert captured real CEF layers into 16:9 canvases WITHOUT cropping, scaling,
// rerendering or altering any captured pixel. Transparent padding only.
'use strict';
const fs=require('fs'),path=require('path'),zlib=require('zlib'),crypto=require('crypto');
const {decode,stats}=require('./export-cef-layers.cjs');
const root='C:/My Project/NVIDIA-Shadowplay/build_test';
const src=path.join(root,'OSC-Layers');
const dst=path.join(root,'OSC-Layers-16x9');
const width=1920,height=1080;
const pngSignature=Buffer.from('89504e470d0a1a0a','hex');
const crcTable=new Uint32Array(256);
for(let n=0;n<256;n++){let c=n;for(let k=0;k<8;k++)c=(c&1)?0xedb88320^(c>>>1):(c>>>1);crcTable[n]=c>>>0}
function crc32(data){let crc=0xffffffff;for(const v of data)crc=crcTable[(crc^v)&255]^(crc>>>8);return (crc^0xffffffff)>>>0}
function chunk(tag,data){const result=Buffer.alloc(12+data.length);result.writeUInt32BE(data.length,0);result.write(tag,4,4,'ascii');data.copy(result,8);result.writeUInt32BE(crc32(result.subarray(4,8+data.length)),8+data.length);return result}
function encodeRGBA(w,h,rgba){
 const head=Buffer.alloc(13);head.writeUInt32BE(w,0);head.writeUInt32BE(h,4);head[8]=8;head[9]=6;
 const rows=Buffer.alloc(h*(w*4+1));
 for(let y=0;y<h;y++)rgba.copy(rows,y*(w*4+1)+1,y*w*4,(y+1)*w*4);
 return Buffer.concat([pngSignature,chunk('IHDR',head),chunk('IDAT',zlib.deflateSync(rows,{level:7})),chunk('IEND',Buffer.alloc(0))]);
}
fs.mkdirSync(dst,{recursive:true});
const manifest={version:1,target:'1920x1080',aspect:'16:9',source:'NVIDIA OSC.exe / CEF OSR',
  method:'pixel-preserving RGBA8 full-canvas transparent padding (NOT crop, NOT resize, NOT regenerate)',
  canvas:{width,height,format:'RGBA8 straight-alpha',pixelCount:width*height},
  originalLayerCanvas:{width:1680,height:1050},coordinateSystem:'shared top-left',
  layerOrder:['bg.png','main-menu.png','osc-topbar.png'],layers:{},
  limitations:['The CEF source is 1680x1050 (16:10). Transparent padding preserves all source pixels but does not create extra NVIDIA UI/background beyond the original surface.','Background captured in NVIDIA Classic mode, 50% alpha.']};
for(const name of ['osc-topbar','bg','main-menu']){
 const input=fs.readFileSync(path.join(src,name+'.png')),s=decode(input);
 if(s.w!==1680||s.h!==1050)throw Error('Source geometry changed: '+name);
 const dx=(width-s.w)/2,dy=(height-s.h)/2;
 if(!Number.isInteger(dx)||!Number.isInteger(dy))throw Error('Offset not integer');
 const out=Buffer.alloc(width*height*4);
 const srcStride=s.w*4,dstStride=width*4;
 for(let row=0;row<s.h;row++)
   s.rgba.copy(out,(row+dy)*dstStride+dx*4,row*srcStride,(row+1)*srcStride);
 const png=encodeRGBA(width,height,out);
 const result=decode(png);
 let exact=true;for(let row=0;row<s.h;row++)
  if(!result.rgba.subarray((row+dy)*dstStride+dx*4,(row+dy)*dstStride+dx*4+srcStride)
    .equals(s.rgba.subarray(row*srcStride,(row+1)*srcStride))){exact=false;break}
 if(!exact)throw Error('Pixel integrity verification failed for '+name);
 const target=path.join(dst,name+'.png');fs.writeFileSync(target,png);
 const st=stats(result);
 manifest.layers[name+'.png']={offset:{x:dx,y:dy},sourcePixelRect:{x:dx,y:dy,width:s.w,height:s.h},
   sourceSHA256:crypto.createHash('sha256').update(input).digest('hex'),
   sha256:crypto.createHash('sha256').update(png).digest('hex'),
   pixelExact:true, ...st};
 console.log('[OK]',name,JSON.stringify({size:[width,height],offset:[dx,dy],pixelExact:exact,nonTransparentPixels:st.nonTransparentPixels}));
}
fs.writeFileSync(path.join(dst,'layer-manifest.json'),JSON.stringify(manifest,null,2)+'\n');
console.log('[OUTPUT]',dst);
