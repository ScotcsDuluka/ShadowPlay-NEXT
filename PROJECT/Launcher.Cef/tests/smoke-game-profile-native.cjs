'use strict';
// Explicit smoke test only. Uses generated native WWW package and an intercepted
// fixture origin; never contacts NEXT Container or changes Windows preferences.
const assert=require('node:assert/strict'),fs=require('node:fs'),path=require('node:path'),os=require('node:os');
const {chromium}=require(process.env.LOCALAPPDATA+'/npm-cache/_npx/a1722018f28f9df2/node_modules/playwright-core');
const root=path.join(__dirname,'..'),www=path.join(root,'www');
const output=fs.mkdtempSync(path.join(os.tmpdir(),'NEXT-Profile-native-'));
const srcCopy=fs.cpSync,argv=process.argv.slice(),cwd=process.cwd();
// Generated scripts are real; serve large unchanged WWW assets directly from
// source rather than recursively copying them to the user's C: drive.
fs.cpSync=(src,dst,...opts)=>src==='assets'?fs.mkdirSync(path.join(dst,'img'),{recursive:true}):srcCopy(src,dst,...opts);
try{process.argv[2]=output;require('../package-desktop-native-review.cjs')}
finally{fs.cpSync=srcCopy;process.argv=argv;process.chdir(cwd)}
const exe='C:\\Games\\Sample.exe',newExe='C:\\Games\\NewGame.exe',runExe='C:\\Games\\RunningGame.exe';
const adapters=[{adapterId:'gpu-a',name:'Fixture GPU A'},{adapterId:'gpu-b',name:'Fixture GPU B'}];
let profiles=[{name:'Sample Game',exePath:exe,selectedAdapterId:''}],windowsApps=[],requests=[];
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
    if(route==='manager')return response(r,route,{profiles,windowsApps,adapters});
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
  await page.getByText('Welcome',{exact:true}).waitFor();
  assert.equal(requests.length,0,'Home must not fetch game profiles');
  await page.getByText('Games',{exact:true}).click();
  await page.getByRole('button',{name:'Sample Game'}).waitFor();
  assert.deepEqual(requests.map(r=>r.route),['manager','running-games']);
  await page.locator('mat-select[aria-label="Windows GPU preference"]').click();
  await page.getByRole('option',{name:'Fixture GPU B'}).click();
  await page.getByRole('button',{name:'APPLY',exact:true}).click();
  await page.getByText('Restart the program if needed to use the selected GPU.').waitFor();
  assert.equal(requests.find(r=>r.route==='preference/apply').body.selectedAdapterId,'gpu-b');
  await page.getByRole('button',{name:'Restore',exact:true}).click();
  await page.waitForFunction(()=>document.body.innerText.includes('Current: Default'));
  assert.ok(requests.some(r=>r.route==='preference/remove'));
  await page.getByRole('button',{name:'Add a program',exact:true}).click();
  await page.getByRole('button',{name:'NewGame',exact:true}).waitFor();
  await page.getByRole('button',{name:'Remove',exact:true}).click();
  await page.getByText('Remove the selected program and its Windows GPU preference?').waitFor();
  await page.getByRole('button',{name:'OK',exact:true}).click();
  await page.getByRole('button',{name:'NewGame',exact:true}).waitFor({state:'detached'});
  await page.locator('mat-select[aria-label="Running programs"]').click();
  await page.getByRole('option',{name:'Running Game'}).click();
  await page.getByRole('button',{name:'Add',exact:true}).click();
  await page.getByRole('button',{name:'Running Game',exact:true}).waitFor();
  await page.getByRole('tab',{name:'Global Settings'}).click();
  await page.getByText('Not available',{exact:true}).filter({visible:true}).waitFor();
  assert.equal(errors.length,0,errors.join('; '));
  console.log('PASS: generated native Game Profile, picker, running add, GPU apply/reset/remove, tabs; intercepted fixture only.');
 }finally{await b.close()}
})().catch(e=>{console.error(e);process.exitCode=1}).finally(()=>{
 if(path.resolve(output).startsWith(path.resolve(os.tmpdir())+path.sep+'NEXT-Profile-native-'))fs.rmSync(output,{recursive:true,force:true});
});
