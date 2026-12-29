'use strict';
const fs=require('fs'),path=require('path'),{spawn,spawnSync}=require('child_process'),assert=require('assert/strict');
assert.equal(process.argv.length,4,'usage: node Run-ClearedMic.cjs <evidence-root> --cleared-mic-two-runs');
assert.equal(process.argv[3],'--cleared-mic-two-runs','explicit video and microphone scope required');
const ev=fs.realpathSync(process.argv[2]),selection=JSON.parse(fs.readFileSync(path.join(ev,'mic-selection.json')));
assert.equal(selection.micName,'Microphone (Realtek(R) Audio)');assert.equal(selection.durationMs,3000);assert.equal(selection.faultAfterMs,1000);
assert.equal(selection.target.output,0);assert.equal(selection.target.width,1680);assert.equal(selection.target.height,1050);assert.equal(selection.target.rotation,1);
const run=fs.mkdtempSync(path.join(ev,'mic-scene-')),exe=path.join(ev,'Duluka-Capture-LiveTest.exe');
const scenePlan=path.join(run,'scene-plan.json');fs.writeFileSync(scenePlan,JSON.stringify(selection.target));
const faultDir=path.join(run,'fault'),goodDir=path.join(run,'reopened');
function plan(dir,fault){return {target:selection.target,durationMs:selection.durationMs,output:dir,systemEndpoint:null,micEndpoint:selection.micEndpoint,ownedScene:true,micFaultAfterMs:fault};}
const p1=path.join(run,'fault-plan.json'),p2=path.join(run,'reopen-plan.json');
fs.writeFileSync(p1,JSON.stringify(plan(faultDir,selection.faultAfterMs)));fs.writeFileSync(p2,JSON.stringify(plan(goodDir,null)));
for(const p of [p1,p2]){
  const pre=spawnSync(exe,['--preflight',p],{windowsHide:true,encoding:'utf8',timeout:10000});
  assert.equal(pre.status,0,pre.stderr);assert.equal(JSON.parse(pre.stdout).eligible,true);
}
const sleep=ms=>new Promise(r=>setTimeout(r,ms));
let scene,current;
function unsafe(){return !scene||scene.exitCode!==null||fs.existsSync(path.join(run,'unsafe.flag'))||fs.existsSync(path.join(run,'error.flag'))}
async function runOne(planFile,label){
  assert.ok(!unsafe(),'owned scene not foreground');
  const child=spawn(exe,['--run-cleared-scene',planFile,'--audio-cleared'],{cwd:run,windowsHide:true,stdio:['ignore','pipe','pipe']});current=child;let out='',err='';
  child.stdout.on('data',b=>out+=b);child.stderr.on('data',b=>err+=b);
  const end=Date.now()+10000;
  while(child.exitCode===null){
    if(unsafe()||Date.now()>=end){child.kill();throw Error('owned scene lost or test timed out');}
    await sleep(35);
  }
  fs.writeFileSync(path.join(run,label+'-stdout.json'),out);fs.writeFileSync(path.join(run,label+'-stderr.log'),err);current=null;
  assert.equal(child.exitCode,0,err);assert.ok(!unsafe());return JSON.parse(out.trim());
}
async function main(){
 try{
  scene=spawn(path.join(ev,'OwnedScene.exe'),[scenePlan,run],{windowsHide:false,stdio:'ignore'});
  const until=Date.now()+10000;
  while(!fs.existsSync(path.join(run,'ready.flag'))){assert.ok(Date.now()<until&&!unsafe());await sleep(35)}
  const fault=await runOne(p1,'fault');
  assert.equal(fault.outcome,'Failed');assert.equal(fault.recordingPublished,false);assert.ok(fault.micValidPackets>=9);assert.ok(!fs.existsSync(path.join(faultDir,'recording.mp4')));
  console.log('Mic endpoint stop test failed closed after',fault.captureElapsedMs,'ms; no Saved media');
  const good=await runOne(p2,'reopened');
  assert.ok(good.mediaVerified&&good.sceneVerified&&good.sessionId!==fault.sessionId);
  assert.equal(good.realFrames,good.decodedFrames);assert.ok(good.sceneHits.every(x=>x>0)&&good.sceneHits.reduce((a,b)=>a+b,0)===good.decodedFrames);
  assert.equal(good.audioEnds100ns.length,1);const skew=Math.abs(good.audioEnds100ns[0]-good.videoEnd100ns)/10000;assert.ok(skew<=40);
  assert.ok(fs.existsSync(path.join(goodDir,'recording.mp4')));
  fs.writeFileSync(path.join(run,'mic-proof.json'),JSON.stringify({fault,good,skewMs:skew,exactMic:selection.micName,systemOff:true,noRepeat:true},null,2));
  console.log('PASS same physical microphone reopened fresh session:',good.decodedFrames,'frames, 1 mic track, A/V skew',skew,'ms; no system sound',run);
 }finally{
  if(current&&current.exitCode===null)current.kill();
  if(scene){fs.writeFileSync(path.join(run,'close.flag'),'stop');await sleep(200);if(scene.exitCode===null)scene.kill()}
 }
}
main().catch(e=>{console.error(e.stack);process.exitCode=1});