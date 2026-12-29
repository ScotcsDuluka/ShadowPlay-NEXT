const fs=require('fs'),path=require('path'),out=process.argv[2];const mountGameProfiles=require('./launcher-game-profiles.cjs'),createGameProfileClient=require('./launcher-game-profile-client.cjs'),gameProfileLocales=require('./launcher-game-profile-locales.cjs');process.chdir(path.join(__dirname,'www'));
fs.mkdirSync(out,{recursive:true});
const f='main.ea260a7731f60683.js';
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
 const bundle=m.replace('n.Y8G("ngIf",!We.loading),n.R7$(),n.Y8G("ngIf",!We.loading),n.R7$(),n.Y8G("ngIf",!We.loading)','n.Y8G("ngIf",!We.loading),n.R7$(),n.Y8G("ngIf",false),n.R7$(),n.Y8G("ngIf",!We.loading)').replace('58108:(St,z,s)=>{"use strict";s.d(z,{','58108:(St,z,s)=>{"use strict";s.d(z,{Grid:()=>un,Card:()=>He,Trail:()=>ii,').replace('i.sG().bootstrapModule(Au).catch(De=>console.error(De))',()=> '('+preview.toString()+')(s,n,i,Dn,yo,Vc,'+JSON.stringify([sprite,styles,require(path.join(__dirname,"launcher-locales.cjs")),{overlayUtilityIcon:fs.readFileSync("assets/img/overlay.svg","utf8"),icon_avatar:fs.readFileSync("assets/img/avatar_generic_118.svg","utf8"),driver:fs.readFileSync("assets/img/driver.svg","utf8")},gameProfileLocales])+',('+mountGameProfiles.toString()+'),('+createGameProfileClient.toString()+'))');
if(!bundle.includes('window.__nextOpenOverlay=async()=>'))throw Error('bundle mismatch');
fs.writeFileSync(path.join(out,'desktop.js'),bundle.split('// SIG // Begin signature block')[0]);
// Keep actual lazy WWW chunks. Only export original component constructors in the review package.
for(const name of fs.readdirSync('.').filter(n=>/^\d+\.|^common\./.test(n))){
 let raw=fs.readFileSync(name,'utf8');
 if(name.startsWith('909.'))raw=raw.replace('s.d(me,{DriversModule:()=>hi})','s.d(me,{DriversModule:()=>hi,NativeDriverPreference:()=>Ke,NativeDriverSummary:()=>H})');
 if(name.startsWith('538.'))raw=raw.replace('r.d(J,{PreferencesModule:()=>Dt})','r.d(J,{PreferencesModule:()=>Dt,NativeLanguage:()=>Ct,NativeTheme:()=>Tt,NativeLanguageList:()=>Q})');
 fs.writeFileSync(path.join(out,name),raw);
}
const html=fs.readFileSync('index.html','utf8').replace(/<script type="text\/javascript">[\s\S]*?<\/script>/g,'').replace(/<link rel="preconnect".*?>/g,'').replace(f,'desktop.js');
fs.writeFileSync(path.join(out,'index.html'),html);
for(const name of fs.readdirSync('.').filter(n=>/^(runtime\.|polyfills\.|styles\.|3rdpartylicenses|favicon)/.test(n)))fs.copyFileSync(name,path.join(out,name));
fs.cpSync('assets',path.join(out,'assets'),{recursive:true});fs.copyFileSync(path.join(__dirname,'ui','assets','next-welcome-brand.jpg'),path.join(out,'assets','img','next-welcome.jpg'));fs.mkdirSync(path.join(out,'fonts'),{recursive:true});fs.copyFileSync(path.join(__dirname,'ui','fonts','MiSansThai.ttf'),path.join(out,'fonts','MiSansThai.ttf'));fs.writeFileSync(path.join(out,'native-frame.marker'),'NEXT Launcher: native Win32 frame');
async function preview(req,ng,browser,animations,root,bar,[sprite,styles,customLocales,headerIcons,gameProfileLocales],mountGameProfiles,createGameProfileClient){
 await Promise.all([req.e(109),req.e(76),req.e(538),req.e(880),req.e(909)]);
 const NativePreference=req(81728).I, nativeSettings=req(99538);
 const nativeLanguage=nativeSettings.NativeLanguage, nativeLocaleList=nativeSettings.NativeLanguageList, nativeTheme=nativeSettings.NativeTheme,nativeDrivers=req(75909),nativeDriverPreference=nativeDrivers.NativeDriverPreference,nativeDriverSummary=nativeDrivers.NativeDriverSummary;
 if(!nativeLanguage||!nativeTheme)throw Error('Native WWW selectors unavailable');

 const icons=req(29370),{of}=req(43848);
 const items=['menu.home','Core','Extras','nextLauncher.build','manage3dSettings.filterByGames','toolbar.settings'].map((text,type)=>({type,text,fontTypeClass:'font-body3',svgIconId:['home','view_grid','add_square','driver','tune','settings'][type]}));
 const shell=root.ɵcmp,toolbar=shell.directiveDefs().find(d=>d.selectors[0][0]==='nv-app-bar');
 let change,selected=0,refreshLanguage=()=>{},refreshTheme=()=>{},titleInstance,openBusy=false,profileTab=0,syncProfilePage=()=>{};const heading=new (req(26513).t)('NEXT Launcher · BUILD');
 class Desktop{constructor(){this.sidebarPageItems=[0,3,4,5].map(i=>items[i]);this.currentPage=items[0];this.showSidebarSelection=true}routeToPage(e){this.currentPage=items[e.itemType];selected=e.itemType;change();if(selected===5){refreshLanguage();refreshTheme()}}}
 class Title{constructor(){titleInstance=this;this.title$=heading;this.loading=false;this.user={isAuthenticated:false};this.overlayToolTip='nextLauncher.openOverlay';this.overlayInProcess=false;this.ssoLoginHint=null;this.showNvSearch=false;this.isGassistEnabled=false;this.isBugReportAvailable=false;}handleOverlayClick(){window.__nextOpenOverlay?.()}login(){window.__nextAccount?.()}goToAccount(){window.__nextAccount?.()}logout(){}openFeedbackDialog(){}openBugReportDialog(){}}
 function adapt(base,type,filter){
 type.ɵfac=()=>new type();
 type.ɵcmp=ng.VBU({type,selectors:base.selectors,template:base.template,decls:base.decls,vars:base.vars,consts:base.consts,styles:base.styles,data:base.data,dependencies:[...base.directiveDefs().filter(filter).map(d=>d.type),...(base.pipeDefs?.()||[]).map(d=>d.type)]});
 }
 adapt(toolbar,Title,d=>d.selectors[0][0]!=='nv-app-banner-notification');
 adapt(shell,Desktop,d=>d.selectors[0][0]==='nv-hig-sidebar');
 const orig=Desktop.ɵcmp.directiveDefs;Desktop.ɵcmp.directiveDefs=()=>[...orig(),Title.ɵcmp];
 class Host{ngDoBootstrap(app){const inj=app.injector;const translate=inj.get(req(96542).c$);let refreshLabels=()=>{},localeGeneration=0;const t=(k,params)=>translate.instant(k,params);const thaiFontStyle=document.createElement('style');thaiFontStyle.id='next-thai-font';thaiFontStyle.textContent=[400,500,700].map(w=>'@font-face{font-family:NVIDIA;font-style:normal;font-weight:'+w+';font-display:swap;src:url(fonts/MiSansThai.ttf) format("truetype");unicode-range:U+0E00-0E7F}').join('');const setLocale=lang=>{const generation=++localeGeneration;return fetch('assets/i18n/'+lang+'.json').then(r=>r.json()).then(data=>{if(generation!==localeGeneration)return;const words=customLocales[lang]||customLocales.en_US;data.nextLauncher=Object.fromEntries(['welcome','build','gameProfile','openOverlay','service','synced','pending','overlayDescription','themeDescription','tagline'].map((key,i)=>[key,words[i]]));Object.assign(data.nextLauncher,lang==='th_TH'?{diagnosticSection:'ทั่วไป',diagnosticTitle:'ช่วยปรับปรุง NEXT',diagnosticDescription:'ส่งข้อมูลวินิจฉัยแบบสรุปไป Duluka Studios เมื่อเปิดเท่านั้น: จำนวนครั้งที่เปิด/ปิดการแสดงผล กลุ่มอัตรา paint/callback ขณะ Overlay แสดงผล (ไม่ใช่ FPS จอ) จำนวน Present ที่ Native ขอ/สำเร็จ/ตกหล่น และข้อผิดพลาด ไม่ส่ง Log ดิบ รหัสผ่าน ไฟล์บันทึก หรือข้อมูลระบุเครื่อง ส่งทุก 1 นาทีเมื่อ Launcher ทำงาน และเก็บไม่เกิน 7 วัน',diagnosticOff:'ปิดการส่งข้อมูล',diagnosticWaiting:'เปิดแล้ว - รอข้อมูลใหม่',diagnosticSent:'ส่งข้อมูลสรุปล่าสุดแล้ว',diagnosticUnavailable:'ส่งไม่สำเร็จ จะไม่ส่งข้อมูลเก่าย้อนหลัง',diagnosticDisabled:'การส่งข้อมูลไม่พร้อมใช้งาน'}:{diagnosticSection:'General',diagnosticTitle:'Help improve NEXT',diagnosticDescription:'Share diagnostic summaries with Duluka Studios only when enabled: visibility transitions, active paint/callback rate samples, native Present call/accepted/drop counts (not display FPS), and error counts. No raw logs, passwords, recordings or device IDs. At most once per minute while Launcher is running; retained up to 7 days.',diagnosticOff:'Sharing is off',diagnosticWaiting:'Enabled - waiting for fresh events',diagnosticSent:'Last summary sent',diagnosticUnavailable:'Upload unavailable - old summaries are not retried',diagnosticDisabled:'Diagnostics are unavailable'});data.toolbar.login=data.toolbar.login+' · Duluka ID';Object.assign(data.nextLauncher,lang==='th_TH'?{overlayMode:'เวอร์ชัน Overlay',overlayModeLocked:'ปิด Overlay ก่อนเปลี่ยนเวอร์ชัน',accountPortalUnavailable:'ไม่สามารถเปิด Duluka ID ในเว็บเบราว์เซอร์ได้'}:{overlayMode:'Overlay version',overlayModeLocked:'Turn off Overlay before switching versions.',accountPortalUnavailable:'Could not open Duluka ID in your browser.'});data.nextLauncher.languageDescription=data.preferences.featureReadiness.languageFeature.description.replace(/NVIDIA\s*App/gi,'NEXT Launcher');data.nextLauncherGpu=gameProfileLocales[lang]||gameProfileLocales.en_US;translate.setTranslation(lang,data);translate.use(lang);document.documentElement.lang=lang.replace('_','-');if(/^th(?:[-_]|$)/i.test(lang)){if(!thaiFontStyle.isConnected)document.head.append(thaiFontStyle)}else thaiFontStyle.remove();refreshLabels();});};setLocale('en_US').catch(()=>{});inj.get(icons.tp).addSvgIconSetLiteral(inj.get(browser.up).bypassSecurityTrustHtml(sprite));for(const [name,svg] of Object.entries(headerIcons))inj.get(icons.tp).addSvgIconLiteral(name,inj.get(browser.up).bypassSecurityTrustHtml(svg));const desktop=app.bootstrap(Desktop,document.querySelector('nvapp-root'));
 const rpc=(command,onSuccess=()=>{},onFailure=()=>{},payload={})=>{
 if(typeof window.cefQuery!=='function'){onFailure(503,'Launcher bridge offline');return}
 window.cefQuery({request:JSON.stringify({command,...payload}),onSuccess,onFailure});
 };
 const request=(command,payload={})=>new Promise((resolve,reject)=>rpc(command,raw=>{try{const v=JSON.parse(raw);if(v?.ok===false)throw Error('Rejected');resolve(v)}catch(e){reject(e)}},(code,message)=>reject(Error(message||String(code))),payload));
  const cmds=req(20924).Ts.Common, Observable=req(17053).c, originalThemes=req(92602).m1;
 const themeService=new (req(92602).gB)({getLogger:()=>console},{executeCommand(command,args){
 let action,payload={};
 if(command===cmds.Nvkvstorage.Read)action='LAUNCHER_GET_THEME';
 else if(command===cmds.Nvkvstorage.Write){action='LAUNCHER_SET_THEME';payload={value:args.value}}
 else if(command===cmds.Nvkvstorage.Delete){action='LAUNCHER_SET_THEME';payload={value:'dark'}}
 else if(command===cmds.Applicationcontrol.SetCEFWindowTheme){action='LAUNCHER_APPLY_FRAME_THEME';payload={value:args.systemTheme}}
 return new Observable(sub=>{if(!action){sub.error(Error('Unsupported theme bridge call'));return}rpc(action,raw=>{try{const v=JSON.parse(raw);if(v?.ok===false)throw Error('Rejected');sub.next(v);sub.complete()}catch(e){sub.error(e)}},(code,message)=>sub.error(Error(message||String(code))),payload)});
 }},{window});
 document.querySelector('nv-app-bar').classList.add('isLtr'); function decorateAccount(){const account=document.querySelector('.app-bar button.user-info');if(!account)return;account.setAttribute('role','button');account.setAttribute('aria-label',t('toolbar.login'));account.setAttribute('title',t('toolbar.login'));account.setAttribute('tabindex','0');account.removeAttribute('aria-checked');account.removeAttribute('aria-pressed');}decorateAccount();
 window.__nextOpenOverlay=async()=>{
 if(openBusy||overlayBusy)return;openBusy=true;overlayBusy=true;renderEngine();let openSuccess=false;
 titleInstance.overlayInProcess=true;titleInstance.overlayToolTip='layout.features.overlay.clickToEnable';desktop.changeDetectorRef.detectChanges();
 const report=key=>{if(overlayStatus)setMessage(overlayStatus,key)};const bounded=(command,payload={},ms=4000)=>{let timer;return Promise.race([request(command,payload),new Promise((_,reject)=>{timer=setTimeout(()=>reject(Error('Overlay request timed out')),ms)})]).finally(()=>clearTimeout(timer))};
 try{
 let current=await bounded('LAUNCHER_GET_STATE');
 if(typeof current.overlayEnabled!=='boolean')throw Error('Overlay state unavailable');
 if(!current.overlayEnabled){report('common.enabling');await bounded('LAUNCHER_SET_OVERLAY',{value:true});}
 // Poll only while an explicit enable/open operation is pending, and only
 // the actual bridge state can establish readiness.
 const deadline=Date.now()+18000;
 while(!(current.overlayEnabled===true&&current.overlayApi?.ready===true)){
  if(Date.now()>=deadline)throw Error('Overlay did not become ready');
  await new Promise(r=>setTimeout(r,400));current=await bounded('LAUNCHER_GET_STATE');
 }
 report('layout.features.overlay.clickToEnable');await bounded('LAUNCHER_OPEN_OVERLAY',{},20000);openSuccess=true;report('');
 }catch(e){desktop.instance.routeToPage({itemType:5});console.warn('Overlay open failed',e);report('layout.features.overlay.unableToOpenOverlay');}
 finally{openBusy=false;overlayBusy=false;titleInstance.overlayInProcess=false;titleInstance.overlayToolTip='nextLauncher.openOverlay';desktop.changeDetectorRef.detectChanges();if(openSuccess)await update();}
 };
  let accountBusy=false;window.__nextAccount=async()=>{if(accountBusy)return;accountBusy=true;try{await request('LAUNCHER_OPEN_ACCOUNT_PORTAL');}catch(e){console.warn('Account portal unavailable',e);desktop.instance.routeToPage({itemType:5});toggleError='nextLauncher.accountPortalUnavailable';showOverlayStatus();}finally{accountBusy=false;}};
 // Window title, icon, min/max/close and border are painted by the actual native host.
 change=()=>{heading.next(selected===4?'nextLauncher.gameProfile':items[selected].text);settings.hidden=selected!==5;profile.hidden=selected!==4;home.hidden=selected!==0;build.hidden=selected!==3;syncProfilePage();};
 const panel=document.querySelector('.nv-app-page'); const rwd=()=>{const rootEl=document.documentElement,w=window.innerWidth,side=document.querySelector('nv-hig-sidebar')?.getBoundingClientRect().width||80;rootEl.style.setProperty('--rwd-container-width',w+'px');rootEl.style.setProperty('--rwd-sidebar-width',side+'px');};rwd();window.addEventListener('resize',rwd);
 const settings=document.createElement('div'),profile=document.createElement('div'),home=document.createElement('div'),build=document.createElement('div');home.hidden=true;
 panel.replaceChildren(settings,profile,home,build);const marqueeRef=app.bootstrap(req(77970).w,home);marqueeRef.instance.pause();marqueeRef.setInput('enableAnimation',false);marqueeRef.setInput('imageOverrides',{formatImages:false,globalFallbackImageUrl:'assets/img/next-welcome.jpg'});marqueeRef.setInput('gradientOverrides',{bottomEdge:true,leftEdge:true,leftMerge:true,backgroundOverhang:false});function paintWelcome(){marqueeRef.setInput('tileData',[{id:'next-welcome',title:t('nextLauncher.welcome'),heroImage:'assets/img/next-welcome.jpg',marqueeHeroImage:'assets/img/next-welcome.jpg',fallbackImage:'assets/img/next-welcome.jpg',type:'FullBleedImage',body:t('nextLauncher.tagline'),actions:[]}]);marqueeRef.changeDetectorRef.detectChanges();}
 const tabs=Object.values(req(68477)).filter(x=>x.ɵcmp&&['mat-tab','mat-tab-group'].includes(x.ɵcmp.selectors[0][0]));
 const slots=[];class SettingsTabs{constructor(){this.labels=['Features','Notifications','About']}}
 SettingsTabs.ɵfac=()=>new SettingsTabs();
 SettingsTabs.ɵcmp=ng.VBU({type:SettingsTabs,selectors:[['next-settings']],styles,dependencies:tabs,decls:8,vars:3,consts:[[1,'preferences-container'],['mat-stretch-tabs','false','animationDuration','0ms',1,'settings-page-tabs','common-tabs'],['label','Features'],['label','Notifications'],['label','About'],[1,'tab-content']],template(f,c){if(f&1){ng.j41(0,'div',0)(1,'mat-tab-group',1);for(let i=0;i<3;i++){ng.j41(2+i*2,'mat-tab',2+i);ng.nrm(3+i*2,'div',5);ng.k0s()}ng.k0s()()}if(f&2){ng.R7$(2);ng.Y8G('label',c.labels[0]);ng.R7$(2);ng.Y8G('label',c.labels[1]);ng.R7$(2);ng.Y8G('label',c.labels[2])}}});
 settings.className='nv-app-component-wrapper nested-tab-group-component';
 const settingsRef=app.bootstrap(SettingsTabs,settings);
 const tabHost=settings.querySelector('mat-tab-group');
 const scope=tabHost.getAttributeNames().find(x=>x.startsWith('_ngcontent'));
 const messages=new Map();function setMessage(el,key='',params){messages.set(el,{key,params});el.textContent=key?t(key,params):'';}function node(parent,c,initial='',tag='div'){const el=document.createElement(tag);el.setAttribute(scope,'');el.className=c;if(initial)setMessage(el,initial);parent.append(el);return el}
 const pages=Array.from({length:3},()=>node(document.createDocumentFragment(),'features-container'));const insert=()=>{const active=settings.querySelector('.mat-mdc-tab-body-active .tab-content');if(active&&!active.childElementCount){const idx=[...settings.querySelectorAll('[role=tab]')].findIndex(x=>x.getAttribute('aria-selected')==='true');active.append(pages[Math.max(idx,0)])}};new MutationObserver(insert).observe(settings,{childList:true,subtree:true,attributes:true,attributeFilter:['aria-selected','class']});insert();
 const features=pages[0];
 let state=null, overlayRef, overlayStatus, overlayBusy=false, previousApiReady=false, toggleError='';function showOverlayStatus(){if(toggleError)setMessage(overlayStatus,toggleError);else setMessage(overlayStatus,'');}
 function prefModel(name,header,descriptions=[],section=false,toggle=null){return {featureName:name,header,descriptions,isSectionFeature:section,...(toggle?{toggle}: {})};}
 function mountPref(parent,model){
 const el=document.createElement('next-native-preference');parent.append(el);
 class BoundPreference{constructor(){this.model=model}}
 BoundPreference.ɵfac=()=>new BoundPreference();
 BoundPreference.ɵcmp=ng.VBU({type:BoundPreference,selectors:[['next-native-preference']],dependencies:[NativePreference],decls:1,vars:1,template(f,x){if(f&1){ng.j41(0,'nv-app-preference-base');ng.k0s()}if(f&2)ng.Y8G('featureReadyState',x.model)}});
 const ref=app.bootstrap(BoundPreference,el);
 return {changeDetectorRef:ref.changeDetectorRef,setInput(name,value){ref.instance.model=value}};

 }
 const section=(parent,name,descriptions=[])=>{let x=node(parent,'preference-base');return mountPref(x,prefModel(name,name,descriptions,true))};
 function toggle(parent,name,desc,on,disabled,featureName=name,classes='feature'){
 const el=node(parent,'overlay-features-container'),item=node(el,'overlay-features'),host=node(item,classes);
 return mountPref(host,prefModel(featureName,name,desc?[desc]:[],false,{visible:true,value:on,disabled}));}
 function divider(parent){const d=node(parent,'section-divider','','mat-divider');app.bootstrap(req(44224).q,d);}
 section(features,'layout.features.overlay.title');overlayRef=toggle(features,'Overlay','nextLauncher.overlayDescription',false,true,'next-overlay');
 overlayStatus=node(features,'font-body2 font-color-secondary','');
 const engineRow=node(features,'preference-base-section');
 // Reuse the exact shipped WWW nv-app-theme-preference template, styles, and
 // Material Select/Option implementations, as for native Language and Theme.
 const engineModes=[{key:'next',name:'NEXT Overlay'},{key:'legacy',name:'NEXT ShadowPlay'}];
 class EnginePreference{
  constructor(){this.themeFeatureSection=prefModel('next-overlay-mode','nextLauncher.overlayMode',[],true);this.translatedThemes=engineModes;this.selectedTheme=engineModes[0];this.control=null;}
  onThemeChange(event){void chooseEngine(event?.value?.key);}
 }
 adapt(nativeTheme.ɵcmp,EnginePreference,()=>true);
 const engineSelectType=nativeTheme.ɵcmp.directiveDefs().find(d=>d.selectors[0][0]==='mat-select').type;
 // Capture the actual original Material control for real disabled state,
 // including keyboard handling; no custom HTML/CSS picker or inert overlay.
 EnginePreference.ɵcmp.viewQuery=(f,x)=>{if(f&1)ng.GBs(engineSelectType,5);if(f&2){let q;ng.mGM(q=ng.lsd())&&(x.control=q.first);}};
 const engineRef=app.bootstrap(EnginePreference,engineRow);
 const engineHint=node(engineRow,'font-body2 font-color-secondary','');
 engineHint.setAttribute('role','status');engineHint.setAttribute('aria-live','polite');
 function renderEngine(){
  const x=engineRef.instance,allowed=!!state&&!overlayBusy&&state.overlayEnabled===false;
  if(state)x.selectedTheme=engineModes.find(m=>m.key===state.overlayUi)||engineModes[0];
  const control=x.control;
  if(!control)throw Error('Native WWW Overlay select unavailable');
  control.disabled=!allowed;control.ariaLabel=t('nextLauncher.overlayMode');
  // The native control may have changed its internal value before an RPC was
  // rejected; explicitly resync it even when Angular's model identity is unchanged.
  control.value=x.selectedTheme;
  if(!allowed)control.close();
  engineRef.changeDetectorRef.detectChanges();
  setMessage(engineHint,state?.overlayEnabled===true?'nextLauncher.overlayModeLocked':'');
 }
 async function chooseEngine(key){
  if(!state||overlayBusy||state.overlayEnabled!==false||!engineModes.some(m=>m.key===key)||state.overlayUi===key){renderEngine();return;}
  overlayBusy=true;renderEngine();
  try{const result=await request('LAUNCHER_SET_OVERLAY_UI',{value:key});if(!result.ok)throw Error('Overlay selection not saved');toggleError='';}
  catch(e){toggleError='common.somethingWentWrong';}
  finally{overlayBusy=false;await update();}
 }
 renderEngine();
 divider(features);section(features,'nextLauncher.diagnosticSection');
 const diagnosticRef=toggle(features,'nextLauncher.diagnosticTitle','nextLauncher.diagnosticDescription',false,true,'next-diagnostics');
 const diagnosticStatus=node(features,'font-body2 font-color-secondary','');let diagnosticBusy=false,diagnosticState=null;
 function renderDiagnostic(){const d=diagnosticState||{};diagnosticRef.setInput('featureReadyState',prefModel('next-diagnostics','nextLauncher.diagnosticTitle',['nextLauncher.diagnosticDescription'],false,{visible:true,value:d.enabled===true,disabled:diagnosticBusy||d.available!==true}));diagnosticRef.changeDetectorRef.detectChanges();const key=!d.available?'diagnosticDisabled':!d.enabled?'diagnosticOff':d.status==='sent'?'diagnosticSent':d.status==='unavailable'?'diagnosticUnavailable':'diagnosticWaiting';setMessage(diagnosticStatus,'nextLauncher.'+key)}
 async function refreshDiagnostic(){if(diagnosticBusy)return;try{diagnosticState=await request('LAUNCHER_GET_DIAGNOSTICS')}catch(e){diagnosticState=null}renderDiagnostic()}
 window.__nextDiagnosticToggle=async(value)=>{if(diagnosticBusy||!diagnosticState?.available)throw Error('Diagnostics unavailable');diagnosticBusy=true;try{diagnosticState=await request('LAUNCHER_SET_DIAGNOSTICS',{value});if(diagnosticState.enabled!==value)throw Error('Consent declined or change failed')}finally{diagnosticBusy=false;await refreshDiagnostic();setTimeout(()=>{renderDiagnostic();app.tick()},0)}};
 refreshDiagnostic();setInterval(refreshDiagnostic,30000);
 
 async function update(){try{state=await request('LAUNCHER_GET_STATE');const api=state.overlayApi||{},known=typeof state.overlayEnabled==='boolean';if(api.ready&&!previousApiReady)refreshLanguage();previousApiReady=!!api.ready;refreshTheme();
 showOverlayStatus();
 overlayRef.setInput('featureReadyState',prefModel('next-overlay','Overlay',['nextLauncher.overlayDescription'],false,{visible:true,value:state.overlayEnabled===true,disabled:!known||overlayBusy}));
 overlayRef.changeDetectorRef.detectChanges();renderEngine();
 }catch(e){state=null;setMessage(overlayStatus,'common.notAvailable');overlayRef.setInput('featureReadyState',prefModel('next-overlay','Overlay',['nextLauncher.overlayDescription'],false,{visible:true,value:false,disabled:true}));overlayRef.changeDetectorRef.detectChanges();renderEngine()}}
 window.__nextOverlayToggle=async function(value){if(overlayBusy||!state)throw Error('Launcher unavailable');overlayBusy=true;renderEngine();toggleError='';setMessage(overlayStatus,'');try{await request('LAUNCHER_SET_OVERLAY',{value});const actual=await request('LAUNCHER_GET_STATE');if(actual.overlayEnabled!==value)throw Error('Overlay setting was not saved');}catch(e){console.warn('Overlay setting failed',e);toggleError='common.somethingWentWrong';throw e;}finally{overlayBusy=false;await update()}}
 update();setInterval(update,4000);
 
 function picker(parent,name,original,values,initial,fn){
 divider(parent);const el=node(parent,'preference-base-section');
 class Picker{constructor(){if(name==='Language'){this.languageFeatureSection=prefModel('language','preferences.featureReadiness.languageFeature.header',['nextLauncher.languageDescription'],true);this.supportedLanguages=values.map(v=>({...v}));this.changedLanguage=values[initial].name}else{this.themeFeatureSection=prefModel('theme','preferences.featureReadiness.themeFeature.header',['nextLauncher.themeDescription'],true);this.translatedThemes=values.map(v=>({...v}));this.defaultThemeNameFormatted='Dark (Default)';this.selectedTheme=this.translatedThemes[initial];}}setEditMode(v){this.changedLanguage=v;fn(values.find(x=>x.name===v)?.code,this)}onThemeChange(event){fn(event.value,this)}}
 adapt(original.ɵcmp,Picker,()=>true);const ref=app.bootstrap(Picker,el);return ref;
 }
 const languageChoices=nativeLocaleList.map(v=>({...v})), initialLanguage=languageChoices.findIndex(v=>v.code==='en-US');
 let languageRef,languageBusy=false,savedLanguage='en-US';
 function selectLocale(code){const choice=languageChoices.find(x=>x.code===String(code||'').replace('_','-'));if(!choice)return Promise.resolve();savedLanguage=choice.code;languageRef.instance.changedLanguage=choice.name;languageRef.changeDetectorRef.detectChanges();return setLocale(choice.code.replace('-','_'));}
 languageRef=picker(features,'Language',nativeLanguage,languageChoices,initialLanguage,async(lang,picker)=>{if(!lang||languageBusy)return;languageBusy=true;try{const result=await request('LAUNCHER_SET_LANGUAGE',{language:lang});const read=await request('LAUNCHER_GET_LANGUAGE');await selectLocale(read.language||lang);setMessage(languageStatus,'');}catch(e){await selectLocale(savedLanguage);setMessage(languageStatus,'common.somethingWentWrong');}finally{languageBusy=false}});
 const languageStatus=node(features,'font-body2 font-color-secondary','');
 refreshLanguage=async()=>{if(languageBusy)return;languageBusy=true;try{const result=await request('LAUNCHER_GET_LANGUAGE');if(result.language)await selectLocale(result.language);setMessage(languageStatus,'');}catch(e){}finally{languageBusy=false}};
 refreshLanguage();
 let themeRef,themeBusy=false,themeReadBusy=false,themeGeneration=0;
 function syncThemePicker(){if(!themeRef)return;const key=themeService.getCurrentTheme()?.key||"dark";themeRef.instance.selectedTheme=themeRef.instance.translatedThemes.find(t=>t.key===key)||themeRef.instance.translatedThemes[0];themeRef.changeDetectorRef.detectChanges();}
 function applySharedTheme(key){const choice=originalThemes.find(t=>t.key===key)||originalThemes[0];if(themeService.getCurrentTheme()?.key===choice.key){syncThemePicker();return;}if(themeService.listeningToSystemThemeChanges)themeService.unsubscribeFromSystemThemeChanges();themeService.currentTheme=choice;if(choice.isSystemTheme){themeService.systemTheme=themeService.getSystemTheme();themeService.applyThemeToBody(themeService.systemTheme);themeService.listenToSystemThemeChanges();}else themeService.applyThemeToBody(choice);syncThemePicker();}
 themeRef=picker(features,"Theme",nativeTheme,originalThemes,0,async(theme,picker)=>{if(themeBusy)return;const key=theme?.key;if(!originalThemes.some(t=>t.key===key))return;themeBusy=true;++themeGeneration;try{const result=await request("LAUNCHER_SET_THEME",{value:key});const read=await request("LAUNCHER_GET_THEME");applySharedTheme(read.value||key);setMessage(themeStatus,"");}catch(e){syncThemePicker();setMessage(themeStatus,"common.somethingWentWrong");}finally{themeBusy=false}});
 const themeStatus=node(features,"font-body2 font-color-secondary","");
 refreshTheme=async()=>{if(themeBusy||themeReadBusy)return;themeReadBusy=true;const generation=themeGeneration;try{const result=await request("LAUNCHER_GET_THEME");if(generation!==themeGeneration||themeBusy)return;applySharedTheme(result.value||"dark");setMessage(themeStatus,"");}catch(e){if(generation===themeGeneration&&!themeBusy&&!themeService.getCurrentTheme())applySharedTheme("dark");}finally{themeReadBusy=false}};
 refreshTheme();window.addEventListener("focus",refreshTheme);document.addEventListener("visibilitychange",()=>{if(!document.hidden)refreshTheme()});

 section(pages[2],'NEXT Launcher');node(pages[2],'font-body2','');pages[2].lastChild.textContent='CBT 1';
 class Profiles{constructor(){this.labels=['Program Settings','Global Settings']}setTab(i){profileTab=i;syncProfilePage()}}
 Profiles.ɵfac=()=>new Profiles();
 Profiles.ɵcmp=ng.VBU({type:Profiles,selectors:[['next-profiles']],styles,dependencies:tabs,decls:4,vars:2,
 consts:[['mat-stretch-tabs','false','animationDuration','0ms',1,'graphics-page-tabs','common-tabs',3,'selectedIndexChange'],['label','Program Settings'],['label','Global Settings'],[1,'apps-grid-container']],
 template(f,c){if(f&1){ng.j41(0,'mat-tab-group',0);ng.bIt('selectedIndexChange',i=>c.setTab(i));ng.nrm(1,'mat-tab',1);ng.nrm(2,'mat-tab',2);ng.k0s();ng.nrm(3,'div',3)}if(f&2){ng.R7$();ng.Y8G('label',c.labels[0]);ng.R7$();ng.Y8G('label',c.labels[1])}}});
 profile.className='nv-app-component-wrapper'; const rootRef=app.bootstrap(Profiles,profile);
 const profileBase=profile.querySelector('.apps-grid-container');const gameProfiles=mountGameProfiles({app,ng,req,icons,t,prefModel,adapt,nativeTheme,base:profileBase,createClient:createGameProfileClient});
 const globalProfile=document.createElement('div');globalProfile.className='font-body2 empty-state';globalProfile.style.padding='24px';globalProfile.textContent=t('common.notAvailable');profile.append(globalProfile);
 syncProfilePage=()=>{profileBase.hidden=profileTab!==0;globalProfile.hidden=profileTab!==1;gameProfiles.setActive(selected===4&&profileTab===0)};
 paintWelcome();change();refreshLabels=()=>{for(const [el,{key,params}] of messages){el.textContent=key?t(key,params):'';}paintWelcome();desktop.changeDetectorRef.detectChanges();decorateAccount();renderEngine();settingsRef.instance.labels=['preferences.featureReadiness.title','preferences.notifications.title','preferences.about.title'].map(key=>translate.instant(key));settingsRef.changeDetectorRef.detectChanges();rootRef.instance.labels=['manage3dSettings.programSettings','manage3dSettings.globalSettings'].map(key=>translate.instant(key));rootRef.changeDetectorRef.detectChanges();gameProfiles.localeChanged();globalProfile.textContent=t('common.notAvailable');if(themeRef){const picker=themeRef.instance;picker.translatedThemes=originalThemes.map(t=>({...t,name:translate.instant('preferences.featureReadiness.themeFeature.'+t.key)}));picker.defaultThemeNameFormatted=picker.translatedThemes[0].name+' ('+translate.instant('common.default')+')';syncThemePicker()}};desktop.instance.routeToPage({itemType:0});
 }}
 Host.ɵfac=()=>new Host();Host.ɵmod=ng.$C({type:Host});
 Host.ɵinj=ng.G2t({imports:[req(94485).q1,browser.Bb,animations,req(96542).h.forRoot(),icons.m_,req(68477).RI,req(44186).uc,req(44296).bB,req(47973).wG,req(12949).Ve,...[16490,26537,65597].flatMap(id=>Object.values(req(id)).filter(v=>v?.ɵmod))],providers:[{provide:req(58108).uh,useValue:{}},{provide:req(59085).N,useValue:{onToggleChanged(feature){return {subscribe(ok,err){let active=true;Promise.resolve(feature.featureName==='next-diagnostics'?window.__nextDiagnosticToggle(feature.toggle.newValue):feature.featureName==='next-overlay'?window.__nextOverlayToggle(feature.toggle.newValue):Promise.reject(Error('Unknown toggle'))).then(()=>active&&ok(true),e=>active&&err(e));return {unsubscribe(){active=false}}}}}}},{provide:req(38132).s,useValue:{}},
 {provide:req(92602).J6,useValue:{getLogger:()=>console}},{provide:req(92602).Pl,useValue:{formatImageServiceUrl:url=>url}},{provide:req(92602).CF,useValue:{onlineStatusChanged:of(navigator.onLine)}},
 {provide:req(92602).iH,useValue:{localeChanged:of('en'),isRTLLayoutEnabled:false}},
 {provide:req(94222).E,useValue:{enabled:false}},
 {provide:req(21684).c,useValue:{}},{provide:req(68868).p,useValue:{lastFocusOrigin:'keyboard'}}]});
 browser.sG().bootstrapModule(Host).catch(e=>console.error(e.stack))
}
