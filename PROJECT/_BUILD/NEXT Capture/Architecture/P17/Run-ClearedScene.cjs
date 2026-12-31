'use strict';
const fs=require('fs'),path=require('path'),{spawn,spawnSync}=require('child_process');
const assert=require('assert/strict');
const ev=process.argv[2],pkg=path.join(ev,'P17-TEST','NEXT Capture'); 
assert.equal(process.argv[3],'--cleared-video-only','explicit user-cleared scene required');
const sceneExe=path.join(ev,'OwnedScene.exe'),plan=path.join(ev,'desktop-plan.json');
const scoped=JSON.parse(fs.readFileSync(plan,'utf8'));assert.equal(scoped.output,0);assert.equal(scoped.width,1680);assert.equal(scoped.height,1050);assert.equal(scoped.durationMs,3000);if(scoped.recreateAfterFrames!==undefined)assert.ok(Number.isInteger(scoped.recreateAfterFrames)&&scoped.recreateAfterFrames>=5&&scoped.recreateAfterFrames<=30);
const run=fs.mkdtempSync(path.join(ev,'live-scene-'));const data=path.join(run,'data');fs.mkdirSync(data);
const scopeEnv={...process.env,SHADOWPLAY_NEXT_DATA:data};
delete scopeEnv.DULUKA_DESKTOP_TEST_SCOPE;
const sleep=ms=>new Promise(r=>setTimeout(r,ms));
let ctrl,scene,job,started=false,terminal=false;const events=[];
function cli(args,allowError=false){
 const r=spawnSync(path.join(pkg,'NEXT-Capture-CLI.exe'),args,{env:scopeEnv,windowsHide:true,timeout:4000,encoding:'utf8'});
 if(r.error)throw r.error;const reply=JSON.parse(r.stdout.trim());if(!allowError)assert.equal(r.status,0,JSON.stringify(reply));return reply;
}
function child(exe,args,env,visible){
 const p=spawn(exe,args,{env,windowsHide:!visible,stdio:['ignore','pipe','pipe']});
 p.stdout.on('data',b=>fs.appendFileSync(path.join(run,path.basename(exe)+'.out'),b));
 p.stderr.on('data',b=>fs.appendFileSync(path.join(run,path.basename(exe)+'.err'),b));
 return p;
}
async function wait(fn,ms,label){const until=Date.now()+ms;while(Date.now()<until){let value=fn();if(value)return value;await sleep(40)}throw Error(label);}
async function main(){
 console.log('P17 controlled live TEST',run);
 try{
  ctrl=child(path.join(pkg,'NEXT Capture.exe'),['--desktop-test-engine',plan,'--cleared-video-only'],scopeEnv,false);
  const initial=await wait(()=>{if(ctrl.exitCode!==null)throw Error('controller exited before arm');const p=path.join(run,'NEXT Capture.exe.out');if(!fs.existsSync(p))return;try{return JSON.parse(fs.readFileSync(p,'utf8').trim())}catch{return}},15000,'controller did not arm');
  assert.equal(initial.channel,'TEST');assert.equal(initial.canStart,true);assert.equal(initial.recordingState,'Idle');
  scene=child(sceneExe,[plan,run],scopeEnv,true);
  await wait(()=>{if(scene.exitCode!==null||fs.existsSync(path.join(run,'error.flag')))throw Error('owned scene failed exact display');return fs.existsSync(path.join(run,'ready.flag'))&&!fs.existsSync(path.join(run,'unsafe.flag'));},10000,'exact foreground scene not ready');
  console.log('Owned fullscreen bars confirmed on selected physical monitor; beginning the single approved 3s video-only job.');
  const result=cli(['start']);assert.equal(result.status,'Accepted');job=result.data.jobId;started=true;
  const end=Date.now()+12000;
  let unsafe=false,reply;
  while(Date.now()<end){
   if(scene.exitCode!==null||fs.existsSync(path.join(run,'unsafe.flag'))){
    unsafe=true;
    if(!terminal){try{cli(['stop',job],true)}catch{}}
   }
   const s=cli(['status']);events.push({state:s.data.recordingState,job:s.data.activeJob?.jobId,source:s.data.activeJob?.source,canStart:s.data.canStart});
   reply=cli(['result',job],true);
   if(reply.status==='Ok'){terminal=true;break}
   await sleep(55);
  }
  assert.ok(terminal,'desktop result timeout');fs.writeFileSync(path.join(run,'desktop-terminal.json'),JSON.stringify(reply,null,2));
  assert.ok(!unsafe,'scene lost foreground');
  assert.equal(reply.data.outcome,'Saved',JSON.stringify(reply));
  assert.equal(reply.data.source,'Desktop');
  const v=reply.data.verification;assert.equal(v.audioTracks,0);if(scoped.recreateAfterFrames!==undefined)assert.equal(v.sourceRecreations,1);assert.equal(v.decodedFrames,v.expectedFrames);
  assert.ok(v.sceneHits.every(n=>n>0)&&v.sceneHits[0]+v.sceneHits[1]===v.decodedFrames);
  const next=cli(['status']);assert.equal(next.data.canStart,false,'one-shot consumed');assert.equal(next.data.activeJob,null);
  const receipt=cli(['gallery-receipt',initial.runtimeId,job,reply.data.sessionId]);assert.equal(receipt.status,'Ok');assert.equal(receipt.data.result.source,'Desktop');
  assert.ok(path.resolve(receipt.data.path).toLowerCase().startsWith(path.resolve(data).toLowerCase()+path.sep));
  assert.equal(path.basename(receipt.data.path),'recording.mp4');assert.equal(fs.statSync(receipt.data.path).size,receipt.data.mediaIdentity.sizeBytes);
  fs.writeFileSync(path.join(run,'live-proof.json'),JSON.stringify({initial,events,reply,receipt,oneShotConsumed:true},null,2));
  console.log('PASS: desktop',v.decodedFrames,'decoded frames; owned marker variants',v.sceneHits,'audio tracks',v.audioTracks,'duration',reply.data.outputs[0].durationMs,'ms');
 }finally{
  if(started&&!terminal&&job){try{cli(['stop',job],true)}catch{};await sleep(400)}
  if(ctrl&&ctrl.exitCode===null){ctrl.kill();await sleep(150)}
  if(scene){fs.writeFileSync(path.join(run,'close.flag'),'stop');await sleep(250);if(scene.exitCode===null)scene.kill()}
  fs.writeFileSync(path.join(run,'state-events.json'),JSON.stringify(events,null,2));
 }
}
main().catch(e=>{console.error(e.stack);process.exitCode=1});
