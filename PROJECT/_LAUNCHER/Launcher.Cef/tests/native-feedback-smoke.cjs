'use strict';
const assert=require('node:assert/strict'),fs=require('node:fs'),path=require('node:path');
const {chromium}=require(process.env.LOCALAPPDATA+'/npm-cache/_npx/a1722018f28f9df2/node_modules/playwright-core');
const output=process.env.NEXT_LAUNCHER_CANDIDATE||path.join(__dirname,'..','output');
(async()=>{
 const b=await chromium.launch({channel:'chrome',headless:true});
 try{
  const page=await b.newPage({serviceWorkers:'block',viewport:{width:1280,height:800}});const errors=[],network=[];
  page.on('pageerror',e=>{errors.push(e.message);console.log('PAGEERROR',e.message)});
  page.on('console',m=>{if(m.type()==='error')console.log('CONSOLE',m.text().slice(0,500))});
  await page.addInitScript(()=>{window.fixture={configured:false,calls:[]};window.cefQuery=({request,onSuccess})=>{const r=JSON.parse(request);fixture.calls.push(r);const responses={LAUNCHER_GET_FEEDBACK_STATUS:{ok:true,configured:fixture.configured},LAUNCHER_SUBMIT_FEEDBACK:{ok:true,accepted:true,delivery:"local_pending"},LAUNCHER_GET_STATE:{overlayEnabled:false,overlayUi:'next',overlayApi:{ready:true}},LAUNCHER_GET_THEME:{value:'dark'},LAUNCHER_GET_LANGUAGE:{language:'en-US'},LAUNCHER_GET_DIAGNOSTICS:{available:false,enabled:false},LAUNCHER_GET_ACCOUNT_STATUS:{ok:true,state:'signed_out'}};setTimeout(()=>onSuccess(JSON.stringify(responses[r.command]||{ok:true})),20);};});
  await page.route('**/*',r=>{const u=new URL(r.request().url());if(u.origin!=='https://local.invalid'){network.push(u.origin);return r.abort();}const f=decodeURIComponent(u.pathname.slice(1))||'index.html';if(f.includes('..')||f.includes(':'))return r.abort();const p=path.join(output,f);return fs.existsSync(p)&&fs.statSync(p).isFile()?r.fulfill({path:p}):r.abort();});
  page.setDefaultTimeout(15000);await page.goto('https://local.invalid/');await page.getByText('Welcome to ShadowPlay NEXT',{exact:true}).waitFor();assert.equal(await page.locator('nv-hig-marquee').count(),1);await page.getByText('Your recently played supported games will appear here.',{exact:true}).waitFor();const login=page.locator('.app-bar button.user-info');await login.click();await page.getByRole('dialog',{name:'Duluka Account'}).waitFor();assert.equal(await page.locator('#next-login-user').count(),1);await page.getByRole('button',{name:'Cancel',exact:true}).click();await page.getByRole('dialog',{name:'Duluka Account'}).waitFor({state:'hidden'});
  const feedback=page.locator('.app-bar button.user-feedback');await feedback.waitFor();assert.equal(await feedback.locator('mat-icon[svgicon="feedback"]').count(),1);
  await feedback.click();await page.getByRole('menuitem',{name:'Send feedback'}).click();
  await page.locator('nv-survey').waitFor();const frame=page.frameLocator('#survey-frame');
  await frame.getByText('Feedback service is not configured. Nothing was sent.').waitFor();assert.equal(await frame.getByRole('button',{name:'Send',exact:true}).isEnabled(),false);
  await frame.getByRole('button',{name:'Cancel',exact:true}).click();await page.locator('nv-survey').waitFor({state:'detached'});
  await page.evaluate(()=>fixture.configured=true);
  await feedback.click();await page.getByRole('menuitem',{name:'Send feedback'}).click();await frame.getByRole('heading',{name:'Send feedback'}).waitFor();
  await frame.locator('#message').fill('Fixture feedback only');await frame.locator('#consent').check();
  await frame.getByRole('button',{name:'Send',exact:true}).click();await frame.getByText('Feedback saved locally. Not sent online.').waitFor();
  const calls=await page.evaluate(()=>fixture.calls.filter(c=>c.command==='LAUNCHER_SUBMIT_FEEDBACK'));assert.equal(calls.length,1);assert.match(calls[0].submissionId,/^[0-9a-f]{32}$/);delete calls[0].submissionId;assert.deepEqual(calls,[{command:'LAUNCHER_SUBMIT_FEEDBACK',category:'general',message:'Fixture feedback only',consent:true}]);
  assert.equal(network.length,0,network.join(','));assert.equal(errors.length,0,errors.join('; '));
  await page.screenshot({path:path.join(path.dirname(output),'feedback-native.png')});console.log('PASS real original WWW feedback toolbar/menu + nv-survey + local no-network feedback frame');
 }finally{await b.close();}
})().catch(e=>{console.error(e);process.exitCode=1});
