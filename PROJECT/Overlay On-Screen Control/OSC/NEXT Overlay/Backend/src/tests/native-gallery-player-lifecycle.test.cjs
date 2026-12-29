
'use strict';
const assert=require('node:assert/strict'),fs=require('node:fs');
const raw=fs.readFileSync(process.argv[2],'utf8');
const block=raw.slice(raw.indexOf('function start(video, filename)'),raw.indexOf('  function scan(node)'));
let pending=[],revoked=[],abortSignals=[];
class FakeURL extends URL {
 static createObjectURL(){return 'blob:owned-segment'}
 static revokeObjectURL(x){revoked.push(x)}
}
class FakeMediaSource {
 static isTypeSupported(){return true}
 addEventListener(){}
 removeEventListener(){}
}
const context={window:{AbortController,MediaSource:FakeMediaSource},URL:FakeURL,MediaSource:FakeMediaSource,AbortController,Event,location:{href:'http://127.0.0.1:59014/next-overlay/osc/index.html'},document:{documentElement:{contains:()=>true}},fetch:(url,opts)=>new Promise((resolve,reject)=>{pending.push({url:String(url),resolve,reject});abortSignals.push(opts?.signal)}),console:{error(){}}};
const v={attrs:{src:'file:A.mp4'},loadCount:0,pauseCount:0,tagName:'VIDEO',getAttribute(k){return this.attrs[k]??null},removeAttribute(k){delete this.attrs[k]},get src(){return this.attrs.src},set src(x){this.attrs.src=x},canPlayType(){return this.direct?'probably':''},load(){this.loadCount++},pause(){this.pauseCount++},addEventListener(){},removeEventListener(){},dispatchEvent(){}};
const methods=new Function(...Object.keys(context),'filePath',block+';return {start,rewrite}')(...Object.values(context),s=>s?.startsWith('file:')?s.slice(5):null);
async function flush(){await new Promise(r=>setImmediate(r))}
(async()=>{
methods.start(v,'A.mp4'); const first=v.__nvSegmentPlayback;assert(pending.length===1&&abortSignals[0]&&!abortSignals[0].aborted);
v.attrs.src='file:B.mp4';methods.rewrite(v);assert(first.disposed);assert(abortSignals[0].aborted,'switch aborts metadata request');assert.equal(v.__nvSegmentPlayback.file,'B.mp4');
pending[1].resolve({ok:true,json:async()=>({duration:40,segmentDuration:2,audio:false})});await flush();
assert.equal(v.src,'blob:owned-segment');const second=v.__nvSegmentPlayback;
v.attrs.src='file:C.mp4';v.direct=true;methods.rewrite(v);assert(second.disposed,'direct clip disposes previous fallback');assert.equal(v.src,'file:C.mp4');assert.deepEqual(revoked,['blob:owned-segment']);
v.direct=false;methods.start(v,'D.mp4');pending[2].resolve({ok:true,json:async()=>({duration:40,segmentDuration:2,audio:false})});await flush();assert.equal(v.src,'blob:owned-segment');v.__nvSegmentPlayback.dispose();assert.equal(v.attrs.src,undefined);assert(v.pauseCount>0);assert(v.loadCount>=2);
console.log('PASS: metadata cancelled, direct switch releases old stream without clobbering new src, detached blob revoked');
const a=raw.indexOf('    function bufferedAt(buffer, time)'),b=raw.indexOf('    function cancelPending()',a);const funcs=raw.slice(a,b);
function buf(rs){return {ranges:rs,removed:[],get buffered(){return{length:this.ranges.length,start:i=>this.ranges[i][0],end:i=>this.ranges[i][1]}},remove(s,e){this.removed.push([s,e]);this.ranges=this.ranges.flatMap(([a,b])=>b<=s||a>=e?[[a,b]]:[[a,Math.min(s,b)],[Math.max(e,a),b]].filter(x=>x[0]<x[1]))}}}
const video={currentTime:100},info={duration:500,segmentDuration:2};const vb=buf([[0,2],[98,102],[400,402]]),ab=buf([[0,2],[98,102],[400,402]]);const appended={0:true,98:true,400:true};
const h=new Function('video','info','videoBuffer','audioBuffer','appended','fail',funcs+';return {trimOutsideWindow,currentSegment,mediaBufferedAt}')(video,info,vb,ab,appended,e=>{throw e});
assert(h.trimOutsideWindow(100));assert.deepEqual(vb.removed[0],[0,92]);assert(h.trimOutsideWindow(100));assert.deepEqual(vb.removed[1],[108,500]);assert(h.mediaBufferedAt(100));assert(!appended[0]&&!appended[400]&&appended[98]);
video.currentTime=500;assert.equal(h.currentSegment(),498);
const audioMissing=buf([[0,2]]),hh=new Function('video','info','videoBuffer','audioBuffer','appended','fail',funcs+';return {trimOutsideWindow,mediaBufferedAt}')(video,info,buf([[0,2],[98,102]]),audioMissing,{},e=>{throw e});assert.equal(hh.mediaBufferedAt(100),false);assert.equal(hh.trimOutsideWindow(100),false,'seek must get both tracks before trimming');
console.log('PASS: bounded seek window, distant buffers evicted, active frame preserved, audio/video both required');
})().catch(e=>{console.error(e);process.exitCode=1});

const gate=raw.match(/if \(\(video\.paused && !video\.seeking && video\.readyState >= 2\) \|\| end - time > 4\) return;/);
assert(gate,'paused seek must allow decoder lookahead at a segment boundary');
const hold=new Function('video','end','time','return (video.paused && !video.seeking && video.readyState>=2)||end-time>4');
assert.equal(hold({paused:true,seeking:true,readyState:1},8,7.826),false);
assert.equal(hold({paused:true,seeking:false,readyState:4},8,7.826),true);
console.log('PASS: paused seek still pumps near boundary, normal paused preview does not preload');