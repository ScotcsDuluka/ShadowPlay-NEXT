'use strict';
const assert=require('node:assert/strict'),fs=require('node:fs'),path=require('node:path');
const {chromium}=require(process.env.LOCALAPPDATA+'/npm-cache/_npx/a1722018f28f9df2/node_modules/playwright-core');
const out=process.argv[2];
(async()=>{
 const browser=await chromium.launch({channel:'chrome',headless:true});
 try{
 const page=await browser.newPage({viewport:{width:1600,height:900},serviceWorkers:'block'});
 const uri=await page.evaluate(()=>{const c=document.createElement('canvas');c.width=32;c.height=20;const x=c.getContext('2d');x.fillStyle='#339900';x.fillRect(0,0,32,20);return c.toDataURL('image/webp')});
 assert.match(uri,/^data:image\/webp;base64,/);
 const base={exePath:'C:\\Games\\Fixture.exe',lastPlayedUtcMs:Date.now(),artworkDataUri:uri};
 const a={...base,gameId:'fixture.verified',displayName:'Verified Fixture',artworkVerified:true};
 const z={...base,gameId:'fixture.unverified',displayName:'Unverified Fixture',artworkVerified:false};
 const errors=[];page.on('pageerror',e=>errors.push(e.message));
 await page.addInitScript(()=>{window.cefQuery=({request,onSuccess})=>{const c=JSON.parse(request).command;queueMicrotask(()=>onSuccess(JSON.stringify(c==='LAUNCHER_GET_STATE'?{overlayEnabled:false,overlayApi:{ready:true}}:c==='LAUNCHER_GET_THEME'?{value:'dark'}:c==='LAUNCHER_GET_LANGUAGE'?{language:'en-US'}:{ok:true})))}})
 await page.route('**/*',r=>{const u=new URL(r.request().url());if(u.origin!=='http://127.0.0.1:59339')return r.abort();
 if(u.pathname==='/Duluka/v1/ontology/history')return r.fulfill({json:{games:[a,z]}});
 if(u.pathname==='/Duluka/v1/gpu/manager')return r.fulfill({json:{profiles:[],windowsApps:[],adapters:[]}});
 const f=decodeURIComponent(u.pathname.slice(1))||'index.html';if(f.includes('..')||f.includes(':'))return r.abort();const candidate=path.join(out,f);return fs.existsSync(candidate)&&fs.statSync(candidate).isFile()?r.fulfill({path:candidate}):r.abort()});
 await page.goto('http://127.0.0.1:59339/');
 const tiles=page.locator('nv-app-program-tile');
 const yes=tiles.filter({hasText:'Verified Fixture'}).filter({hasNotText:'Unverified Fixture'}),no=tiles.filter({hasText:'Unverified Fixture'});
 await yes.waitFor();await no.waitFor();
 const read=async t=>t.evaluate(e=>[e.outerHTML,...Array.from(e.querySelectorAll('*'),x=>getComputedStyle(x).backgroundImage)].join('\n'));
 const yesArt=await read(yes),noArt=await read(no);
 assert.equal(await yes.locator("img").first().evaluate(el=>getComputedStyle(el).objectFit),"cover","verified artwork must preserve aspect ratio");
 assert.ok(yesArt.includes(uri),'verified native tile did not show WebP data URI: '+yesArt.slice(0,900));
 assert.ok(!noArt.includes(uri),'unverified row rendered supplied image');
 assert.ok(noArt.includes('DefaultGameArt.jpg'),'unverified row did not render fallback');
 assert.deepEqual(errors,[]);
 console.log('ONTOLOGY_ARTWORK_NATIVE_UI_PASS');
 }finally{await browser.close()}
})().catch(e=>{console.error(e);process.exitCode=1});