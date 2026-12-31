'use strict';
const fs=require('fs'),path=require('path'),{spawn}=require('child_process'),assert=require('assert/strict');
assert.ok([6,8].includes(process.argv.length),'usage: node Test-DesktopGalleryRestart.cjs <evidence-root> <backend-fixture.exe> <gateway-fixture.exe> <existing-live-run-dir>');
const ev=fs.realpathSync(process.argv[2]),run=fs.realpathSync(process.argv[5]);
assert.ok(path.dirname(run).toLowerCase()===ev.toLowerCase()&&path.basename(run).startsWith('live-scene-'),'only an existing isolated owned scene run is accepted');
assert.equal(fs.realpathSync(process.argv[4]).toLowerCase(),fs.realpathSync(path.join(ev,'P17-TEST','NEXT Container','NEXT Container User.exe')).toLowerCase(),'Gateway must be the isolated TEST fixture');
const backendFixture=fs.realpathSync(process.argv[3]);
assert.ok(backendFixture.toLowerCase().startsWith(ev.toLowerCase()+path.sep)&&fs.existsSync(path.join(path.dirname(backendFixture),'GalleryProvider','NEXT Gallery Provider.exe')),'Backend requires its isolated authentic OSC Gallery provider');
const proof=JSON.parse(fs.readFileSync(path.join(run,'live-proof.json')));
assert.equal(proof.reply.data.reason,'verified_desktop_test');
const pkg=path.join(ev,'P17-TEST','NEXT Capture'),data=path.join(run,'data'),test=fs.mkdtempSync(path.join(ev,'gallery-restart-'));
const mediaRoot=path.dirname(path.dirname(proof.receipt.data.path));assert.ok(path.resolve(mediaRoot).toLowerCase().startsWith(path.resolve(data).toLowerCase()+path.sep));
const env={...process.env,SHADOWPLAY_NEXT_DATA:data,NEXT_CAPTURE_GALLERY_TEST:'1',LOCALAPPDATA:path.join(test,'local')};
fs.mkdirSync(env.LOCALAPPDATA,{recursive:true});const tokenFile=path.join(test,'token.txt');fs.writeFileSync(tokenFile,'a'.repeat(64));env.NEXT_OVERLAY_CONTROL_TOKEN_FILE=tokenFile;
const children=[];const sleep=ms=>new Promise(r=>setTimeout(r,ms));const origin=p=>'http://127.0.0.1:'+p;
function launch(exe,args,extra={}){
 const p=spawn(exe,args,{env:{...env,...extra},cwd:test,windowsHide:true});p.output='';children.push(p);p.on('error',e=>{p.output+=String(e);p.spawnError=e});
 for(const stream of [p.stdout,p.stderr])stream.on('data',b=>{p.output+=b.toString();fs.appendFileSync(path.join(test,'hosts.log'),b)});
 return p;
}
async function until(fn,label,ms=10000){const end=Date.now()+ms;while(Date.now()<end){const result=await fn();if(result)return result;for(const c of children)if(c.exitCode!==null||c.spawnError)throw Error('child exit '+c.output);await sleep(80)}throw Error(label);}
async function port(c,n){return Number(await until(()=>c.output.match(new RegExp('P15_'+n+'=(\\d+)'))?.[1],n))}
async function main(){
 try{
  const owner=launch(path.join(pkg,'NEXT Capture.exe'),[]); // not armed, never Start
  const restored=await until(()=>{try{return JSON.parse(owner.output.trim().split(/\r?\n/)[0])}catch{return null}},'owner restore');
  assert.equal(restored.channel,'TEST');assert.equal(restored.canStart,false);assert.equal(restored.recordingState,'Idle');assert.equal(restored.lastResultJobId,proof.reply.data.jobId);
  const backend=launch(process.argv[3],['--exact','tests::p15_backend_host','--ignored','--nocapture'],{NEXT_P15_HOST:'backend'});
  const bp=await port(backend,'BACKEND');
  const gateway=launch(process.argv[4],['--exact','core::api::capture_gateway::tests::p15_gateway_host','--ignored','--nocapture'],{NEXT_P15_HOST:'gateway',NEXT_P17_RECEIPT_ONLY:'1',NEXT_P15_BACKEND_PORT:String(bp),NEXT_P15_RUNTIME:restored.runtimeId});
  const gp=await port(gateway,'GATEWAY');backend.stdin.write(gp+'\n');await until(()=>backend.output.includes('P15_LINKED=1'),'linked');
  async function callGallery(method,body){const r=await fetch(origin(bp)+'/v1/internal/gallery/'+method,{method:'POST',headers:{'Content-Type':'application/json','X-SPN-Overlay-Control':'a'.repeat(64)},body:JSON.stringify(body),signal:AbortSignal.timeout(30000)});return {status:r.status,data:await r.json()};}
  async function cap(command,body){const r=await fetch(origin(gp)+'/v1/capture/request',{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify({requestId:'p17-'+command,command,body})});assert.equal(r.status,200);return r.json();}
  const receipt=await cap('GetGalleryReceipt',{runtimeId:proof.initial.runtimeId,jobId:proof.reply.data.jobId,sessionId:proof.reply.data.sessionId});assert.equal(receipt.status,'Ok');assert.deepEqual(receipt.data.result.verification,proof.reply.data.verification);
  assert.equal((await callGallery('GetRecentUGC',{count:10})).status,409,'unconfigured TEST must fail closed');
  assert.equal((await callGallery('SetSettings',{settings:{path:data}})).status,403,'broad ancestor root must fail');
  const set=await callGallery('SetSettings',{settings:{path:mediaRoot}});assert.equal(set.status,200);assert.equal(set.data.saved,true);
  const recent=await until(async()=>{const r=await callGallery('GetRecentUGC',{count:10});return r.status===200&&r.data.recents?.length===1?r.data.recents[0]:null},'verified desktop card absent');
  assert.equal(recent.path.toLowerCase(),receipt.data.path.toLowerCase());assert.equal(recent.fileSubType,'Manual');
  const thumb=await callGallery('GetThumbnail',{file:recent.path,width:128,height:128});assert.equal(thumb.status,200);assert.equal(thumb.data.id,recent.id);assert.equal(thumb.data.thumbnailCache,'generated');
  const png=Buffer.from(thumb.data.thumbnail.split(',')[1],'base64');assert.equal(png.subarray(0,8).toString('hex'),'89504e470d0a1a0a');assert.equal(png.readUInt32BE(16),128);assert.equal(png.readUInt32BE(20),128);
  fs.writeFileSync(path.join(test,'desktop-native-thumbnail.png'),png);
  const cache=await callGallery('GetThumbnail',{file:recent.path,width:128,height:128});assert.equal(cache.data.thumbnailCache,'memory');assert.equal(cache.data.thumbnail,thumb.data.thumbnail);
  await sleep(1000);
  const es=await (await fetch(origin(bp)+'/events?since=0')).json();
  const notices=es.filter(e=>e.module==='Gallery'&&e.method==='GalleryNotifications').map(e=>JSON.parse(e.text)).filter(e=>e.captureSaved?.unannounced===false);
  assert.equal(notices.length,1);assert.equal(notices[0].captureSaved.ugc.id,recent.id);
  const s=(await (await fetch(origin(gp)+'/v1/capture/status')).json()).snapshot;
  assert.equal(s.recordingState,'Idle');assert.equal(s.canStart,false);assert.equal(s.activeJob,null);
  let cef=null;
  if(process.argv.length===8){
      const cefRunner=require('../../tests/p15/cef-runner.cjs');
      const overlaySource=path.resolve(__dirname,'../../../Overlay On-Screen Control/OSC/NEXT Overlay');
      const overlayRoot=path.join(test,'ShadowPlay NEXT','Overlay On-Screen Control','OSC','NEXT Overlay');
      const shims=path.join(overlayRoot,'Backend','src','Base','Shims');
      fs.mkdirSync(shims,{recursive:true});fs.copyFileSync(path.join(overlaySource,'Backend','src','Base','Shims','crimson-shim.js'),path.join(shims,'crimson-shim.js'));
      cefRunner.stageAssets(overlayRoot,overlaySource);
      const helperFixture=fs.realpathSync(process.argv[6]);
      assert.ok(/^NEXT_Helper-[0-9a-f]+\.exe$/i.test(path.basename(helperFixture)),'only a compiled Helper test fixture is accepted');
      const helper=launch(helperFixture,['--exact','tests::p15_helper_host','--ignored','--nocapture'],{NEXT_P15_HOST:'helper',NEXT_P15_BACKEND_PORT:String(bp)});
      const hp=await port(helper,'HELPER');
      cef=await cefRunner.runCefUi({fixture:path.resolve(process.argv[7]),helperPort:hp,gatewayPort:gp,run:test,launch,galleryRoot:mediaRoot,receiptFile:recent.path});
      assert.ok(cef.receiptUi?.noStart);
  }
  const final={restored,receipt,oneRecent:recent,notices,thumbnail:{width:128,height:128,bytes:png.length,cache:cache.data.thumbnailCache},noStart:true,cef};
  fs.writeFileSync(path.join(test,'gallery-desktop-proof.json'),JSON.stringify(final,null,2));
  console.log('PASS actual Desktop receipt across Capture restart, fresh Gateway/Backend, narrow root denied broad root, one native Gallery card/event with authentic cached PNG. No Start',test);
 }finally{
  for(const p of children.slice(1))p.stdin.end('\n');await sleep(300);
  for(const p of children)if(p.exitCode===null)p.kill();
 }
}
main().catch(e=>{console.error(e.stack);process.exitCode=1});
