const fs=require('fs'),path=require('path'),{chromium}=require(process.env.LOCALAPPDATA+'/npm-cache/_npx/a1722018f28f9df2/node_modules/playwright-core');
process.chdir(path.join(__dirname,'www'));
const live=process.argv.includes('--show');
const inventory=()=>JSON.parse(require('child_process').execFileSync('powershell.exe',['-NoProfile','-Command',`
$base=Resolve-Path '../../../Build'
$dev=Join-Path $base 'Build-DEV'
$version=(Get-Item "$dev/Launcher.exe").VersionInfo.FileVersion
$list=@(Get-ChildItem $base -Directory -Filter 'Build-*'|ForEach-Object { $f=Get-Item (Join-Path $_.FullName 'Launcher.exe') -ErrorAction SilentlyContinue;if($f -and $f.VersionInfo.FileVersion -as [version]){$f.VersionInfo.FileVersion}}|Sort-Object {[version]$_} -Descending)
@{version=$version;latest=$list[0];apps=@('Launcher.exe','NEXT Launcher/Launcher.dll','Runtime/CEF128/libcef.dll'|ForEach-Object {$f=Get-Item "$dev/$_" -ErrorAction SilentlyContinue;if($f){$f.Name+'  '+$f.VersionInfo.FileVersion}})}|ConvertTo-Json -Compress`],{windowsHide:true,encoding:'utf8'}));
(async()=>{const b=await chromium.launch({channel:'chrome',headless:!live,args:['--start-maximized']});try{
 const p=await b.newPage({serviceWorkers:'block',viewport:live?null:{width:1679,height:970}});p.on('pageerror',e=>console.log(e.stack.slice(0,330)));p.on('console',c=>{if(c.type()==='error')console.log(c.text().slice(0,400))});
 await p.exposeFunction('readBuilds',inventory);
 await p.route('**/*',r=>{const u=new URL(r.request().url());if(u.origin!=='https://local.invalid')return r.abort();
 const f=decodeURIComponent(u.pathname.slice(1))||'index.html';
 if(f.includes('..')||f.includes(':')||!fs.existsSync(f))return r.abort();
 if(f==='index.html')return r.fulfill({contentType:'text/html',body:fs.readFileSync(f,'utf8').replace(/<link rel="preconnect".*?>/g,'')});
 if(f.startsWith('main.')){
 const g=fs.readFileSync('600.ed58be05d859cbcd.js','utf8');
 const styles=['program-settings','program-profiles','manage-3d-settings'].flatMap(n=>{
 const a=g.slice(g.indexOf('selectors:[["nv-app-'+n+'"]]'));
 const t=a.slice(a.indexOf('styles:[')+7);return JSON.parse(t.slice(0,t.indexOf('"]')+2))});
 const pref=fs.readFileSync('538.d6fa8b26a46525d9.js','utf8');
 for(const n of ['preferences','preferences-features','preferences-overlay-features','language-preference']){
 const part=pref.split('selectors:[["nv-app-'+n+'"]]')[1];const raw=part.slice(part.indexOf('styles:[')+7);styles.push(...JSON.parse(raw.slice(0,raw.indexOf('"]')+2)))}
 const drivers=fs.readFileSync('909.baebfc264d8553b5.js','utf8');
 for(const n of ['driver','driver-preference','driver-summary']){
 const part=drivers.split('selectors:[["nv-app-'+n+'"]]')[1];
 const raw=part.slice(part.indexOf('styles:[')+7);
 styles.push(...JSON.parse(raw.slice(0,raw.indexOf('"]')+2)));
 }
 const m=fs.readFileSync(f,'utf8'),start=m.indexOf('<svg width="0"',m.indexOf('addSvgIconSetLiteral'));
 const sprite=m.slice(start,m.indexOf('</svg>',start)+6);
 return r.fulfill({contentType:'application/javascript',body:m.replace('58108:(St,z,s)=>{"use strict";s.d(z,{','58108:(St,z,s)=>{"use strict";s.d(z,{Grid:()=>un,Card:()=>He,Trail:()=>ii,').replace('i.sG().bootstrapModule(Au).catch(De=>console.error(De))',()=> '('+preview.toString()+')(s,n,i,Dn,yo,Vc,'+JSON.stringify([sprite,styles])+')')})}
 return r.fulfill({path:path.resolve(f)})});
 await p.goto('https://local.invalid/',{waitUntil:'domcontentloaded',timeout:90000});await p.waitForTimeout(1500);
 console.log(await p.evaluate(()=>[document.body.innerText.slice(0,160),document.querySelectorAll('svg').length,document.querySelector('.nv-app-page')?.clientWidth]));
 if(live){await p.locator('nv-hig-sidebar').getByText('Launcher',{exact:true}).click();await p.waitForTimeout(500);await p.screenshot({path:process.env.TEMP+'/NEXT-Preferences.png'});await p.bringToFront();await p.waitForEvent('close',{timeout:0});return}
 p.setDefaultTimeout(8000);
 await p.getByText('Open launcher',{exact:true}).click();
await p.locator('mat-slide-toggle label').click();await p.waitForTimeout(400);console.log(await p.evaluate(()=>document.body.innerText.slice(0,350)));await p.getByText('Switch interface',{exact:true}).click();
await p.getByText('Notifications',{exact:true}).click();await p.getByText('Quiet mode').waitFor();
await p.getByText('About',{exact:true}).click();await p.getByText('Features',{exact:true}).click();
await p.getByText('View games',{exact:true}).click();await p.getByText('OBS Studio',{exact:true}).click();await p.getByText('Change',{exact:true}).click();await p.getByText('Global Settings',{exact:true}).click();await p.locator('.apps-list').waitFor({state:'detached'});await p.getByText('Program Settings',{exact:true}).click();await p.locator('.apps-list').waitFor();await p.getByText('BUILD',{exact:true}).click();await p.getByText('REINSTALL').waitFor();await p.getByLabel('Build channel').click();await p.getByText('CBT 1 ✓').click();await p.waitForTimeout(400);
 await p.screenshot({path:process.env.TEMP+'/NEXT-BUILD.png'});console.log('PASS');
 if(live)await p.waitForEvent('close',{timeout:0});
}finally{await b.close()}})();
function preview(req,ng,browser,animations,root,bar,[sprite,styles]){
 const icons=req(29370),{of}=req(43848);
 const items=['Home','Core','Extras','BUILD','Games','Launcher'].map((text,type)=>({type,text,fontTypeClass:'font-body3',svgIconId:['home','view_grid','add_square','download','tune','settings'][type]}));
 const shell=root.ɵcmp,toolbar=shell.directiveDefs().find(d=>d.selectors[0][0]==='nv-app-bar');
 let change,selected=0;const heading=new (req(26513).t)('NEXT Launcher · BUILD');
 class Desktop{constructor(){this.sidebarPageItems=[0,3,5,4,1,2].map(i=>items[i]);this.currentPage=items[0];this.showSidebarSelection=true}routeToPage(e){this.currentPage=items[e.itemType];selected=e.itemType;change()}}
 class Title{constructor(){this.title$=heading;this.loading=true}}
 function adapt(base,type,filter){
 type.ɵfac=()=>new type();
 type.ɵcmp=ng.VBU({type,selectors:base.selectors,template:base.template,decls:base.decls,vars:base.vars,consts:base.consts,styles:base.styles,data:base.data,dependencies:[...base.directiveDefs().filter(filter).map(d=>d.type),...(base.pipeDefs?.()||[]).map(d=>d.type)]});
 }
 adapt(toolbar,Title,d=>d.selectors[0][0]!=='nv-app-banner-notification');
 adapt(shell,Desktop,d=>d.selectors[0][0]==='nv-hig-sidebar');
 const orig=Desktop.ɵcmp.directiveDefs;Desktop.ɵcmp.directiveDefs=()=>[...orig(),Title.ɵcmp];
 class Host{ngDoBootstrap(app){const inj=app.injector;inj.get(icons.tp).addSvgIconSetLiteral(inj.get(browser.up).bypassSecurityTrustHtml(sprite));const desktop=app.bootstrap(Desktop,document.querySelector('nvapp-root'));
 const actions=document.querySelector('.user-actions');
 function toolbarButton(icon,label,action){
 const btn=document.createElement('button');btn.className='mat-mdc-button mat-button font-button2';btn.setAttribute('aria-label',label);btn.title=label;
 const el=document.createElement('mat-icon');btn.append(el);actions.append(btn);app.bootstrap(icons.An,el).setInput('svgIcon',icon);
 if(label==='Account')btn.append('  LOG IN');btn.onclick=action;
 }
 toolbarButton('share','Overlay',()=>desktop.instance.routeToPage({itemType:5}));
 toolbarButton('account_circle','Account',()=>{heading.next('Account · Sign-in unavailable in preview')});
 const {Grid,Card,Trail}=req(58108);
 const overlay=[
 {core:{headline:{text:'In-game overlay'},supportingText:[{text:'Enable the overlay and local services.'}]},trail:{elementType:Trail.Switch,toggleState:true}},
 {core:{headline:{text:'Overlay UI'},supportingText:[{text:'NEXT'}]}},
 {core:{headline:{text:'Overlay service'}},trail:{elementType:Trail.TextButton,primaryButton:{text:'Open overlay'}}}
 ];
 const row=(text,detail,action)=>({core:{headline:{text},supportingText:[{text:detail}]},...(action?{trail:{elementType:Trail.TextButton,primaryButton:{text:action}}}:{})});
 let enabled=true,tab=0,engine='NEXT',notify=true,quiet=false;let data=overlay,info,checked=false,detail=false,view;
 change=()=>{
 heading.next(selected===4?'Game Profile':items[selected].text);
 settings.hidden=selected!==5;profile.hidden=selected!==4;regular.hidden=selected===5||selected===4||selected===3;build.hidden=selected!==3;
 if(selected===5||selected===4||selected===3)return;
 data=selected===0?[row('Announcements','NEXT Launcher preview · Overlay controls have moved to Launcher.','Open settings'),row('Discover','Game Profile · Explore individual GPU preferences for games and apps.','View games'),row('Discover','Explore the local build manager and compare installed versions.','Explore build')]:
 selected===5?(tab===0?[overlay[0],row('Overlay interface',engine+(overlay[0].trail.toggleState?' · Turn off the overlay to switch interfaces.':''),overlay[0].trail.toggleState?null:'Switch interface'),row('Game profiles','Choose the preferred GPU for each game.','View games')]:tab===1?[
 {...row('Overlay notifications','Show status messages while playing.'),trail:{elementType:Trail.Switch,toggleState:notify}},
 {...row('Quiet mode','Mute pop-ups during gameplay.'),trail:{elementType:Trail.Switch,toggleState:quiet}},row('Preview','Notification preferences are temporary.')]:
 [row('NEXT Launcher',info?.version||'Build-DEV','View build'),row('Overlay interface',engine),row('Preview','Changes apply only to this preview.')]):[row(items[selected].text,'Preview only'),row('NEXT Launcher','Build-DEV'),row('Version',info?.version||'')];
 view?.changeDetectorRef.detectChanges();
 };
 class Rows{constructor(){this.records=null}}
 Rows.ɵfac=()=>new Rows();
 Rows.ɵcmp=ng.VBU({type:Rows,selectors:[['launcher-rows']],styles:Grid.ɵcmp.styles,consts:[[1,'grid']],decls:6,vars:3,dependencies:[Card],template(f,ctx){if(f&1)for(let i=0;i<3;i++){ng.j41(i*2,'div',0);ng.j41(i*2+1,'nv-hig-list-item');ng.bIt('toggleClicked',()=>{if(selected!==5)return;if(tab===0)overlay[0].trail.toggleState=!enabled;else if(i===0)notify=!notify;else quiet=!quiet;enabled=overlay[0].trail.toggleState;change()});ng.k0s();ng.k0s()}if(f&2)(ctx.records||data).forEach((v,i)=>{ng.R7$(i?2:1);ng.Y8G('cardData',v)})}});
 const panel=document.querySelector('.nv-app-page');
 const settings=document.createElement('div'),regular=document.createElement('div'),profile=document.createElement('div');
 panel.replaceChildren(settings,regular,profile);
 view=app.bootstrap(Rows,regular);
 const games=['identityV.exe','OBS Studio','Secret Neighbor','Zenless Zone Zero','Muck','Valorant','Eternal Return','Counter-Strike 2','Genshin Impact','dwrg.exe','Roblox'].map(name=>({name,exePath:name,adapterId:0}));
 const defaults={name:'Global Settings',adapterId:1};
 const modes=['Use global settings','Windows default','Power saving','High performance'];
 let game=games[0],global=false;
 const tabs=Object.values(req(68477)).filter(x=>x.ɵcmp&&['mat-tab','mat-tab-group'].includes(x.ɵcmp.selectors[0][0]));
 const slots=[];class SettingsTabs{}
 SettingsTabs.ɵfac=()=>new SettingsTabs();
 SettingsTabs.ɵcmp=ng.VBU({type:SettingsTabs,selectors:[['next-settings']],styles,dependencies:tabs,decls:8,vars:0,consts:[[1,'preferences-container'],['mat-stretch-tabs','false',1,'settings-page-tabs','common-tabs'],['label','Features'],['label','Notifications'],['label','About'],[1,'tab-content']],template(f){if(f&1){ng.j41(0,'div',0)(1,'mat-tab-group',1);for(let i=0;i<3;i++){ng.j41(2+i*2,'mat-tab',2+i);ng.nrm(3+i*2,'div',5);ng.k0s()}ng.k0s()()}}});
 settings.className='nv-app-component-wrapper nested-tab-group-component';
 app.bootstrap(SettingsTabs,settings);
 const tabHost=settings.querySelector('mat-tab-group');
 const scope=tabHost.getAttributeNames().find(x=>x.startsWith('_ngcontent'));
 function node(parent,c,t='',tag='div'){const el=document.createElement(tag);el.setAttribute(scope,'');el.className=c;el.textContent=t;parent.append(el);return el}
 const pages=Array.from({length:3},()=>node(document.createDocumentFragment(),'tab-content'));const insert=()=>{const active=settings.querySelector('.mat-mdc-tab-body-active .tab-content');if(active&&!active.childElementCount){const idx=[...settings.querySelectorAll('[role=tab]')].findIndex(x=>x.getAttribute('aria-selected')==='true');active.append(pages[Math.max(idx,0)])}};new MutationObserver(insert).observe(settings,{childList:true,subtree:true,attributes:true,attributeFilter:['aria-selected','class']});insert();
 const features=node(pages[0],'features-container');
 const section=(parent,name)=>{let x=node(parent,'preference-base');node(x,'font-sub1',name)};
 function toggle(parent,name,desc,on,disabled){
 const el=node(parent,'overlay-features-container');
 class Toggle{};Toggle.ɵfac=()=>new Toggle();const model={...row(name,desc),trail:{elementType:Trail.Switch,toggleState:on,disabled}};
 Toggle.ɵcmp=ng.VBU({type:Toggle,selectors:[['toggle-'+parent.childElementCount+name.length]],styles:Grid.ɵcmp.styles,consts:[[1,'grid']],dependencies:[Card],decls:2,vars:1,template(f){if(f&1){ng.j41(0,'div',0);ng.nrm(1,'nv-hig-list-item');ng.k0s()}if(f&2){ng.R7$();ng.Y8G('cardData',model)}}});
 app.bootstrap(Toggle,el);if(disabled)el.inert=true;
 }
 section(features,'Overlay');toggle(features,'NVIDIA Overlay','Easily capture videos and screenshots, change graphics settings, monitor performance, and more.',false,false);
 node(features,'section-divider mat-divider mat-divider-horizontal');section(features,'Build');toggle(features,'Automatically download builds and let me choose when to install','',false,true);
 function picker(name,values,fn){node(features,'section-divider mat-divider mat-divider-horizontal');section(features,name);const el=node(features,'mat-mdc-select mat-mdc-select-dark-background font-body2','', 'select');el.setAttribute('aria-label',name);values.forEach(v=>el.add(new Option(v,v)));el.onchange=()=>fn(el.selectedIndex)}
 picker('Language',['English - United States','ไทย'],i=>{document.documentElement.lang=i?'th':'en';heading.next(i?'ตัวเรียกใช้งาน':'Launcher')});
 picker('Theme',['Dark','Light'],i=>document.body.classList.toggle('light-theme',!!i));
 section(pages[1],'Notifications');toggle(pages[1],'Build Update','Notify me when a new build is available.',true,false);
 section(pages[2],'NEXT Launcher');node(pages[2],'font-body2','CBT 1 · Version 4.10.1001.1 · CEF 128');
 
 regular.onclick=e=>{
 if(selected===3||!e.target.closest('button'))return;
 const i=[...regular.querySelectorAll('nv-hig-list-item')].indexOf(e.target.closest('nv-hig-list-item'));
 const go=itemType=>desktop.instance.routeToPage({itemType});
 if(selected===0)go([5,4,3][i]);
 else if(selected===5&&tab===0){if(i===1&&!overlay[0].trail.toggleState){engine=engine==='NEXT'?'Legacy':'NEXT';change()}if(i===2)go(4)}
 else if(selected===5&&tab===2)go(3);
 e.stopPropagation()
 };
 class Profiles{}
 Profiles.ɵfac=()=>new Profiles();
 Profiles.ɵcmp=ng.VBU({type:Profiles,selectors:[['next-profiles']],styles,dependencies:tabs,decls:4,vars:0,
 consts:[['mat-stretch-tabs','false'],['label','Program Settings'],['label','Global Settings'],[1,'apps-grid-container']],
 template(f){if(f&1){ng.j41(0,'mat-tab-group',0);ng.bIt('selectedIndexChange',i=>{global=i===1;paint()});ng.nrm(1,'mat-tab',1);ng.nrm(2,'mat-tab',2);ng.k0s();ng.nrm(3,'div',3)}}});
 const rootRef=app.bootstrap(Profiles,profile);
 const base=profile.querySelector('.apps-grid-container'),attr=base.getAttributeNames().find(n=>n.startsWith('_ngcontent'));
 const add=(parent,cls,text='',tag='div')=>{const el=document.createElement(tag);el.setAttribute(attr,'');el.className=cls;el.textContent=text;parent.append(el);return el};
 const build=document.createElement('div');panel.append(build);
 const wrap=add(build,'driver-updates-container'),container=add(wrap,'driver-container');
 const top=add(container,'driver-header'),status=add(top,'driver-page-header font-sub2','Up to date');
 const controls=add(top,'driver-preference-container');
 const channel=add(controls,'driver-type-preference-menu-button font-body2 font-color-secondary mat-button','CBT 1  ▾', 'button');
 channel.setAttribute('aria-label','Build channel');const choices=add(container,'driver-preference-container');choices.hidden=true;
 const opt=add(choices,'mat-button font-body2','CBT 1 ✓','button');
 choices.remove();channel.onclick=()=>{if(choices.isConnected)choices.remove();else top.after(choices);choices.hidden=false;channel.setAttribute('aria-expanded',choices.isConnected)};opt.onclick=()=>{choices.remove();channel.setAttribute('aria-expanded','false');channel.focus()};
 add(controls,'image-separator');
 const refresh=add(controls,'mat-button material-icons update-icon','refresh','button');
 refresh.title='Refresh preview';refresh.onclick=()=>{status.textContent='Checking…';setTimeout(()=>status.textContent='Up to date',600)};
 add(container,'mat-divider mat-divider-horizontal');
 const installed=add(container,'installed-driver'),details=add(installed,'installed-driver-details');
 const summary=add(details,'summary-container');
 add(summary,'summary-header font-sub1','Installed - NEXT Launcher · CBT 1');
 add(summary,'summary-desc font-body3 font-color-secondary','Version: 4.10.1001.1');
 const reinstall=add(installed,'mat-button font-button2','REINSTALL','button');
 reinstall.title='Preview only';reinstall.onclick=()=>{status.textContent='Preview only · No files changed';setTimeout(()=>status.textContent='Up to date',1800)};
 const grid=add(base,'apps-grid'),left=add(grid,'apps-list'),list=add(left,'appList-container program-rows');
 add(list,'apps-filter font-sub1','11/11 Programs');
 const menu=add(list,'program-container'),right=add(grid,'app-settings'),header=add(right,'app-preview geometry-top-rounded-lg'),title=add(header,'settings-list-header font-sub1'),cards=add(right,'settings-scroll-container');
 const buttons=games.map(g=>{
 const btn=add(menu,'program-list-button mat-mdc-button mat-button font-body2','','button');
 const el=add(btn,'program-icon','','mat-icon');app.bootstrap(icons.An,el).setInput('svgIcon','game_controller');
 add(btn,'program-name',g.name,'span');btn.onclick=()=>{game=g;paint()};return btn});
 const origData=data;let profileRows;
 function paint(){
 const entry=global?defaults:game;
 title.textContent=entry.name;
 if(global)left.remove();else grid.prepend(left);right.classList.toggle('fill-left-column',global);
 buttons.forEach((b,i)=>{b.classList.toggle('selected-program',games[i]===game);b.disabled=global});
 const old=data;
 data=[row('GPU preference',modes[entry.adapterId],'Change'),row('Effective preference',modes[entry.adapterId||defaults.adapterId],'Reset'),row('Preview','Changes last for this session only.')];
 if(!profileRows)profileRows=app.bootstrap(Rows,cards);
 profileRows.instance.records=data;profileRows.changeDetectorRef.detectChanges();data=old;
 }
 cards.onclick=e=>{const btn=e.target.closest('button');if(!btn)return;const entry=global?defaults:game;
 entry.adapterId=btn.textContent.trim().toLowerCase()==='reset'?Number(global):(entry.adapterId+1)%4||Number(global);paint()};
 paint();change();
 Promise.resolve({version:'4.10.1001.1'}).then(i=>{info=i;change()})}}
 Host.ɵfac=()=>new Host();Host.ɵmod=ng.$C({type:Host});
 Host.ɵinj=ng.G2t({imports:[req(94485).q1,browser.Bb,animations,req(96542).h.forRoot(),icons.m_,req(68477).RI,req(44186).uc,req(44296).bB,req(47973).wG],providers:[{provide:req(58108).uh,useValue:{}},
 {provide:req(92602).J6,useValue:{getLogger:()=>console}},
 {provide:req(92602).iH,useValue:{localeChanged:of('en'),isRTLLayoutEnabled:false}},
 {provide:req(94222).E,useValue:{enabled:false}},
 {provide:req(21684).c,useValue:{}},{provide:req(68868).p,useValue:{lastFocusOrigin:'keyboard'}}]});
 browser.sG().bootstrapModule(Host).catch(e=>console.error(e.stack))
}
