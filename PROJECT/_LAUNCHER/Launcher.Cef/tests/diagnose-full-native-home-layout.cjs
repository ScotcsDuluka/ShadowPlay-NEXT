'use strict';
const assert=require('node:assert/strict'),fs=require('node:fs'),path=require('node:path');
const {chromium}=require(process.env.LOCALAPPDATA+'/npm-cache/_npx/a1722018f28f9df2/node_modules/playwright-core');
const out=process.argv[2];const game={gameId:'fixture.supported',displayName:'Supported Fixture',exePath:'C:\\Games\\Fixture.exe',lastPlayedUtcMs:Date.now()};
(async()=>{const b=await chromium.launch({channel:'chrome',headless:true});try{
 const page=await b.newPage({viewport:{width:1679,height:963},serviceWorkers:'block'}),errors=[],requests=[];
 page.setDefaultTimeout(8000);page.on('pageerror',e=>{errors.push(e.message);console.log('PAGEERROR',e.message)});
 await page.addInitScript(()=>{window.cefQuery=({request,onSuccess})=>{const c=JSON.parse(request).command;queueMicrotask(()=>onSuccess(JSON.stringify(c==='LAUNCHER_GET_STATE'?{overlayEnabled:false,overlayApi:{ready:true}}:c==='LAUNCHER_GET_THEME'?{value:'dark'}:c==='LAUNCHER_GET_LANGUAGE'?{language:'en-US'}:{ok:true})))}})
 await page.route('**/*',r=>{const u=new URL(r.request().url());if(u.origin!=='http://127.0.0.1:59321')return r.abort();
 if(u.pathname==='/Duluka/v1/ontology/history')return r.fulfill({json:{games:[game]}});
 if(u.pathname==='/Duluka/v1/ontology/history/play'){requests.push(r.request().postDataJSON());return r.fulfill({json:{launched:true}})}
 if(u.pathname==='/Duluka/v1/gpu/manager')return r.fulfill({json:{profiles:[],windowsApps:[],adapters:[]}});
 const f=decodeURIComponent(u.pathname.slice(1))||'index.html';if(f.includes('..')||f.includes(':'))return r.abort();const target=path.join(out,f);return fs.existsSync(target)&&fs.statSync(target).isFile()?r.fulfill({path:target}):r.abort()});
 await page.goto('http://127.0.0.1:59321/');
 await page.getByText('Welcome to ShadowPlay NEXT',{exact:true}).waitFor();
 await page.locator('.programs-section-title-row').getByText('Game Profile',{exact:true}).waitFor();
 const tile=page.locator('nv-app-program-tile').first();await tile.getByText('Supported Fixture',{exact:true}).waitFor();
const layout=await page.evaluate(()=>[...document.querySelectorAll('#next-native-home,.app-home-layout,nv-hig-marquee,.programs-section,.programs-section-title-row,.programs-carousel,nv-hig-marquee *')].filter(e=>e.getBoundingClientRect().height>100 && (e.tagName==='NV-HIG-MARQUEE'||e.tagName==='IMG'||/marquee|tile|layout|section|background|carousel/i.test(String(e.className||'')))).slice(0,25).map(e=>({tag:e.tagName,cls:e.className,x:e.getBoundingClientRect().x,y:e.getBoundingClientRect().y,w:e.getBoundingClientRect().width,h:e.getBoundingClientRect().height,display:getComputedStyle(e).display,bg:getComputedStyle(e).backgroundColor,ratio:getComputedStyle(e).getPropertyValue('--hig-marquee-ratio'),heightVar:getComputedStyle(e).getPropertyValue('--hig-marquee-container-height')})));console.log('LAYOUT',JSON.stringify(layout));
 await tile.hover();console.log('FIRST HOVER',await tile.locator('button').allTextContents());console.log('TILE',await tile.evaluate(e=>e.outerHTML.slice(0,4500)));await tile.getByRole('button',{name:'Play',exact:true}).click();
 assert.deepEqual(requests,[{gameId:game.gameId}]);
 await page.mouse.move(5,5);await tile.locator('.program-tile-image-container').hover();console.log('HOVER BUTTONS',await tile.locator('button').allTextContents());console.log('DOM',await tile.evaluate(e=>e.outerHTML.slice(0,6500)));await tile.getByRole('button',{name:/settings/i}).click({timeout:8000});
 await page.waitForTimeout(250);
 assert.equal(await page.locator('.app-home-layout').isVisible(),false);
 assert.equal(errors.length,0,errors.join(';'));
 console.log('HOME_REAL_NATIVE_COMPONENT_PASS');
}finally{await b.close()}})().catch(e=>{console.error(e);process.exitCode=1})