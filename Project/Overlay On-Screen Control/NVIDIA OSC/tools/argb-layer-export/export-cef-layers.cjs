// ShadowPlay NEXT - opt-in NVIDIA OSC CEF renderer layer capture.
// Uses the LIVE CEF OSR render surface and DOM visibility isolation BEFORE paint.
// No Windows desktop screenshot, cropping, production binary replacement, or restart.
// Invoke only when local NVIDIA OSC owns 127.0.0.1:59099 and NodeAPI :59011.
// Node.js >= 22 (native WebSocket), no third-party modules required.
'use strict';
const fs = require('fs');
const path = require('path');
const crypto = require('crypto');
const zlib = require('zlib');
const args = process.argv.slice(2);
const outFlag = args.indexOf('--out');
const output = path.resolve(outFlag >= 0 ? args[outFlag + 1] : path.resolve(__dirname, '../../../../../build_test/OSC-Layers'));
const allowShow = args.includes('--show-if-hidden');
const sleep = ms => new Promise(ok => setTimeout(ok, ms));
const testUrl = /^http:\/\/localhost:59011\/index\.html(?:#|$)/;
let ws, sequence = 0, originalOpen = false, didShow = false, didInject = false;
const pending = new Map();
async function connect() {
  const resp = await fetch('http://127.0.0.1:59099/json');
  if (!resp.ok) throw Error('CEF debug endpoint returned ' + resp.status);
  const targets = await resp.json();
  const target = targets.find(t => t.type === 'page' && testUrl.test(t.url));
  if (!target || !/^ws:\/\/127\.0\.0\.1:59099\/devtools\/page\//.test(target.webSocketDebuggerUrl))
    throw Error('Refusing to connect: OSC CEF target not found on local debug port');
  ws = new WebSocket(target.webSocketDebuggerUrl);
  await new Promise((ok, no) => {ws.addEventListener('open', ok, {once:true});ws.addEventListener('error', () => no(Error('CEF WebSocket failed')), {once:true})});
  ws.addEventListener('message', ev => {
    const msg = JSON.parse(ev.data);
    const p = pending.get(msg.id);
    if (p) {pending.delete(msg.id);clearTimeout(p.timeout);msg.error ? p.reject(Error(JSON.stringify(msg.error))) : p.resolve(msg.result)}
  });
}
function command(method, params={}) {
  return new Promise((resolve, reject) => {
    const id = ++sequence;
    const timeout = setTimeout(() => {pending.delete(id);reject(Error(method + ': CEF timeout'))}, 8500);
    pending.set(id,{resolve,reject,timeout});
    ws.send(JSON.stringify({id,method,params}));
  });
}
async function evalCEF(expression) {
  const result = await command('Runtime.evaluate', {expression,returnByValue:true,awaitPromise:true});
  if (result.exceptionDetails) throw Error('CEF JavaScript exception ' + JSON.stringify(result.exceptionDetails).slice(0,500));
  return result.result?.value;
}
const readState = () => evalCEF(`(function(){
 const q=s=>document.querySelector(s), menu=q('.main-menu-container'),top=q('.top-bar'),bg=q('#nv-osc-background');
 const rr=e=>e?Array.from([e.getBoundingClientRect().x,e.getBoundingClientRect().y,e.getBoundingClientRect().width,e.getBoundingClientRect().height]):null;
 return {url:location.href,cssWidth:innerWidth,cssHeight:innerHeight,dsf:devicePixelRatio,
 hasMenu:!!menu,hasTop:!!top,hasBg:!!bg,menuRect:rr(menu),topRect:rr(top),bgRect:rr(bg),
 bgMode:document.documentElement.className,bgOpacity:bg?getComputedStyle(bg).opacity:null};
})()`);
async function putStyle(layer) {
  const selectors = {
    'osc-topbar': 'nv-osc-top-bar,nv-osc-top-bar *,nv-osc-top-bar *::before,nv-osc-top-bar *::after',
    'bg': '#nv-osc-background,#nv-osc-background *,#nv-osc-background *::before,#nv-osc-background *::after',
    'main-menu': '.main-menu-container,.main-menu-container *,.main-menu-container *::before,.main-menu-container *::after'
  };
  const visible = selectors[layer];
  if (!visible) throw Error('Unknown layer: ' + layer);
  const css = `html,body{background:transparent!important;box-shadow:none!important;}
  html::before,html::after,body::before,body::after{content:none!important;}
  body *{visibility:hidden!important;}
  [data-nv-argb-ancestor]{visibility:visible!important;background:transparent!important;background-image:none!important;box-shadow:none!important;}
  ${visible}{visibility:visible!important;}
  html *,html *::before,html *::after{animation-play-state:paused!important;transition:none!important;}`;
  const js = `(function(){let old=document.getElementById('nv-argb-export-only');if(old)old.remove();
  document.querySelectorAll('[data-nv-argb-ancestor]').forEach(n=>n.removeAttribute('data-nv-argb-ancestor'));
  let target=document.querySelector(${JSON.stringify(layer==='bg'?'#nv-osc-background':layer==='main-menu'?'.main-menu-container':'nv-osc-top-bar')});
  if(target){for(let a=target.parentElement;a&&a!==document.body;a=a.parentElement)a.setAttribute('data-nv-argb-ancestor','1')}
  let st=document.createElement('style');st.id='nv-argb-export-only';st.textContent=${JSON.stringify(css)};
  document.head.appendChild(st);clearTimeout(window.__nvOscArgbCleanup);
  window.__nvOscArgbCleanup=setTimeout(function(){let t=document.getElementById('nv-argb-export-only');if(t)t.remove();document.querySelectorAll('[data-nv-argb-ancestor]').forEach(n=>n.removeAttribute('data-nv-argb-ancestor'))},15000);
  return {layer:${JSON.stringify(layer)},url:location.href}})()`;
  const info = await evalCEF(js);
  didInject = true;
  await sleep(170);
  if (!info.url.includes('#/base/main-menu')) throw Error('OSC route changed while exporting');
}
async function cleanupStyle() {
  if (!didInject) return;
  try {await evalCEF(`(function(){clearTimeout(window.__nvOscArgbCleanup);
    let st=document.getElementById('nv-argb-export-only');if(st)st.remove();document.querySelectorAll('[data-nv-argb-ancestor]').forEach(n=>n.removeAttribute('data-nv-argb-ancestor'));return true})()`)}
  catch(e) {console.error('[WARN] CSS cleanup failed; fail-safe removes it within 15s:', e.message)}
  didInject = false;
  await sleep(100);
}
async function capture() {
  const r = await command('Page.captureScreenshot', {format:'png',fromSurface:true});
  if (!r || !r.data) throw Error('CEF returned no render-surface pixels');
  return Buffer.from(r.data,'base64');
}
function decode(png) {
  if (png.subarray(0,8).toString('hex') !== '89504e470d0a1a0a') throw Error('Not PNG');
  const w = png.readUInt32BE(16), h = png.readUInt32BE(20),depth=png[24],type=png[25];
  if (depth!==8||type!==6) throw Error('Expected 32-bit RGBA PNG; got depth=' + depth+' type='+type);
  if (w<16||h<16||w*h>16000000) throw Error('Unexpected CEF buffer size');
  let pos=8, idat=[];
  while(pos<png.length){const len=png.readUInt32BE(pos), tag=png.toString('ascii',pos+4,pos+8);
    if(tag==='IDAT')idat.push(png.subarray(pos+8,pos+8+len));
    pos += len+12;if(tag==='IEND')break;}
  const bytes=zlib.inflateSync(Buffer.concat(idat)), stride=w*4, out=Buffer.alloc(w*h*4);
  if(bytes.length!==h*(stride+1))throw Error('PNG row buffer size mismatch');
  let src=0;
  for(let y=0;y<h;y++){const filter=bytes[src++];if(filter>4)throw Error('Invalid PNG filter');
    for(let x=0;x<stride;x++){let v=bytes[src++], k=y*stride+x;
      const a=x>=4?out[k-4]:0,b=y>0?out[k-stride]:0,c=(x>=4&&y>0)?out[k-stride-4]:0;
      if(filter===1)v+=a;else if(filter===2)v+=b;else if(filter===3)v+=((a+b)>>1);
      else if(filter===4){const p=a+b-c,da=Math.abs(p-a),db=Math.abs(p-b),dc=Math.abs(p-c);v+=(da<=db&&da<=dc)?a:(db<=dc?b:c)}
      out[k]=v&255;
    }
  }
  return {w,h,rgba:out};
}
function stats(img) {
  const b=img.rgba;let nonzero=0,transparent=0,partial=0,opaque=0;
  for(let i=3;i<b.length;i+=4){const a=b[i];if(a===0)transparent++;else{nonzero++;if(a===255)opaque++;else partial++}}
  return {width:img.w,height:img.h,nonTransparentPixels:nonzero,fullyTransparentPixels:transparent,partialAlphaPixels:partial,opaquePixels:opaque,
    transparentFraction:+(transparent/(img.w*img.h)).toFixed(5)};
}
function compositeQA(original,stack) {
  const n=original.w*original.h;let sum=0,max=0,mismatched=0;
  // Alpha-composite in straight-alpha RGBA, z-order: bg -> main-menu -> topbar.
  for(let i=0;i<n*4;i+=4){let ap=0,pr=0,pg=0,pb=0;
    for(const im of stack){let s=im.rgba,sa=s[i+3]/255;
      pr=s[i]*sa+pr*(1-sa);pg=s[i+1]*sa+pg*(1-sa);pb=s[i+2]*sa+pb*(1-sa);ap=sa+ap*(1-sa);
    }
    let r=ap?pr/ap:0,g=ap?pg/ap:0,b=ap?pb/ap:0,a=ap*255,orig=original.rgba;
    let diff=Math.abs(orig[i]-r)+Math.abs(orig[i+1]-g)+Math.abs(orig[i+2]-b)+Math.abs(orig[i+3]-a);
    sum+=diff;if(diff>max)max=diff;if(diff>12)mismatched++;
  }
  return {meanAbsChannelError:+(sum/(n*4)).toFixed(4),maxSumPixelError:+max.toFixed(2),
    pixelsWithTotalErrorAbove12:mismatched,percentPixelsAbove12:+(100*mismatched/n).toFixed(3),
    exactOrNear:sum/(n*4)<=3 && mismatched/n<0.03};
}
function saveValidated(name,buf){fs.mkdirSync(output,{recursive:true});const tmp=path.join(output,name+'.partial');
  fs.writeFileSync(tmp,buf);fs.renameSync(tmp,path.join(output,name));return {sha256:crypto.createHash('sha256').update(buf).digest('hex'),bytes:buf.length};}
async function main(){
  await connect();
  let state=await readState();
  originalOpen=state.url.includes('#/base/main-menu');
  if (!originalOpen) {
    if (!allowShow) throw Error('OSC Main Menu is not open; run with --show-if-hidden to use native /show and restore /hide');
    const res=await fetch('http://127.0.0.1:59013/show');
    if(!res.ok)throw Error('Native OSC /show failed status '+res.status);
    didShow=true;
    for(let i=0;i<35;i++){await sleep(200);state=await readState();
      if(state.url.includes('#/base/main-menu')&&state.hasTop&&state.hasMenu&&state.hasBg)break;}
    if(!state.url.includes('#/base/main-menu'))throw Error('Native OSC /show did not open Main Menu');
    await sleep(250);
  }
  if(!(state.hasTop&&state.hasMenu&&state.hasBg))throw Error('Required NVIDIA UI DOM elements absent');
  const screenshot=await capture(), original=decode(screenshot);
  let origStats=stats(original);
  if(origStats.nonTransparentPixels===0)throw Error('Original CEF surface is fully transparent. Refusing empty export');
  const names=['main-menu','bg','osc-topbar'], bytes={},images={},metrics={};
  try {
    for(const name of names){await putStyle(name);
      let now=await readState();if(!now.url.includes('#/base/main-menu'))throw Error('User changed OSC route; export aborted');
      const png=await capture(),pic=decode(png);
      if(pic.w!==original.w||pic.h!==original.h)throw Error('Canvas size changed on '+name);
      const st=stats(pic);
      if(st.nonTransparentPixels===0)throw Error('CEF returned EMPTY '+name+' layer');
      if(name!=='bg'&&st.fullyTransparentPixels===0)throw Error('No transparent area in '+name+' layer');
      bytes[name]=png;images[name]=pic;metrics[name]=st;
      console.log('[CAPTURE]',name,JSON.stringify(st));
    }
  } finally {await cleanupStyle();}
  const qa=compositeQA(original,[images.bg,images['main-menu'],images['osc-topbar']]);
  fs.mkdirSync(output,{recursive:true});
  const qaDir=path.join(output,'_verification');fs.mkdirSync(qaDir,{recursive:true});
  fs.writeFileSync(path.join(qaDir,'original-cef.png'),screenshot);
  const saved={};
  for(const name of names){
    const file=name+'.png';
    const full=path.join(output,file);
    if(fs.existsSync(full))fs.copyFileSync(full,path.join(qaDir,name+'-previous-'+Date.now()+'.png'));
    saved[file]={...saveValidated(file,bytes[name]),...metrics[name],offset:{x:0,y:0}};
  }
  const manifest={
    format:'ShadowPlay NEXT OSC CEF ARGB layers v1',
    createdAt:new Date().toISOString(),target:'AORUS-DESKTOP',
    source:{exe:'NVIDIA OSC.exe',url:'http://localhost:59011/index.html#/base/main-menu',
      renderer:'live NVIDIA OSC CEF 73 OSR GPU surface',method:'CEF renderer-surface PNG after DOM element isolation BEFORE composition',
      capture:'Chrome DevTools Page.captureScreenshot fromSurface (CEF only; no desktop pixels)',crop:false,aiGenerated:false},
    canvas:{pixelWidth:original.w,pixelHeight:original.h,cssWidth:state.cssWidth,cssHeight:state.cssHeight,deviceScaleFactor:state.dsf,
      coordinateSystem:'shared full-canvas top-left',pixelFormat:'PNG RGBA 8-bit x4 = 32-bit',alphaEncoding:'straight/unassociated',
      cefGpuInput:'D3D11 shared BGRA; Chromium PNG encoder outputs straight RGBA (no reinterpretation of BGRA bytes)'},
    layerOrder:['bg.png','main-menu.png','osc-topbar.png'],layers:saved,
    domSelectors:{'bg':'#nv-osc-background','main-menu':'.main-menu-container','osc-topbar':'nv-osc-top-bar'},
    cssPositions:{'bg':state.bgRect,'main-menu':state.menuRect,'osc-topbar':state.topRect},
    backgroundState:{className:state.bgMode,opacity:state.bgOpacity},
    verification:{original:origStats,composite:qa,
      noDesktopReadback:true,productionFilesUnchanged:true,productionRestart:false,
      caveat:'Exact compositing depends on ancestor styling and browser blend effects; see composite error metric.'}
  };
  fs.writeFileSync(path.join(output,'layer-manifest.json'),JSON.stringify(manifest,null,2)+'\n');
  console.log('[OUTPUT]',output);console.log('[COMPOSITE]',JSON.stringify(qa));
  if(!qa.exactOrNear)console.warn('[QA WARNING] Recomposition differs from live CEF original; inspect effects before publishing');
}
if(require.main===module){
  main().catch(e=>{console.error('[ERROR]',e.stack||e.message);process.exitCode=1})
  .finally(async()=>{
    await cleanupStyle().catch(()=>{});
    if(didShow){try{const r=await fetch('http://127.0.0.1:59013/hide');console.log('[RESTORE] Native /hide',r.status)}catch(e){console.error('[RESTORE WARNING] Could not restore OSC hidden state:',e.message)}}
    if(ws)ws.close();
  });
}
module.exports={decode,stats,compositeQA};
