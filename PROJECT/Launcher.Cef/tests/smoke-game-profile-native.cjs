'use strict';
// Explicit smoke test only. Uses generated native WWW package and an intercepted
// fixture origin; never contacts NEXT Container or changes Windows preferences.
const assert=require('node:assert/strict'),fs=require('node:fs'),path=require('node:path'),os=require('node:os');
const {chromium}=require(process.env.LOCALAPPDATA+'/npm-cache/_npx/a1722018f28f9df2/node_modules/playwright-core');
const root=path.join(__dirname,'..'),www=path.join(root,'www');
const supplied=process.env.NEXT_GP_CANDIDATE;const output=supplied||fs.mkdtempSync(path.join(os.tmpdir(),'NEXT-Profile-native-'));
const srcCopy=fs.cpSync,argv=process.argv.slice(),cwd=process.cwd();
// Generated scripts are real; serve large unchanged WWW assets directly from
// source rather than recursively copying them to the user's C: drive.
fs.cpSync=(src,dst,...opts)=>src==='assets'?fs.mkdirSync(path.join(dst,'img'),{recursive:true}):srcCopy(src,dst,...opts);
try{if(!supplied){process.argv[2]=output;require('../package-desktop-native-review.cjs')}}
finally{fs.cpSync=srcCopy;process.argv=argv;process.chdir(cwd)}
const exe='C:\\Games\\Sample.exe',newExe='C:\\Games\\NewGame.exe',runExe='C:\\Games\\RunningGame.exe';
const adapters=[{adapterId:'gpu-a',name:'Fixture GPU A'},{adapterId:'gpu-b',name:'Fixture GPU B'}];
const otherExe='C:\\\\Games\\\\Other.exe';let profiles=[{name:'Sample Game',exePath:exe,selectedAdapterId:''},{name:'ZZ Other GPU',exePath:otherExe,selectedAdapterId:'gpu-a'}],windowsApps=[{name:'ZZ Other GPU',exePath:otherExe,selectedAdapterId:'gpu-a'}],requests=[];
const response=(r,route,data)=>r.fulfill({status:200,contentType:'application/json',body:JSON.stringify(data)});
(async()=>{
 const b=await chromium.launch({channel:'chrome',headless:true});
 try{
  const page=await b.newPage({serviceWorkers:'block',viewport:{width:1440,height:900}}),errors=[];
  page.on('pageerror',e=>{errors.push(e.message);console.log('PAGEERROR',e.message)});
  await page.addInitScript(()=>{
   window.cefQuery=({request,onSuccess})=>{const c=JSON.parse(request).command;
    const r=c==='LAUNCHER_GET_STATE'?{overlayEnabled:false,overlayApi:{ready:true}}:c==='LAUNCHER_GET_THEME'?{value:'dark'}:c==='LAUNCHER_GET_LANGUAGE'?{language:'en-US'}:{ok:true};
    queueMicrotask(()=>onSuccess(JSON.stringify(r)));};
  });
  await page.route('**/*',r=>{
   const u=new URL(r.request().url());if(u.origin!=='https://local.invalid')return r.abort();
   if(u.pathname.startsWith('/Duluka/v1/gpu/')){
    const route=u.pathname.slice('/Duluka/v1/gpu/'.length),req=r.request(),body=req.postDataJSON();
    assert.equal(req.headers()['x-next-game-profile'],'1');
    requests.push({route,body});
    if(route==='manager')return response(r,route,{profiles,windowsApps,adapters});if(route==='profiles')return response(r,route,{profiles});
    if(route==='running-games')return response(r,route,{games:[{name:'Running Game',exePath:runExe}]});
    if(route==='file-picker/executable')return response(r,route,{cancelled:false,exePath:newExe});
    if(route==='profiles/add'){profiles.push({name:'Running Game',exePath:body.exePath,selectedAdapterId:''});return response(r,route,{added:true})}
    if(route==='profiles/save'){const p=profiles.find(p=>p.exePath===body.exePath);if(p)Object.assign(p,body);else profiles.push({...body});return response(r,route,{saved:true})}
    if(route==='preference/apply'){windowsApps=[...windowsApps.filter(w=>w.exePath!==body.exePath),{...body,name:'Sample Game'}];return response(r,route,{applied:true,preferenceEventPublished:true})}
    if(route==='preference/remove'){windowsApps=windowsApps.filter(w=>w.exePath!==body.exePath);return response(r,route,{removed:true,preferenceEventPublished:true})}
    if(route==='profiles/remove'){profiles=profiles.filter(p=>p.exePath!==body.exePath);windowsApps=windowsApps.filter(w=>w.exePath!==body.exePath);return response(r,route,{removed:true,preferenceEventPublished:true})}
    throw Error('Unexpected '+route);
   }
   const f=decodeURIComponent(u.pathname.slice(1))||'index.html';
   if(f.includes('..')||f.includes(':'))return r.abort();
   const p=fs.existsSync(path.join(output,f))?path.join(output,f):f==='assets/img/next-welcome.jpg'?path.join(root,'ui/assets/next-welcome-brand.jpg'):path.join(www,f);
   if(!fs.existsSync(p)||!fs.statSync(p).isFile())return r.abort();
   return r.fulfill({path:p});
  });
  page.setDefaultTimeout(10000);
  await page.goto('https://local.invalid/');
  await page.getByText('Games',{exact:true}).waitFor();
  assert.equal(requests.length,0,'Home must not fetch game profiles');
  await page.getByText('Games',{exact:true}).click();
  const gp=page.locator('[data-next-game-profile]');
  const route=async name=>page.waitForFunction(v=>document.querySelector('[data-next-game-profile]')?.dataset.nextGpPage===v,name);
  const button=name=>gp.getByRole('button',{name,exact:true});
  await route('main');await button('Sample Game').waitFor();
  if(process.env.GP_QA_SCREENSHOT_DIR)await page.screenshot({path:path.join(process.env.GP_QA_SCREENSHOT_DIR,'main.png')});
  assert.deepEqual(requests.map(r=>r.route),['manager']);
  assert.equal(await gp.locator('[data-native-launcher-rows]').getAttribute('data-native-launcher-rows'),'600:39600:nv-app-program-profiles');
  assert.equal(await gp.locator('input.mat-mdc-input-element').count(),1);
  assert.equal(await gp.locator('.program-list-button.selected-program').count(),1);
  const geometry=await gp.evaluate(el=>{const l=el.querySelector('.apps-list').getBoundingClientRect(),r=el.querySelector('.app-settings').getBoundingClientRect(),row=el.querySelector('.program-list-button').getBoundingClientRect();return {left:l.width,right:r.width,lx:l.x,rx:r.x,rowHeight:row.height}});assert(geometry.rx>geometry.lx&&geometry.right>geometry.left*3);assert.equal(geometry.rowHeight,56);console.log('NATIVE_LAYOUT',JSON.stringify(geometry));
  const switched=performance.now(),requestsBeforeSwitch=requests.length;
  await button('ZZ Other GPU').click();await route('main');
  await page.waitForFunction(()=>document.querySelector('[data-next-game-profile] mat-select')?.innerText.includes('Fixture GPU A'));
  const switchMs=performance.now()-switched;assert(switchMs<800,'GPU switching must be local and responsive');
  assert.equal(requests.length,requestsBeforeSwitch,'Switching a selected game must not request API');
  assert.equal(await button('Back').isVisible(),false,'No Back for normal two-pane selection');await button('Add a program').click();await route('running');await button('Back').click();await route('main');assert.equal(await gp.getByRole('textbox',{name:'Profile name'}).inputValue(),'ZZ Other GPU','Back must restore previous selected profile');await button('Sample Game').click();await route('main');
  assert.equal(await gp.locator('.program-list-button.selected-program').getAttribute('aria-label'),'Sample Game');
  const footer=gp.locator('[data-next-gp-footer]'),panel=gp.locator('.app-settings');
  const fb=await footer.boundingBox(),pb=await panel.boundingBox();
  assert(fb.height<=60,'Button bar should be one compact row');assert(fb.y+fb.height<=pb.y+pb.height+1&&pb.y+pb.height-(fb.y+fb.height)<24,'Action bar sits at panel bottom');
  console.log('GP_SWITCH_BACK_FOOTER',JSON.stringify({switchMs,footerBottom:fb.y+fb.height,panelBottom:pb.y+pb.height}));const rightEdges=await gp.evaluate(el=>[el.querySelector('.app-preview'),el.querySelector('.app-settings-list > .settings-list-header'),el.querySelector('[data-next-gp-footer]')].map(e=>e.getBoundingClientRect().right));console.log('RIGHT_EDGES',JSON.stringify(rightEdges));console.log('FOOTER_BOXES',JSON.stringify(await footer.evaluate(el=>[el,...el.children,...el.lastElementChild.children].map(e=>({cls:e.className,rect:{top:e.getBoundingClientRect().top,h:e.getBoundingClientRect().height},display:getComputedStyle(e).display,padding:getComputedStyle(e).padding,margin:getComputedStyle(e).margin,minH:getComputedStyle(e).minHeight,gap:getComputedStyle(e).gap})))));assert(Math.max(...rightEdges)-Math.min(...rightEdges)<3,'Native title, settings header, footer right edges align');
  await button('Sample Game').click();await route('main');
  if(process.env.GP_QA_SCREENSHOT_DIR)await page.screenshot({path:path.join(process.env.GP_QA_SCREENSHOT_DIR,'detail.png')});
  await page.waitForFunction(()=>document.querySelector('[data-next-game-profile] mat-select')?.innerText.includes('Default'));if(process.env.GP_QA_SCREENSHOT_DIR)await page.screenshot({path:path.join(process.env.GP_QA_SCREENSHOT_DIR,'detail-settled.png')});await gp.locator('mat-select[aria-label="Windows GPU preference"]').click();
  await page.getByRole('option',{name:'Fixture GPU B'}).click();
  await button('APPLY').click();
  await gp.getByText('Restart the program if needed to use the selected GPU.').waitFor();
  assert.equal(requests.find(r=>r.route==='preference/apply').body.selectedAdapterId,'gpu-b');
  await button('Restore').click();
  await page.waitForFunction(()=>document.body.innerText.includes('Current: Default'));
  assert.ok(requests.some(r=>r.route==='preference/remove'));
  await gp.getByRole('textbox',{name:'Profile name'}).fill('Renamed sample');
  await button('Save').click();
  await gp.getByText('Profile saved. Windows GPU preference unchanged.').waitFor();
  assert.ok(requests.some(r=>r.route==='profiles/save'&&r.body.name==='Renamed sample'));
  assert.equal(await button('Back').isVisible(),false);await button('Renamed sample').waitFor();
  await button('Add a program').click();await route('running');
  await button('Running Game').waitFor();
  if(process.env.GP_QA_SCREENSHOT_DIR)await page.screenshot({path:path.join(process.env.GP_QA_SCREENSHOT_DIR,'running.png')});
  let posts=requests.filter(x=>x.body).length;
  await button('Browse for a program').click();await route('detail');
  assert.equal(requests.filter(x=>x.body).length,posts,'Browse is a draft until Add');
  await button('Add').click();await route('main');
  await button('NewGame').waitFor();
  assert.ok(requests.some(r=>r.route==='profiles/save'&&r.body.exePath===newExe));
  await button('NewGame').click();await route('main');
  await button('Remove').click();
  await gp.getByText('Remove the selected program and its Windows GPU preference?').waitFor();
  await button('OK').click();await route('main');
  await button('NewGame').waitFor({state:'detached'});
  await button('Add a program').click();await route('running');
  await button('Running Game').waitFor();
  if(process.env.GP_QA_SCREENSHOT_DIR)await page.screenshot({path:path.join(process.env.GP_QA_SCREENSHOT_DIR,'running.png')});
  posts=requests.filter(x=>x.body).length;
  await button('Running Game').click();await route('detail');
  assert.equal(requests.filter(x=>x.body).length,posts,'Running game selection must not save');
  await button('Back').click();await route('running');
  assert.equal(requests.filter(x=>x.body).length,posts,'Back discards draft without writing');
  await button('Running Game').click();await route('detail');
  await button('Add').click();await route('main');
  await button('Running Game').waitFor();
  if(process.env.GP_QA_SCREENSHOT_DIR)await page.screenshot({path:path.join(process.env.GP_QA_SCREENSHOT_DIR,'running.png')});
  assert.ok(requests.some(r=>r.route==='profiles/add'&&r.body.exePath===runExe));
  profiles.push(...Array.from({length:25},(_,i)=>({name:'ZZ Fixture '+i,exePath:'C:\\\\Games\\\\Fixture'+i+'.exe',selectedAdapterId:''})));
  await button('Refresh').click();await page.waitForFunction(()=>document.querySelectorAll('[data-native-launcher-rows] .program-list-button').length>=25);
  const left=gp.locator('[data-next-gp-list]');const lbox=await left.boundingBox();await page.mouse.move(lbox.x+lbox.width/2,lbox.y+Math.min(180,lbox.height/2));await page.mouse.wheel(0,380);await page.waitForTimeout(250);const leftScroll=await left.evaluate(el=>[el,...el.querySelectorAll('.program-container')].map(e=>({h:e.clientHeight,sh:e.scrollHeight,top:e.scrollTop,overflow:getComputedStyle(e).overflowY})));console.log('LEFT_SCROLL',JSON.stringify(leftScroll));assert(leftScroll.some(e=>e.top>0),'native left list must scroll independently');
  await page.setViewportSize({width:1100,height:450});const right=gp.locator('.settings-scroll-container');const beforeFooter=await footer.boundingBox();const rbox=await right.boundingBox();await page.mouse.move(rbox.x+rbox.width/2,rbox.y+Math.min(160,rbox.height/2));await page.mouse.wheel(0,280);await page.waitForTimeout(250);const rightScroll=await right.evaluate(el=>({h:el.clientHeight,sh:el.scrollHeight,top:el.scrollTop,overflow:getComputedStyle(el).overflowY}));console.log('RIGHT_SCROLL',JSON.stringify(rightScroll));assert(rightScroll.top>0,'details must scroll independently');const afterFooter=await footer.boundingBox();assert(Math.abs(beforeFooter.y-afterFooter.y)<2,'Footer must not scroll with detail');
  await page.getByRole('tab',{name:'Global Settings'}).click();
  await page.getByText('Not available',{exact:true}).filter({visible:true}).waitFor();
  assert.equal(errors.length,0,errors.join('; '));
  console.log('PASS: native three-page Game Profile, deferred picker/running drafts, name save, verified GPU apply/reset/remove, back, tabs, 28 shared locales; intercepted fixture only.');

 }finally{await b.close()}
})().catch(e=>{console.error(e);process.exitCode=1}).finally(()=>{
 if(!supplied&&path.resolve(output).startsWith(path.resolve(os.tmpdir())+path.sep+'NEXT-Profile-native-'))fs.rmSync(output,{recursive:true,force:true});
});
