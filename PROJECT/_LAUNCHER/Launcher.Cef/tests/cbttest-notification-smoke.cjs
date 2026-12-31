'use strict';
const assert=require('node:assert/strict'),fs=require('node:fs'),path=require('node:path');
const {chromium}=require(process.env.LOCALAPPDATA+'/npm-cache/_npx/a1722018f28f9df2/node_modules/playwright-core');
const output=process.argv[2]||process.env.NEXT_LAUNCHER_CANDIDATE;
if(!output||!fs.existsSync(path.join(output,'desktop.js')))throw Error('generated Launcher WWW required');
const granted={channel:'CBTTEST',accessGranted:true,grantId:'fixture_grant_A',notificationShown:false};
const signed={enabled:true,state:'signed_in',verified:true,profile:{accountId:'fixture_account_A',source:'duluka',profile:{displayName:'Fixture A'}}};
const signedB={...signed,profile:{...signed.profile,accountId:'fixture_account_B',profile:{displayName:'Fixture B'}}};
const anonymous={enabled:true,state:'signed_out',verified:false};
const pending={enabled:true,state:'waiting',verified:false};
const denied={channel:'CBTTEST',accessGranted:false,notificationShown:false};
const wait=ms=>new Promise(r=>setTimeout(r,ms));
(async()=>{
 const browser=await chromium.launch({channel:'chrome',headless:true});
 try{
  async function make(scenario){
   const p=await browser.newPage({viewport:{width:1280,height:800},serviceWorkers:'block'});p.setDefaultTimeout(15000);
   const errors=[],network=[];p.on('pageerror',e=>errors.push(e.message));
   await p.addInitScript(s=>{
    window.fixture={account:s.account,grant:s.grant,language:s.language||'en-US',calls:[],ackFail:s.ackFail||false,ackDelay:s.ackDelay||35,grantDelay:s.grantDelay||20};
    window.cefQuery=({request,onSuccess,onFailure})=>{
     const q=JSON.parse(request),f=window.fixture;f.calls.push(q);let response={ok:true},delay=20;
     if(q.command==='LAUNCHER_GET_VERSION_STATUS')response=q.channel==='CBTTEST'&&f.grant.accessGranted===true?{ok:true,channel:q.channel,version:'4.10.1001.1',accessGranted:true,installed:false,packageReady:true,setupReady:true}:{ok:false};
     if(q.command==='LAUNCHER_GET_INSTALLED_BUILD_PRESENCE')response={ok:true,presence:'absent'};
     if(q.command==='LAUNCHER_GET_STATE')response={overlayEnabled:false,overlayUi:'next',overlayApi:{ready:true}};
     if(q.command==='LAUNCHER_GET_THEME')response={value:'dark'};
     if(q.command==='LAUNCHER_GET_LANGUAGE')response={language:f.language};
     if(q.command==='LAUNCHER_GET_UPDATE_NOTIFICATIONS')response={ok:true,enabled:false};
     if(q.command==='LAUNCHER_GET_DIAGNOSTICS')response={available:false,enabled:false};
     if(q.command==='LAUNCHER_GET_CBT1_PUBLIC_STATUS')response={ok:true,accepting:true,phase:'open'};
     if(q.command==='LAUNCHER_ACCOUNT_COMMAND'){
      if(q.action==='status')response=f.failStatus?{ok:false,error:'fixture transient'}:{ok:true,body:f.account};
      if(q.action==='cbttest_status'){delay=f.grantDelay;response={ok:true,body:f.grant};}
      if(q.action==='cbttest_notification_shown'){delay=f.ackDelay;response=f.ackFail?{ok:false,error:'fixture_ack_fail'}:{ok:true,body:{channel:'CBTTEST',grantId:q.payload.grantId,notificationShown:true}};}
      if(q.action==='cbt_status')response={ok:true,body:{status:'not_applied'}};
      if(q.action==='profile_media')response={ok:true,body:{avatar:null,banner:null}};
      if(q.action==='profile_motion')response={ok:true,body:{motion:null}};
     }
     setTimeout(()=>onSuccess(JSON.stringify(response)),delay);
    };
   },scenario);
   await p.route('**/*',r=>{const u=new URL(r.request().url());if(u.origin!=='https://local.invalid'){network.push(u.origin);return r.abort()}const rel=decodeURIComponent(u.pathname.slice(1))||'index.html';if(rel.includes('..')||rel.includes(':'))return r.abort();const f=path.join(output,rel);return fs.existsSync(f)&&fs.statSync(f).isFile()?r.fulfill({path:f}):r.abort()});
   await p.goto('https://local.invalid/',{waitUntil:'domcontentloaded'});
   await p.waitForFunction(()=>fixture.calls.some(c=>c.command==='LAUNCHER_ACCOUNT_COMMAND'&&c.action==='status'));
   return {p,errors,network,async finish(){assert.deepEqual(errors,[],'page errors');assert.deepEqual(network,[],'no outside network');await p.close()}};
  }
  const notice=p=>p.locator('next-native-cbttest-notice');
  const count=(p,action)=>p.evaluate(action=>fixture.calls.filter(x=>x.command==='LAUNCHER_ACCOUNT_COMMAND'&&x.action===action).length,action);
  const waitCheck=p=>p.waitForFunction(()=>fixture.calls.some(c=>c.action==='cbttest_status'));
  const assertAbsent=async(name,account,grant,shouldCheck)=>{
   const x=await make({account,grant});try{if(shouldCheck)await waitCheck(x.p);await wait(550);assert.equal(await notice(x.p).count(),0,name);assert.equal(await count(x.p,'cbttest_status'),shouldCheck?1:0,name);assert.equal(await count(x.p,'cbttest_notification_shown'),0,name);console.log('PASS',name)}finally{await x.finish()}
  };
  async function staleGrant(){
   const x=await make({account:signed,grant:granted,grantDelay:900});try{
    await waitCheck(x.p);await x.p.evaluate(({signedB,denied})=>{fixture.account=signedB;fixture.grant=denied},{signedB,denied});
    await x.p.waitForFunction(()=>fixture.calls.filter(c=>c.action==='cbttest_status').length===2);
    await wait(1300);assert.equal(await notice(x.p).count(),0);assert.equal(await count(x.p,'cbttest_notification_shown'),0);
    console.log('PASS delayed grant + account switch before render');
   }finally{await x.finish()}
  }
  if(process.env.NEXT_NOTICE_POLL_ONLY==='1'){
   const x=await make({account:signed,grant:denied});try{await waitCheck(x.p);await wait(250);const initial=await count(x.p,'cbttest_status');const start=Date.now();await x.p.evaluate(granted=>{fixture.grant=granted;},granted);await notice(x.p).waitFor({state:'visible',timeout:25000});const elapsed=Date.now()-start;assert.ok(elapsed>=15000&&elapsed<=24000,'bounded membership interval '+elapsed);assert.equal(await count(x.p,'cbttest_status'),initial+1);assert.equal(await count(x.p,'cbttest_notification_shown'),0);console.log('PASS focused Home authoritative grant polling without new focus or login, elapsed '+elapsed+' ms');}finally{await x.finish()}return;
  }
  if(process.env.NEXT_NOTICE_RACE_ONLY==='1'){await staleGrant();return}
  await assertAbsent('anonymous',anonymous,granted,false);
  await assertAbsent('pending account',pending,granted,false);
  await assertAbsent('unverified', {...signed,verified:false},granted,false);
  await assertAbsent('denied', signed, denied,true);
  await assertAbsent('already acknowledged',signed,{...granted,notificationShown:true},true);
  await assertAbsent('wrong channel',signed,{...granted,channel:'CBT1'},true);
  await assertAbsent('malformed grant',signed,{...granted,grantId:'bad grant'},true);
  {
   const x=await make({account:signed,grant:granted,ackDelay:700});try{
    const c=notice(x.p);await c.waitFor({state:'visible'});assert.match(await c.innerText(),/Congratulations[\s\S]*CBTTEST[\s\S]*Update/);assert.equal(await count(x.p,'cbttest_notification_shown'),0);
    await c.getByRole('button',{name:'OK',exact:true}).click();await c.getByRole('button',{name:'Confirming...',exact:true}).waitFor();assert.equal(await c.getByRole('button',{name:'Confirming...',exact:true}).isDisabled(),true);
    await c.waitFor({state:'detached'});assert.equal(await count(x.p,'cbttest_status'),1);const ack=await x.p.evaluate(()=>fixture.calls.filter(c=>c.action==='cbttest_notification_shown'));assert.deepEqual(ack,[{command:'LAUNCHER_ACCOUNT_COMMAND',action:'cbttest_notification_shown',payload:{grantId:granted.grantId}}]);
    await wait(500);assert.equal(await notice(x.p).count(),0);assert.equal(await count(x.p,'cbttest_notification_shown'),1);
    await wait(1600);await x.p.evaluate(()=>{fixture.failStatus=true;window.dispatchEvent(new Event('focus'));});await x.p.waitForSelector('.app-bar button.user-info[data-next-account-reconnecting]');await x.p.evaluate(()=>fixture.failStatus=false);await x.p.waitForFunction(()=>!document.querySelector('.app-bar button.user-info')?.hasAttribute('data-next-account-reconnecting'));await wait(400);assert.equal(await count(x.p,'cbttest_notification_shown'),1);assert.equal(await notice(x.p).count(),0);
    console.log('PASS granted + explicit OK + one ack');
   }finally{await x.finish()}
  }
  {
   const x=await make({account:signed,grant:granted,ackFail:true});try{
    const c=notice(x.p);await c.waitFor({state:'visible'});await c.getByRole('button',{name:'OK',exact:true}).click();await c.getByText('Could not confirm receipt. Please try again.').waitFor({state:'visible'});assert.equal(await count(x.p,'cbttest_notification_shown'),1);assert.equal(await c.getByRole('button',{name:'OK',exact:true}).isEnabled(),true);
    await x.p.evaluate(()=>fixture.ackFail=false);await c.getByRole('button',{name:'OK',exact:true}).click();await c.waitFor({state:'detached'});assert.equal(await count(x.p,'cbttest_notification_shown'),2);
    console.log('PASS ACK failure keeps card + retries');
   }finally{await x.finish()}
  }
  {
   const x=await make({account:signed,grant:granted});try{
    const c=notice(x.p);await c.waitFor({state:'visible'});await c.getByRole('button',{name:'Later',exact:true}).click();await c.waitFor({state:'detached'});assert.equal(await count(x.p,'cbttest_notification_shown'),0);await wait(500);assert.equal(await count(x.p,'cbttest_status'),1);assert.equal(await notice(x.p).count(),0);
    console.log('PASS Later closes without acknowledgement');
   }finally{await x.finish()}
  }
  {
   const x=await make({account:signed,grant:granted});try{
    const c=notice(x.p);await c.waitFor({state:'visible'});await x.p.evaluate(({signedB,denied})=>{fixture.account=signedB;fixture.grant=denied},{signedB,denied});
    await c.getByRole('button',{name:'OK',exact:true}).click();await c.waitFor({state:'detached'});await x.p.waitForFunction(()=>fixture.calls.filter(c=>c.action==='cbttest_status').length===2);
    assert.equal(await count(x.p,'cbttest_notification_shown'),0);await wait(300);assert.equal(await notice(x.p).count(),0);
    console.log('PASS account switch recheck never acknowledges old grant');
   }finally{await x.finish()}
  }
  await staleGrant();
  {
   const x=await make({account:signed,grant:denied});try{
    await waitCheck(x.p);await wait(250);assert.equal(await notice(x.p).count(),0);
    const initial=await count(x.p,'cbttest_status');
    await x.p.evaluate(granted=>{fixture.grant=granted;for(let i=0;i<10;i++)window.dispatchEvent(new Event('focus'));},granted);
    const c=notice(x.p);await c.waitFor({state:'visible'});assert.equal(await count(x.p,'cbttest_status'),initial+1);
    await wait(1600);await x.p.evaluate(denied=>{fixture.grant=denied;window.dispatchEvent(new Event('focus'));},denied);await c.waitFor({state:'detached'});assert.equal(await count(x.p,'cbttest_notification_shown'),0);
    await wait(1600);await x.p.evaluate(granted=>{fixture.grant=granted;window.dispatchEvent(new Event('focus'));},granted);await c.waitFor({state:'visible'});
    await c.getByRole('button',{name:'OK',exact:true}).click();await c.waitFor({state:'detached'});assert.equal(await count(x.p,'cbttest_notification_shown'),1);
    await wait(1600);await x.p.evaluate(()=>{window.dispatchEvent(new Event('focus'));window.dispatchEvent(new Event('focus'));});await wait(900);assert.equal(await c.count(),0);assert.equal(await count(x.p,'cbttest_notification_shown'),1);
    console.log('PASS Home approval/revocation on focus without relogin; burst dedup and successful ACK not repeated');
   }finally{await x.finish()}
  }
  {
   const x=await make({account:signed,grant:denied});try{
    await waitCheck(x.p);await x.p.getByText('BUILD',{exact:true}).first().click();const build=x.p.locator('#next-native-build');await build.getByText('No channels available',{exact:true}).waitFor();
    await x.p.evaluate(granted=>{fixture.grant=granted;window.dispatchEvent(new Event('focus'));},granted);const c=notice(x.p);await c.waitFor({state:'visible'});await c.getByRole('button',{name:'OK',exact:true}).click();await c.waitFor({state:'detached'});
    await build.locator('.driver-type-preference-menu-button').getByText('CBTTEST',{exact:false}).waitFor({timeout:12000}).catch(async()=>{await x.p.waitForFunction(()=>document.querySelector('#next-native-build')?.dataset.nextBuildAccess==='available')});
    await x.p.evaluate(denied=>{fixture.grant=denied;window.dispatchEvent(new Event('focus'));},denied);await build.getByText('No channels available',{exact:true}).waitFor({timeout:12000});assert.equal(await c.count(),0);
    console.log('PASS Builds membership approval/revocation without relogin');
   }finally{await x.finish()}
  }
  {
   const x=await make({account:signed,grant:granted,language:'th-TH'});try{
    const c=notice(x.p);await c.waitFor({state:'visible'});await c.getByRole('button',{name:'ตกลง',exact:true}).waitFor();assert.match(await c.innerText(),/ยินดีด้วย[\s\S]*CBTTEST[\s\S]*อัปเดต/);assert.equal(await count(x.p,'cbttest_notification_shown'),0);
    await c.getByRole('button',{name:'ตกลง',exact:true}).click();await c.waitFor({state:'detached'});assert.equal(await count(x.p,'cbttest_notification_shown'),1);
    console.log('PASS Thai localization');
   }finally{await x.finish()}
  }
 }finally{await browser.close()}
})().catch(e=>{console.error(e);process.exitCode=1});