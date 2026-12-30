'use strict';
const {test}=require('node:test'),assert=require('node:assert/strict');
const edits=require('../Module/NativeUI/native-overlay-edits.json').edits;
for(const entry of ['selection','preview']){
 test('reveal '+entry+' preserves exact media path and closes only on success',()=>{
  const e=edits.find(e=>e.label==='native Gallery reveal '+entry);
  const api={Ts:{Common:{Gallery:{GetFileMetadata:{module:'Gallery',method:'GetFileMetadata',persistent:false}}}}};
  const run=new Function('window','I','P',e.replacement.slice(0,-e.anchor.length));
  for(const file of ['C:\\Videos\\Desktop\\clip 1 + 2.mp4','C:\\Videos\\ภาพ, 1.png']){
   let sent=[],closed=0,errors=0,cb;
   const ui={gallerySelection:{fullFilename:file},fullFilename:file,logger:{error(){errors++}},
    telemetryIgo:{sendGalleryOpenedFileLocation(){}},oscDisplayService:{closeOSC(){closed++}},
    bridgeService:{executeCommand(cmd,payload){sent.push([cmd.module,cmd.method,payload.file]);return {subscribe(o){cb=o}}}}};
   const click=()=>run.call(ui,{__CRIMSON_CONFIG__:{nativeStorageReal:true}},api,api);
   click();click();assert.deepEqual(sent,[['Gallery','OpenFileLocation',file]]);assert.equal(closed,0);
   cb.error();assert.equal(errors,1);assert.equal(closed,0);
   click();cb.next({opened:true});cb.complete();assert.equal(closed,1);assert.equal(sent.length,2);
  }
 });
}

const fs=require('node:fs'),vm=require('node:vm');
test('desktop MP4 opens native at source dimensions without segment fetch, disposed on switch',async()=>{
 const js=fs.readFileSync(require.resolve('../Module/NativeUI/dev-playground.js'),'utf8');
 const calls=[],events=[],tasks=[];
 class Media {load(){} get src(){return this.attrs.src} set src(x){this.attrs.src=x}}
 const video=Object.assign(new Media(),{
  tagName:'VIDEO',isConnected:true,attrs:{src:'file:sample.mp4'},volume:0.5,muted:true,autoplay:false,
  getAttribute(k){return this.attrs[k]},removeAttribute(k){delete this.attrs[k]},canPlayType(){return ''},
  getBoundingClientRect(){return {width:840,height:525,top:0,left:0}},closest(){return null},
  querySelectorAll(){return []},dispatchEvent(e){events.push(e.type)}
 });
 const ctx={HTMLMediaElement:Media,Event,Promise,URL,performance,console,document:{hidden:false},
  filePath:s=>s?.startsWith('file:')?s.slice(5):null,clearTimeout(){},setTimeout(f){tasks.push(f);return 1},
  window:{innerWidth:1680,innerHeight:1050,cefQuery(q){let req=JSON.parse(q.request);calls.push(req);
  q.onSuccess(JSON.stringify({ok:true,width:1680,height:1050,ready:true,duration:14.464,firstReadyMs:20,status:1}))}},
  fetch(){throw Error('unexpected transcode')}};
 vm.runInNewContext(js.slice(js.indexOf('var nativeSequence ='),js.indexOf('  function scan(node)'))+';this.run=rewrite',ctx);
 ctx.run(video);await new Promise(r=>setImmediate(r));
 assert.deepEqual(calls.map(c=>c.op),['capability','open','state']);
 assert.equal(calls[1].file,'sample.mp4');assert.equal(video.videoWidth,1680);assert.equal(video.videoHeight,1050);
 assert.ok(events.includes('loadedmetadata'));video.__nvNativePlayback.dispose();assert.equal(calls.at(-1).op,'close');
});
