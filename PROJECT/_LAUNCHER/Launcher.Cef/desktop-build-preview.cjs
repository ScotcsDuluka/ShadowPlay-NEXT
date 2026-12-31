const fs=require('fs'),path=require('path'),{chromium}=require(process.env.LOCALAPPDATA+'/npm-cache/_npx/a1722018f28f9df2/node_modules/playwright-core');
process.chdir(path.join(__dirname,'www'));
const live=process.argv.includes('--show');
const inventory=()=>JSON.parse(require('child_process').execFileSync('powershell.exe',['-NoProfile','-Command',`
$base=Resolve-Path '../../../Build'
$dev=Join-Path $base 'Build-DEV'
$version=(Get-Item "$dev/Launcher.exe").VersionInfo.FileVersion
$list=@(Get-ChildItem $base -Directory -Filter 'Build-*'|ForEach-Object { $f=Get-Item (Join-Path $_.FullName 'Launcher.exe') -ErrorAction SilentlyContinue;if($f -and $f.VersionInfo.FileVersion -as [version]){$f.VersionInfo.FileVersion}}|Sort-Object {[version]$_} -Descending)
@{version=$version;latest=$list[0];apps=@('Launcher.exe','NEXT Launcher/Launcher.dll','Runtime/CEF128/libcef.dll'|ForEach-Object {$f=Get-Item "$dev/$_" -ErrorAction SilentlyContinue;if($f){$f.Name+'  '+$f.VersionInfo.FileVersion}})}|ConvertTo-Json -Compress`],{windowsHide:true,encoding:'utf8'}));
(async()=>{const b=await chromium.launch({channel:'chrome',headless:!live});try{
 const p=await b.newPage({serviceWorkers:'block',viewport:{width:1152,height:648}});p.on('pageerror',e=>console.log(e.stack.slice(0,330)));p.on('console',c=>{if(c.type()==='error')console.log(c.text().slice(0,400))});
 await p.exposeFunction('readBuilds',inventory);
 await p.route('**/*',r=>{const u=new URL(r.request().url());if(u.origin!=='https://local.invalid')return r.abort();
 const f=decodeURIComponent(u.pathname.slice(1))||'index.html';
 if(f.includes('..')||f.includes(':')||!fs.existsSync(f))return r.abort();
 if(f==='index.html')return r.fulfill({contentType:'text/html',body:fs.readFileSync(f,'utf8').replace(/<link rel="preconnect".*?>/g,'')});
 if(f.startsWith('main.')){
 const m=fs.readFileSync(f,'utf8'),start=m.indexOf('<svg width="0"',m.indexOf('addSvgIconSetLiteral'));
 const sprite=m.slice(start,m.indexOf('</svg>',start)+6);
 return r.fulfill({contentType:'application/javascript',body:m.replace('58108:(St,z,s)=>{"use strict";s.d(z,{','58108:(St,z,s)=>{"use strict";s.d(z,{Grid:()=>un,Card:()=>He,Trail:()=>ii,').replace('i.sG().bootstrapModule(Au).catch(De=>console.error(De))',()=> '('+preview.toString()+')(s,n,i,Dn,yo,Vc,'+JSON.stringify(sprite)+')')})}
 return r.fulfill({path:path.resolve(f)})});
 await p.goto('https://local.invalid/');await p.waitForTimeout(1500);
 console.log(await p.evaluate(()=>[document.body.innerText.slice(0,160),document.querySelectorAll('svg').length,document.querySelector('.nv-app-page')?.clientWidth]));
 if(live){await p.bringToFront();await p.waitForEvent('close',{timeout:0});return}
 p.setDefaultTimeout(8000);
 await p.getByText('Check now',{exact:true}).click();
 await p.waitForFunction(()=>/No newer|Newest local/.test(document.body.innerText));
 await p.getByText('View versions',{exact:true}).click();await p.getByText('CEF runtime').waitFor();await p.getByText('Back',{exact:true}).click();
 await p.getByText('Overlay',{exact:true}).click();await p.getByText('In-game overlay',{exact:true}).waitFor();
 await p.getByText('BUILD',{exact:true}).click();await p.getByText('Local updates').waitFor();await p.waitForTimeout(420);
 await p.screenshot({path:process.env.TEMP+'/NEXT-BUILD.png'});console.log('PASS');
 if(live)await p.waitForEvent('close',{timeout:0});
}finally{await b.close()}})();
function preview(req,ng,browser,animations,root,bar,sprite){
 const icons=req(29370),{of}=req(43848);
 const items=['Overlay','Core','Extras','BUILD'].map((text,type)=>({type,text,svgIconId:['heads_up_display','view_grid','add_square','settings'][type]}));
 const shell=root.ɵcmp,toolbar=shell.directiveDefs().find(d=>d.selectors[0][0]==='nv-app-bar');
 let change,selected=3;const heading=new (req(26513).t)('NEXT Launcher · BUILD');
 class Desktop{constructor(){this.sidebarPageItems=items;this.currentPage=items[3];this.showSidebarSelection=true}routeToPage(e){this.currentPage=items[e.itemType];selected=e.itemType;change()}}
 class Title{constructor(){this.title$=heading;this.loading=true}}
 function adapt(base,type,filter){
 type.ɵfac=()=>new type();
 type.ɵcmp=ng.VBU({type,selectors:base.selectors,template:base.template,decls:base.decls,vars:base.vars,consts:base.consts,styles:base.styles,data:base.data,dependencies:[...base.directiveDefs().filter(filter).map(d=>d.type),...(base.pipeDefs?.()||[]).map(d=>d.type)]});
 }
 adapt(toolbar,Title,d=>d.selectors[0][0]!=='nv-app-banner-notification');
 adapt(shell,Desktop,d=>d.selectors[0][0]==='nv-hig-sidebar');
 const orig=Desktop.ɵcmp.directiveDefs;Desktop.ɵcmp.directiveDefs=()=>[...orig(),Title.ɵcmp];
 class Host{ngDoBootstrap(app){const inj=app.injector;inj.get(icons.tp).addSvgIconSetLiteral(inj.get(browser.up).bypassSecurityTrustHtml(sprite));app.bootstrap(Desktop,document.querySelector('nvapp-root'));
 const {Grid,Card,Trail}=req(58108);
 const overlay=[
 {core:{headline:{text:'In-game overlay'},supportingText:[{text:'Enable the overlay and local services.'}]},trail:{elementType:Trail.Switch,toggleState:true}},
 {core:{headline:{text:'Overlay UI'},supportingText:[{text:'NEXT'}]}},
 {core:{headline:{text:'Overlay service'}},trail:{elementType:Trail.TextButton,primaryButton:{text:'Open overlay'}}}
 ];
 const row=(text,detail,action)=>({core:{headline:{text},supportingText:[{text:detail}]},...(action?{trail:{elementType:Trail.TextButton,primaryButton:{text:action}}}:{})});
 let data=overlay,info,checked=false,detail=false,view;
 change=()=>{
 heading.next('NEXT Launcher · '+items[selected].text);
 data=selected===3&&info?(detail?[row('Application files',info.apps[0],'Back'),row('Launcher engine',info.apps[1]),row('CEF runtime',info.apps[2])]:[
 row('NEXT Launcher','Build-DEV  ·  '+info.version),
 row('Application files',info.apps.length+' components detected','View versions'),
 row('Local updates',checked?(info.latest===info.version?'No newer Launcher found in local builds.':'Newest local version  ·  '+info.latest):'Compare Launcher versions in local build folders.','Check now')
 ]):selected===0?overlay:[row(items[selected].text,'Preview only'),row('NEXT Launcher','Build-DEV'),row('Version',info?.version||'')];
 view?.changeDetectorRef.detectChanges();
 };
 class Rows{}
 Rows.ɵfac=()=>new Rows();
 Rows.ɵcmp=ng.VBU({type:Rows,selectors:[['launcher-rows']],styles:Grid.ɵcmp.styles,consts:[[1,'grid']],decls:6,vars:3,dependencies:[Card],template(f){if(f&1)for(let i=0;i<3;i++){ng.j41(i*2,'div',0);ng.nrm(i*2+1,'nv-hig-list-item');ng.k0s()}if(f&2)data.forEach((v,i)=>{ng.R7$(i?2:1);ng.Y8G('cardData',v)})}});
 const panel=document.querySelector('.nv-app-page');
 view=app.bootstrap(Rows,panel);
 panel.addEventListener('click',async e=>{
 if(selected!==3||!e.target.closest('button'))return;
 const index=Array.from(panel.querySelectorAll('nv-hig-list-item')).indexOf(e.target.closest('nv-hig-list-item'));
 if(index===2){info=await window.readBuilds();checked=true}else detail=!detail;
 change()
 });
 window.readBuilds().then(i=>{info=i;change()})}}
 Host.ɵfac=()=>new Host();Host.ɵmod=ng.$C({type:Host});
 Host.ɵinj=ng.G2t({imports:[req(94485).q1,browser.Bb,animations,req(96542).h.forRoot(),icons.m_,req(44186).uc,req(44296).bB,req(47973).wG],providers:[{provide:req(58108).uh,useValue:{}},
 {provide:req(92602).J6,useValue:{getLogger:()=>console}},
 {provide:req(92602).iH,useValue:{localeChanged:of('en'),isRTLLayoutEnabled:false}},
 {provide:req(94222).E,useValue:{enabled:false}},
 {provide:req(21684).c,useValue:{}},{provide:req(68868).p,useValue:{lastFocusOrigin:'keyboard'}}]});
 browser.sG().bootstrapModule(Host).catch(e=>console.error(e.stack))
}
