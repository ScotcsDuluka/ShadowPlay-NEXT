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
     case 'LAUNCHER_OPEN_ACCOUNT_PORTAL':return success({ok:!f.accountFail});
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
  await page.getByText('Welcome',{exact:true}).waitFor();
  const login=page.getByRole('button',{name:/log in.*Duluka ID/i});
  await login.waitFor();await login.click();
  await page.waitForFunction(()=>fixture.calls.some(c=>c.command==='LAUNCHER_OPEN_ACCOUNT_PORTAL'));
  assert.equal(await page.evaluate(()=>fixture.calls.filter(c=>c.command==='LAUNCHER_OPEN_ACCOUNT_PORTAL').length),1);
  assert.equal(await login.isVisible(),true,'portal launch must not invent logged-in state');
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
  await page.evaluate(()=>fixture.accountFail=true);await login.click();
  await page.getByText('Could not open Duluka ID in your browser.',{exact:true}).waitFor();
  assert.equal(await login.isVisible(),true,'account failure must retain logged-out toolbar');
  assert.equal(errors.length,0,errors.join('; '));
  assert.equal(network.length,0,'fixture must not contact third-party network '+network.join(','));
  console.log('PASS: original WWW toolbar + Duluka ID bridge; native Material select both modes, rejected save rollback, native disabled keyboard gate, restored power off. No live RPC, auth, or network.');
 }finally{await b.close()}
})().catch(e=>{console.error(e);process.exitCode=1});
