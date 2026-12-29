// Test-only 50% transparent red source rendered by the SAME OSC CEF. Restores UI.
'use strict';
const fs=require('fs'),path=require('path');
const {decode}=require('./export-cef-layers.cjs');
const sleep=ms=>new Promise(ok=>setTimeout(ok,ms));
(async()=>{let ws,shown=false,styled=false,id=0;const wait=new Map();
try{
 const targets=await(await fetch('http://127.0.0.1:59099/json')).json();
 const target=targets.find(t=>t.type==='page'&&t.url.startsWith('http://localhost:59011/index.html'));
 if(!target)throw Error('CEF target absent');
 ws=new WebSocket(target.webSocketDebuggerUrl);await new Promise(ok=>ws.addEventListener('open',ok,{once:true}));
 ws.addEventListener('message',e=>{const m=JSON.parse(e.data),a=wait.get(m.id);if(a){wait.delete(m.id);a(m.result)}});
 const call=(method,params={})=>new Promise((ok,no)=>{let n=++id;wait.set(n,ok);ws.send(JSON.stringify({id:n,method,params}));setTimeout(()=>{if(wait.has(n)){wait.delete(n);no(Error('timeout '+method))}},7000)});
 const ev=async exp=>(await call('Runtime.evaluate',{expression:exp,returnByValue:true})).result?.value;
 const route=await ev('location.href');
 if(!route.includes('#/base/main-menu')){const r=await fetch('http://127.0.0.1:59013/show');if(!r.ok)throw Error('Native show '+r.status);shown=true;await sleep(600)}
 await ev(`(function(){let s=document.createElement('style');s.id='nv-argb-calibration-style';s.textContent='html,body{background:transparent!important}body *{visibility:hidden!important}#nv-argb-calibration-box{visibility:visible!important;background:rgba(255,0,0,.5)!important}';document.head.appendChild(s);
 let t=document.createElement('div');t.id='nv-argb-calibration-box';t.style.cssText='position:fixed;left:100px;top:100px;width:100px;height:100px;z-index:2147483647;pointer-events:none';document.body.appendChild(t);
 window.__nvArgbCalibCleanup=setTimeout(function(){s.remove();t.remove()},11000);return true})()`);
 styled=true;await sleep(220);
 const result=await call('Page.captureScreenshot',{format:'png',fromSurface:true});
 const png=Buffer.from(result.data,'base64'),image=decode(png),px=Math.floor(125*(image.w/1920)),py=Math.floor(125*(image.h/1200)),idx=(py*image.w+px)*4;
 const rgba=Array.from(image.rgba.subarray(idx,idx+4));
 const encoding=rgba[0]>200 && rgba[3]<160?'straight':(rgba[0]>=110&&rgba[0]<160&&rgba[3]>=110&&rgba[3]<160?'premultiplied':'unknown');
 console.log(JSON.stringify({sampleCss:[125,125],samplePhysical:[px,py],rgba,encoding,expectedStraight:[255,0,0,128],expectedPremult:[128,0,0,128]}));
 const output=path.resolve(process.argv[2]||path.resolve(__dirname,'../../../../../build_test/OSC-Layers'));
 const dir=path.join(output,'_verification');fs.mkdirSync(dir,{recursive:true});
 fs.writeFileSync(path.join(dir,'alpha-calibration.json'),JSON.stringify({rgba,encoding,expectedStraight:[255,0,0,128]},null,2)+'\n');
 if(encoding==='unknown')process.exitCode=2;
}finally{
 if(ws && styled){try{ws.send(JSON.stringify({id:++id,method:'Runtime.evaluate',params:{expression:`(function(){clearTimeout(window.__nvArgbCalibCleanup);let a=document.getElementById('nv-argb-calibration-style');if(a)a.remove();let b=document.getElementById('nv-argb-calibration-box');if(b)b.remove();return true})()`}}));await sleep(140)}catch{}}
 if(shown){try{console.log('restore /hide:',(await fetch('http://127.0.0.1:59013/hide')).status)}catch(e){console.error('Could not restore:',e)}}
 ws?.close();
 }
})().catch(e=>{console.error(e.stack||e.message);process.exitCode=1});
