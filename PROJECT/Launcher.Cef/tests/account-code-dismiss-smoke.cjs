'use strict';
// Real generated native WWW bundle. Fixture CEF bridge only; never invokes
// Launcher services, browser portal, native devices, or changes live settings.
const assert=require('node:assert/strict'),fs=require('node:fs'),path=require('node:path');
const {chromium}=require(process.env.LOCALAPPDATA+'/npm-cache/_npx/a1722018f28f9df2/node_modules/playwright-core');
const output=process.env.NEXT_LAUNCHER_CANDIDATE;
if(!output||!fs.existsSync(path.join(output,'desktop.js')))throw Error('NEXT_LAUNCHER_CANDIDATE required');
(async()=>{
 const b=await chromium.launch({channel:'chrome',headless:true});
 try{
  const page=await b.newPage({serviceWorkers:'block',viewport:{width:1280,height:800}}),errors=[],network=[];
  page.on('pageerror',e=>{errors.push(e.message);console.log('PAGEERROR',e.message)});
  page.on('console',m=>{if(m.type()==='error')console.log('CONSOLE',m.text().slice(0,500))});
  await page.addInitScript(()=>{
   window.fixture={state:{overlayEnabled:false,overlayUi:'next',overlayApi:{ready:true}},calls:[],fail:false,accountFail:false};
   window.cefQuery=({request,onSuccess,onFailure})=>{const r=JSON.parse(request),f=window.fixture;f.calls.push(r);
    const success=v=>setTimeout(()=>onSuccess(JSON.stringify(v)),20);
    switch(r.command){
     case 'LAUNCHER_GET_STATE':return success(f.state);
     case 'LAUNCHER_SET_OVERLAY_UI':
      if(f.state.overlayEnabled||f.fail)return success({ok:false});
      f.state.overlayUi=r.value;return success({ok:true});
     case 'LAUNCHER_SET_OVERLAY':f.state.overlayEnabled=r.value;return success({ok:true});
     case 'LAUNCHER_GET_THEME':return success({value:'dark'});
     case 'LAUNCHER_GET_LANGUAGE':return success({language:'en-US'});
     case 'LAUNCHER_ACCOUNT_COMMAND': {const x=r.action;if(x==='status')return success({ok:true,body:f.auth||{enabled:true,state:'signed_out',verified:false}});if(x==='browser_begin')return success({ok:true,body:{userCode:'ABCD2345',expiresInSeconds:300}});if(x==='browser_resend')return success({ok:true,body:{userCode:'EFGH6789',expiresInSeconds:300}});if(x==='login'){f.auth={enabled:true,state:'signed_in',verified:true,profile:{profile:{displayName:'Fixture',username:'fixture'}}};return success({ok:true});}if(x==='logout'){f.auth=null;return success({ok:true});}return success({ok:true});} case 'LAUNCHER_OPEN_ACCOUNT_PORTAL':return success({ok:!f.accountFail});
     case 'LAUNCHER_GET_DIAGNOSTICS':return success({available:false,enabled:false});
     default:return success({ok:true});
    }
   };
  });
  await page.route('**/*',r=>{
   const u=new URL(r.request().url());if(u.origin!=='https://local.invalid'){network.push(u.origin);return r.abort();}
   const f=decodeURIComponent(u.pathname.slice(1))||'index.html';
   if(f.includes('..')||f.includes(':'))return r.abort();
   const p=path.join(output,f);
   return fs.existsSync(p)&&fs.statSync(p).isFile()?r.fulfill({path:p}):r.abort();
  });
  page.setDefaultTimeout(12000);
  await page.goto('https://local.invalid/');
  const login=page.locator('.app-bar button.user-info');await login.waitFor();await login.click();
  const d=page.getByRole('dialog',{name:'Duluka Account'});await d.waitFor();
  await page.locator('.cdk-overlay-backdrop').click({position:{x:10,y:10},force:true});await page.keyboard.press('Escape');assert(await d.isVisible(),'outside/Escape must not close');
  const user=d.locator('#next-login-user'),pass=d.locator('#next-login-password');await user.fill('fixture');await pass.fill('fixture-password');
  await d.getByRole('button',{name:'Show password',exact:true}).click();assert.equal(await pass.getAttribute('type'),'text');
  await d.getByRole('button',{name:'Hide password',exact:true}).click();assert.equal(await pass.getAttribute('type'),'password');
  const eye=await d.locator('.next-password-eye').boundingBox(),field=await pass.boundingBox();console.log('EYE',eye,'FIELD',field);assert(Math.abs(eye.y+eye.height/2-field.y-field.height/2)<2,'eye not centered');
  await d.getByRole('button',{name:'Forgot password',exact:true}).click();await d.locator('#next-forgot-id').fill('fixture');await d.getByRole('button',{name:'Send reset link',exact:true}).click();await d.getByText('If this account has an email, a reset link may be sent.').waitFor();
  await d.getByRole('button',{name:'Back',exact:true}).click();await d.getByRole('button',{name:'Create account',exact:true}).click();await d.getByRole('button',{name:'Continue registration in Studio',exact:true}).click();await d.getByRole('button',{name:'Back',exact:true}).click();
  for(const provider of ['GitHub','Google','Discord']){
   await d.getByRole('button',{name:provider,exact:true}).click();await d.getByText('Waiting for sign-in',{exact:true}).waitFor();
   assert.deepEqual(await d.getByRole('button').allTextContents().then(x=>x.map(y=>y.trim())),['Cancel','Send link again']);
   await d.getByRole('button',{name:'Send link again',exact:true}).click();await d.getByRole('button',{name:'Cancel',exact:true}).click();await d.waitFor({state:'hidden'});
   await login.click();await d.waitFor();
  }
  await d.getByRole('button',{name:'Continue in browser',exact:true}).click();await d.getByText('Waiting for sign-in',{exact:true}).waitFor();await d.locator('#next-browser-user-code').getByText('ABCD2345',{exact:true}).waitFor();await d.getByRole('button',{name:'Send link again',exact:true}).click();await d.locator('#next-browser-user-code').getByText('EFGH6789',{exact:true}).waitFor();assert(!await d.getByText('ABCD2345',{exact:true}).count());await page.evaluate(()=>fixture.auth={enabled:true,state:'signed_in',verified:true,profile:{profile:{displayName:'Fixture',username:'fixture'}}});await d.waitFor({state:'hidden'});await login.getByText('Fixture',{exact:true}).waitFor();await login.click();await page.getByRole('menuitem',{name:/log out|sign out/i}).click();await page.waitForFunction(()=>fixture.calls.some(c=>c.action==='logout'));
  await login.click();await d.waitFor();await user.fill('fixture');await pass.fill('fixture-password');await d.getByRole('button',{name:'Log in',exact:true}).click();await d.waitFor({state:'hidden'});await login.getByText('Fixture',{exact:true}).waitFor();await login.click();await page.getByRole('menuitem',{name:/log out|sign out/i}).click();await page.waitForFunction(()=>fixture.calls.filter(c=>c.action==='logout').length===2);
  await page.getByText('Settings',{exact:true}).click();
  const picker=page.locator('mat-select[aria-label="Overlay version"]');
  await picker.waitFor();await page.waitForFunction(()=>document.querySelector('mat-select[aria-label="Overlay version"]')?.getAttribute('aria-disabled')==='false');
  assert.match(await picker.innerText(),/NEXT Overlay/);
  await picker.click();await page.getByRole('option',{name:'NEXT ShadowPlay',exact:true}).click();
  await page.waitForFunction(()=>fixture.state.overlayUi==='legacy');
  await page.waitForFunction(()=>document.querySelector('mat-select[aria-label="Overlay version"]').textContent.includes('NEXT ShadowPlay'));
  await picker.click();await page.getByRole('option',{name:'NEXT Overlay',exact:true}).click();
  await page.waitForFunction(()=>fixture.state.overlayUi==='next');
  await page.waitForFunction(()=>document.querySelector('mat-select[aria-label="Overlay version"]').textContent.includes('NEXT Overlay'));
  await page.evaluate(()=>{fixture.fail=true});
  await picker.click();await page.getByRole('option',{name:'NEXT ShadowPlay',exact:true}).click();
  await page.waitForFunction(()=>document.querySelector('mat-select[aria-label="Overlay version"]').textContent.includes('NEXT Overlay')&&document.querySelector('mat-select[aria-label="Overlay version"]').getAttribute('aria-disabled')==='false');
  assert.equal(await page.evaluate(()=>fixture.state.overlayUi),'next','rejected setting restored authoritative mode');
  await page.evaluate(()=>fixture.fail=false);
  await page.evaluate(()=>window.__nextOverlayToggle(true));
  await page.waitForFunction(()=>document.querySelector('mat-select[aria-label="Overlay version"]').getAttribute('aria-disabled')==='true');
  await page.getByText('Turn off Overlay before switching versions.',{exact:true}).waitFor();
  const n=await page.evaluate(()=>fixture.calls.filter(c=>c.command==='LAUNCHER_SET_OVERLAY_UI').length);
  await picker.focus();await page.keyboard.press('Enter');await page.keyboard.press('ArrowDown');await page.keyboard.press('Enter');
  assert.equal(await page.getByRole('option').count(),0,'native disabled option panel cannot open');
  assert.equal(await page.evaluate(()=>fixture.calls.filter(c=>c.command==='LAUNCHER_SET_OVERLAY_UI').length),n);
  await page.evaluate(()=>window.__nextOverlayToggle(false));
  await page.waitForFunction(()=>document.querySelector('mat-select[aria-label="Overlay version"]').getAttribute('aria-disabled')==='false');
  await picker.click();await page.getByRole('option',{name:'NEXT ShadowPlay',exact:true}).click();
  await page.waitForFunction(()=>fixture.state.overlayUi==='legacy');
  await page.waitForFunction(()=>document.querySelector('mat-select[aria-label="Overlay version"]').textContent.includes('NEXT ShadowPlay'));
  await page.getByRole('option').first().waitFor({state:'hidden'});
  await page.screenshot({path:path.join(path.dirname(output),'launcher-native-settings.png')});
  await page.getByText('Home',{exact:true}).click();
  await login.waitFor();await page.screenshot({path:path.join(path.dirname(output),'launcher-native-home.png')});
  assert.equal(errors.length,0,errors.join('; '));
  assert.equal(network.length,0,'fixture must not contact third-party network '+network.join(','));
  console.log('PASS: native account fixture modal/provider/reset/login/logout and Material mode selector, rejected save rollback, native disabled keyboard gate, restored power off. No live RPC, auth, or network.');
 }finally{await b.close()}
})().catch(e=>{console.error(e);process.exitCode=1});

