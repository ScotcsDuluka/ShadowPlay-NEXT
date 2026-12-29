'use strict';
const assert=require('node:assert/strict'),fs=require('node:fs'),path=require('node:path'),os=require('node:os'),{pathToFileURL}=require('node:url'),{execFileSync}=require('node:child_process');
const root=process.argv[2]||path.resolve(__dirname,'..','..','..');
const browser=process.argv[3];
let source=fs.readFileSync(path.join(root,'Frontend/osc/main.497d57969ef1c036.js'),'utf8');
const edits=[];require(path.join(root,'Backend/src/Module/NativeUI/native-gallery-contract.cjs'))((n,f,t)=>edits.push({n,f,t}));
for(const e of edits){assert.equal(source.split(e.f).length-1,1,e.n);source=source.replace(e.f,()=>e.t)}
const selector='selectors:[["nv-virtual-grid-container"]]';
const begin=source.indexOf('styles:[',source.indexOf(selector))+7;
const end=source.indexOf('"]})',begin)+2;
const css=JSON.parse(source.slice(begin,end)).join('\n').replaceAll('%COMP%','fixture');
const divider=source.match(/\.mat-divider\{[^}]+\}/)[0];
const attr='_ngcontent-fixture';
const counts=[1,2,1,3,1,1,2,1];
const thumb=116,gap=5,rowHeight=thumb+gap;
const card='<div class="card"></div>';
function line(){return '<mat-divider class="mat-divider folder-divider" '+attr+'></mat-divider>'}
function header(i,sticky=false){return '<div '+attr+' class="'+(sticky?'divider-sticky ':'')+(i?'divider-pad-chunk':'divider-pad')+'">'+(sticky?'Date '+i:' ')+'</div>'}
const rows=counts.map((n,i)=>'<div class="group" data-group="'+i+'"><div class="head">'+header(i)+(i===0?line():'')+line()+'</div>'+Array.from({length:n},()=>'<div class="row" style="margin-bottom:'+gap+'px"><div class="cards">'+card+card+'</div>'+line()+'</div>').join('')+'</div>').join('');
const labels=counts.map((n,i)=>'<div class="label-group">'+header(i,true)+'<div style="height:'+(n*rowHeight)+'px"></div></div>').join('');
const html='<!doctype html><meta charset="utf-8"><style>body{margin:0;background:#191919;color:#fff}igo-gallery{display:block;position:relative;width:480px}.card{width:116px;height:116px;box-sizing:border-box;border:2px solid #76b900}.cards{display:flex;gap:5px}.labels{top:0;left:0}.divider-sticky{background:#191919}'+divider+css+'</style><igo-gallery><div class="groups">'+rows+'</div><div '+attr+' class="labels">'+labels+'</div></igo-gallery><pre id="result"></pre><script>const g=[...document.querySelectorAll(".group")],l=[...document.querySelectorAll(".label-group")];const r=g.map((x,i)=>({index:i,header:x.querySelector(".head").getBoundingClientRect().top,label:l[i].getBoundingClientRect().top,cardBottom:[...x.querySelectorAll(".card")].at(-1).getBoundingClientRect().bottom,nextLabel:i+1<l.length?l[i+1].getBoundingClientRect().top:null,firstCardTop:x.querySelector(".card").getBoundingClientRect().top,labelBottom:l[i].firstElementChild.getBoundingClientRect().bottom}));document.querySelector("#result").textContent=JSON.stringify(r)</script>';
if(!browser){assert(css.includes('igo-gallery')&&css.includes('folder-divider'), 'Gallery-scoped layout rule is missing');console.log('PASS: Gallery-scoped row geometry rule present (pass browser path for DOM geometry test)');process.exit(0)}
(async()=>{
 const tmp=fs.mkdtempSync(path.join(os.tmpdir(),'next-gallery-geometry-'));
 let proc,ws;
 try{
  const fixture=path.join(tmp,'fixture.html'),profile=path.join(tmp,'profile');fs.writeFileSync(fixture,html);fs.mkdirSync(profile);
  proc=require('node:child_process').spawn(browser,['--headless=new','--disable-gpu','--no-first-run','--no-default-browser-check','--disable-background-networking','--disable-extensions','--remote-debugging-port=0','--user-data-dir='+profile,pathToFileURL(fixture).href],{stdio:'ignore',windowsHide:true});
  const sleep=ms=>new Promise(r=>setTimeout(r,ms));const portFile=path.join(profile,'DevToolsActivePort');
  for(let i=0;i<100&&!fs.existsSync(portFile);i++)await sleep(100);
  assert(fs.existsSync(portFile),'Temporary browser DevTools endpoint did not start');
  const port=Number(fs.readFileSync(portFile,'utf8').split(/\r?\n/)[0]);assert(port>0&&port<65536);
  const tab=(await (await fetch('http://127.0.0.1:'+port+'/json/list')).json()).find(t=>t.type==='page'&&t.url.startsWith('file:'));assert(tab,'Fixture page missing');
  ws=new WebSocket(tab.webSocketDebuggerUrl);
  await new Promise((resolve,reject)=>{ws.addEventListener('open',resolve,{once:true});ws.addEventListener('error',reject,{once:true})});
  let id=0;
  const call=(method,params={})=>new Promise((resolve,reject)=>{const n=++id;const onMessage=e=>{const x=JSON.parse(e.data);if(x.id===n){ws.removeEventListener('message',onMessage);x.error?reject(Error(JSON.stringify(x.error))):resolve(x.result)}};ws.addEventListener('message',onMessage);ws.send(JSON.stringify({id:n,method,params}))});
  let result;
  for(let i=0;i<50;i++){const response=await call('Runtime.evaluate',{expression:'document.querySelector("#result")?.textContent||""',returnByValue:true});if(response.result.value){result=JSON.parse(response.result.value);break}await sleep(100)}
  assert(result,'Browser geometry missing');console.log(JSON.stringify(result));
  for(const x of result){
   assert(Math.abs(x.header-x.label)<0.1,'Date group '+x.index+' title and row offsets diverge');
   assert(x.labelBottom<=x.firstCardTop+0.1,'Date title overlays first thumbnail');
   assert(x.nextLabel===null||x.nextLabel>=x.cardBottom-0.1,'Next date title covers previous thumbnail');
  }
  console.log('PASS: eight date groups, multi-row sections, no thumbnail clipping or date offset drift');
 }finally{if(ws&&ws.readyState===WebSocket.OPEN){try{ws.send(JSON.stringify({id:99999,method:"Browser.close"}));await new Promise(r=>setTimeout(r,800))}catch{}ws.close()}if(proc&&proc.exitCode===null){proc.kill();await new Promise(r=>setTimeout(r,1000))}try{fs.rmSync(tmp,{recursive:true,force:true,maxRetries:5,retryDelay:250})}catch(e){console.warn('Temporary test profile cleanup:',e.message)}}
})().catch(e=>{console.error(e);process.exitCode=1});