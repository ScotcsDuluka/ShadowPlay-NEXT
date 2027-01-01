// Reuse the original Drivers page, its native preference menu, summary and marquee.
// The selected channel is a read-only catalog view; it never changes the installed stage.
function mountLauncherBuild({build,app,ng,req,nativeDrivers,request,t,buildInfo,refreshAccount,getOverlayAccess,openOverlay,announcementPolicy,createRegistrationBackground,publicAnnouncementStore}){
 const nativePage=nativeDrivers.NativeDriverPage.ɵcmp, pref=nativeDrivers.NativeDriverPreference.ɵcmp;
 const content=nativePage.directiveDefs().find(d=>d.selectors[0][0]==='nv-app-driver-content');
 if(!content)throw Error('Original Drivers content component unavailable');
 const of=req(43848).of;
 // Channel names and visibility are supplied by the authenticated native catalog bridge.
 let channels=[],current=null,selectionPreference='',pageRef,updateRef,updateHost,seq=0,ownerId='',ownerKnown=false,active=false,pending=false,validUntil=0,results=new Map(),presence='unknown',presenceTransport=false,installedIdentity=null,displayMetadata=null,readOnlyRelease=null,readOnlyFresh=false,presenceVerified=false,presencePending=false,presenceChecked=0,catalogChecked=0,announcementKey='',announcementSnapshotId='',announcementSnapshots=new Map(),announcementFlights=new Map(),announcementAttempted=new Set(),catalogCache=null,membershipKnown=null,prefetchWanted=false;
 const thai=()=>document.documentElement.lang?.toLowerCase().startsWith('th');
 const txt=(en,th)=>thai()?th:en;
 const adapt=(base,type,{inputs,omit=[]}={})=>{
  type.ɵfac=()=>new type();
  type.ɵcmp=ng.VBU({type,selectors:base.selectors,template:base.template,decls:base.decls,vars:base.vars,consts:base.consts,styles:base.styles,data:base.data,inputs,dependencies:[...base.directiveDefs().filter(d=>!omit.includes(d.selectors[0][0])).map(d=>d.type),...(base.pipeDefs?.()||[]).map(d=>d.type)]});
 };
 class Preference{
  onPreferenceChange(c){if(channels.some(x=>x.id===c?.id))void select(c,true)}
  openLearnMoreLink(){}
 }
 adapt(pref,Preference,{inputs:{driverTypePreference:'driverTypePreference',disabled:'disabled',driverTypes:'driverTypes'}});
 const emptyContent={overrides:{customBackground:false,disableMask:true,formatImages:false,globalFallbackImageUrl:'',globalFallbackImageType:'FullBleedImage'},items:[]};let announcementView=emptyContent;const art={CBTTEST:'assets/img/grd_marquee_fallback.png',CBT1:'assets/img/nsd_marquee_fallback.png'};
 class Content{
  set content(value){this._content=value;this.isEmptyReleaseNotesAbstract=!value?.releaseNotesAbstract;this.isEmptyReleaseHighlight=!Array.isArray(value?.releaseHighlight)||!value.releaseHighlight.length;}get content(){return this._content;}trackBoxArtImg(i){return i;}constructor(){this.isEmptyReleaseNotesAbstract=true;this.isEmptyDriverArticle=true;this.isEmptyReleaseHighlight=true;this.enableAnimation=!window.matchMedia('(prefers-reduced-motion: reduce)').matches;this.marqueeGradientOverrides={leftEdge:false,leftMerge:true,bottomEdge:false,background:false,backgroundOverhang:false};this.marqueeOverlayOverrides={contentOverlayType:'FullBleedImage'};}
  get marqueeImageOverrides(){return this.cache().overrides}
  get marqueeTileData(){return this.cache().items} cache(){return announcementView;}
  onMarqueeActionClicked(){} marqueeScrolled(){queueMicrotask(syncAnnouncementButton);} marqueeAutoScrollCancelled(){} imageLoadFailure(){} beforeChangeSlide(){}
 }
 adapt(content,Content,{inputs:{content:'content',driverDetails:'driverDetails',isRecommendedDriver:'isRecommendedDriver'}});
 class Page{
  constructor(){this.driversLoading=false;this.pageHighlightSection=0;this.isMenuEnabled$=of(true);this.updateCheckStarted='checking';this.updateCheckProgressStatus='idle';this.disableCheckForUpdate=true;this.preferencesMenuDriverTypes=channels;this.driverTypePreference=current||{id:"",title:"No Channel",subtitle:""};this.driverHeaderText=txt('Checking build version…','กำลังตรวจสอบเวอร์ชัน…');this.showUpdate=false;this.updateEnabled=false;this.updateBusy=false;this.accessGranted=false;this.updateLabel=txt('Update','อัปเดต');this.reInstallDriverOption=false;this.recommendedDriver=null;this.previouslyInstalledDriversToBeShown=[];this.installedDriver={name:'',version:''};}
  onCheckForUpdate(){if(!this.updateBusy)void refreshManual();} async onUpdate(){if(!presenceVerified||!ownerId||!current||!channels.some(c=>c.id===current.id)||Date.now()>validUntil||!this.updateEnabled||this.updateBusy||!this.recommendedDriver)return;const requested=current.id,requestedOwner=ownerId,requestedVersion=this.recommendedDriver.version,uninstall=lastState==='current';const retry=()=>presenceVerified&&ownerId===requestedOwner&&current?.id===requested&&channels.some(c=>c.id===requested)&&this.recommendedDriver?.version===requestedVersion&&Date.now()<=validUntil;this.updateBusy=true;this.updateEnabled=false;this.updateLabel=txt('Preparing Setup...','กำลังเตรียม...');pageRef.changeDetectorRef.detectChanges();updateRef?.changeDetectorRef.detectChanges();try{const result=await request('LAUNCHER_BEGIN_UPDATE',uninstall?{channel:requested,version:requestedVersion,operation:'Uninstall'}:{channel:requested,version:requestedVersion});if(result?.ok!==true||result.launched!==true){this.driverHeaderText='Setup: '+(result?.code||'Unable to prepare Setup');this.updateBusy=false;this.updateLabel=txt('Retry','Retry');this.updateEnabled=retry()}}catch(_){this.driverHeaderText=txt('Unable to prepare Setup','ไม่สามารถเตรียม Setup ได้');this.updateBusy=false;this.updateEnabled=retry();this.updateLabel=txt('Retry','Retry')}finally{pageRef.changeDetectorRef.detectChanges();updateRef?.changeDetectorRef.detectChanges()}}
 }
  // The original page invokes NVIDIA's private update service in its refresh component.
 // Keep its DOM layout and stylesheet while binding only the approved NEXT objects.
 const summary=nativeDrivers.NativeDriverSummary;
 Page.ɵfac=()=>new Page();Page.ɵcmp=ng.VBU({type:Page,selectors:nativePage.selectors,styles:nativePage.styles,dependencies:[Preference,Content,summary,...pref.directiveDefs().filter(d=>d.selectors.some(s=>s.includes('mat-icon')||s.includes('mat-icon-button'))).map(d=>d.type)],decls:16,vars:9,consts:[[1,'driver-updates-container'],[1,'driver-container'],[1,'driver-header'],['role','heading','tabindex','0',1,'driver-page-header','font-sub2','font-color-primary'],[1,'driver-preference-container'],[3,'driverTypePreference','driverTypes','disabled'],[1,'image-separator'],['mat-icon-button','','aria-label','Refresh build',1,'update-icon',3,'click'],[1,'material-icons'],[1,'installed-driver-section'],[1,'installed-driver'],[1,'driver-summary','installed-driver-details',3,'name','version','showStatus','isInstalled'],[3,'driverDetails','content']],template(f,c){if(f&1){ng.j41(0,'div',0)(1,'div',1)(2,'div',2)(3,'h4',3);ng.EFF(4);ng.k0s();ng.j41(5,'div',4);ng.nrm(6,'nv-app-driver-preference',5)(7,'div',6);ng.j41(8,'button',7);ng.bIt('click',()=>c.onCheckForUpdate());ng.j41(9,'mat-icon',8);ng.EFF(10,'refresh');ng.k0s()()()();ng.nrm(11,'mat-divider');ng.j41(12,'div',9)(13,'div',10);ng.nrm(14,'nv-app-driver-summary',11);ng.k0s();ng.nrm(15,'nv-app-driver-content',12);ng.k0s()()()}if(f&2){ng.R7$(4);ng.JRh(c.driverHeaderText);ng.R7$(2);ng.Y8G('driverTypePreference',c.driverTypePreference)('driverTypes',c.preferencesMenuDriverTypes)('disabled',!c.driverTypePreference);ng.R7$(8);ng.Y8G('name',c.installedDriver.name)('version',c.installedDriver.version)('showStatus',c.installedPresent===true)('isInstalled',c.installedPresent===true);ng.R7$();ng.Y8G('driverDetails',c.recommendedDriver||c.installedDriver)('content',c.releaseContent||null)}}});build.id='next-native-build';build.className='nv-app-component-wrapper';const css=document.createElement('style');css.textContent='#next-native-build[hidden]{display:none!important}#next-native-build:not([hidden]){height:100%;min-height:0;overflow-y:auto;overflow-x:hidden;overscroll-behavior:contain}#next-native-build .driver-updates-container{height:auto;min-height:0;max-height:none;overflow:visible}#next-native-build nv-hig-marquee,#next-native-home nv-hig-marquee{--hig-marquee-container-border-radius:12px}#next-native-build nv-hig-marquee .marquee-container,#next-native-home nv-hig-marquee .marquee-container{overflow:hidden} .driver-type-preference-menu button:has(.driver-learn-more-icon){display:none!important}#next-native-build:not([data-next-announcement-content=true]) nv-app-driver-content{display:none!important}#next-native-build:not([data-next-announcement-banners=true]) nv-app-driver-content nv-hig-marquee{display:none!important}#next-native-build:not([data-next-build-access=available]) .driver-type-preference-menu-button{pointer-events:none}';document.head.append(css);
 pageRef=app.bootstrap(Page,build);const registrationBackground=createRegistrationBackground(build);
 // Native Material spinner: pending only, without replacing cached announcements.
 class AnnouncementLoading{}
 AnnouncementLoading.ɵfac=()=>new AnnouncementLoading();
 AnnouncementLoading.ɵcmp=ng.VBU({type:AnnouncementLoading,selectors:[['next-announcement-loading']],dependencies:[req(99204).LG],decls:1,vars:2,template(f){if(f&1)ng.nrm(0,'mat-spinner');if(f&2)ng.Y8G('diameter',72)('color','accent')}});
 const loadingHost=document.createElement('next-announcement-loading');
 loadingHost.hidden=true;loadingHost.style.cssText='min-height:240px;align-items:center;justify-content:center';
 loadingHost.setAttribute('aria-label','Loading announcements');
 build.querySelector('.driver-container').append(loadingHost);
 app.bootstrap(AnnouncementLoading,loadingHost);
 function syncAnnouncementLoading(){
  const id=snapshotId(wantedAnnouncement()),view=announcementSnapshots.get(id);
  const loading=announcementFlights.has(id)&&!view?.items.length&&!view?.content;
  loadingHost.hidden=!loading;loadingHost.style.display=loading?'flex':'none';
 }
 class UpdateButton{get disabled(){return !pageRef.instance.updateEnabled}get label(){return pageRef.instance.updateLabel}click(){void pageRef.instance.onUpdate()}}
 UpdateButton.ɵfac=()=>new UpdateButton();UpdateButton.ɵcmp=ng.VBU({type:UpdateButton,selectors:[['next-build-update-button']],dependencies:[req(47973).iV],decls:2,vars:2,consts:[['mat-raised-button','','color','accent',1,'font-button2',3,'click','disabled']],template(f,c){if(f&1){ng.j41(0,'button',0);ng.bIt('click',()=>c.click());ng.EFF(1);ng.k0s()}if(f&2){ng.Y8G('disabled',c.disabled);ng.R7$();ng.JRh(c.label)}}});
 updateHost=document.createElement('next-build-update-button');updateHost.hidden=true;updateHost.style.marginLeft='16px';build.querySelector('.installed-driver').append(updateHost);updateRef=app.bootstrap(UpdateButton,updateHost);
 let lastState='accountUnknown',announcementButton=null,announcementButtonHost=null,announcementButtonId='',syncScheduled=false;
 const paint=()=>{const p=pageRef.instance;p.driverTypePreference=current||(presence==='invalid'?{id:'',title:txt('Unknown Channel','ไม่ทราบ Channel'),subtitle:''}:{id:'',title:presence==='present'&&installedIdentity?installedIdentity.channel:presence==='unknown'||!presenceTransport&&(!ownerKnown||lastState==='checking')?txt('Checking…','กำลังตรวจสอบ…'):txt('No Channel','ไม่มี Channel'),subtitle:''});p.preferencesMenuDriverTypes=channels;p.installedPresent=presence==='present'&&!!installedIdentity;p.installedDriver=displayMetadata?{name:'ShadowPlay NEXT '+displayMetadata.channel,version:displayMetadata.release}:p.installedPresent?{name:'ShadowPlay NEXT '+installedIdentity.channel,version:installedIdentity.release}:presence==='absent'?{name:txt('No build installed','ยังไม่ได้ติดตั้งบิลด์'),version:'0.0.0.0'}:presence==='invalid'?{name:txt('Unknown Build','\u0e44\u0e21\u0e48\u0e17\u0e23\u0e32\u0e1a Build'),version:'-'}:{name:txt('Installation status unavailable','ไม่สามารถตรวจสอบสถานะการติดตั้ง'),version:'-'};build.setAttribute('data-next-build-access',current?'available':'empty');p.driverHeaderText=presenceTransport?txt('Container unavailable. Reconnect to check builds.','Container unavailable. Reconnect to check builds.'):presence==='present'&&!current&&readOnlyRelease?(readOnlyFresh?(readOnlyRelease.installedVersion===readOnlyRelease.version&&readOnlyRelease.packageMatchKnown===false?txt('Installed (package check unavailable)','Installed (package check unavailable)'):readOnlyRelease.installedVersion===readOnlyRelease.version&&readOnlyRelease.packageMatches===true?txt('Up-to-date (read-only)','เป็นเวอร์ชันล่าสุด (อ่านอย่างเดียว)'):compare(readOnlyRelease.installedVersion,readOnlyRelease.version)>0?txt('Installed build is newer (read-only)','บิลด์ที่ติดตั้งใหม่กว่า (อ่านอย่างเดียว)'):txt('Update available (read-only)','มีอัปเดต (อ่านอย่างเดียว)')):txt('Installed (version check unavailable)','ติดตั้งแล้ว (ตรวจเวอร์ชันไม่ได้)')):presence==='invalid'&&current?txt(current.title+' '+(results.get(current.id)?.version||'')+' available - installed identity unverifiable; clean recovery required',current.title+' '+(results.get(current.id)?.version||'')+' - '+String.fromCodePoint(0x0E15,0x0E49,0x0E2D,0x0E07,0x0E15,0x0E34,0x0E14,0x0E15,0x0E31,0x0E49,0x0E07,0x0E43,0x0E2B,0x0E21,0x0E48)+' (\u0e44\u0e21\u0e48\u0e17\u0e23\u0e32\u0e1a Build)'):presence==='invalid'?txt('Installed identity unverifiable','ไม่สามารถตรวจสอบตัวตนบิลด์ที่ติดตั้งได้'):lastState==='accountUnknown'?txt('Checking account…','กำลังตรวจสอบบัญชี…'):lastState==='empty'?(p.installedPresent?txt('Installed (access unavailable)','ติดตั้งแล้ว (สิทธิ์ไม่พร้อมใช้งาน)'):txt('No channels available','ไม่มี Channel ที่พร้อมใช้งาน')):lastState==='checking'?txt('Checking build version…','กำลังตรวจสอบเวอร์ชัน…'):lastState==='newer'?txt('Installed build is newer','บิลด์ที่ติดตั้งใหม่กว่า'):lastState==='notInstalled'?txt('Not installed','ยังไม่ได้ติดตั้ง'):lastState==='unverifiedPackage'?txt('Installed (package check unavailable)','Installed (package check unavailable)'):lastState==='mismatch'?txt('Installed version matches; published package differs','เวอร์ชันตรงกัน แต่แพ็กเกจเผยแพร่แตกต่าง'):lastState==='current'?txt('Build up-to-date','เวอร์ชันล่าสุด'):lastState==='available'?(!p.accessGranted?txt('Invitation required','ต้องได้รับคำเชิญ'):!p.updateEnabled?txt('Build available (package not published)','ยังไม่เผยแพร่แพ็กเกจ'):txt('Build available','มีบิลด์พร้อมใช้งาน')):lastState==='offline'?txt('Build unavailable','บิลด์ยังไม่พร้อมใช้งาน'):txt('Unable to check build','ไม่สามารถตรวจสอบบิลด์ได้');const shown=displayMetadata||installedIdentity;
 const row=current&&results.get(current.id);
 const hasSelected=!!current&&row?.available===true&&/^\d+\.\d+\.\d+\.\d+$/.test(row.version||'');
 let showUninstallFallback=false;
 // The selected Channel is the primary display. The installed snapshot is a fallback,
 // not a grant or a substitute for the existing native installation authorization.
 if(hasSelected){
   const same=shown?.channel===current.id, comparison=same?compare(shown.release,row.version):null;
   if(!shown){p.installedDriver={name:'New · ShadowPlay NEXT '+current.title,version:row.version};}
   else if(!same||comparison<0){
     p.installedDriver={name:'Update available · ShadowPlay NEXT '+current.title,version:row.version};
     if(!same&&p.showUpdate&&presenceVerified&&p.updateEnabled&&p.updateLabel!=='Retry')p.updateLabel=txt('Switch Build','Switch Build');
   }else if(comparison>=0){
     p.installedDriver={name:'Installed · ShadowPlay NEXT '+shown.channel,version:shown.release};
     if(comparison===0&&p.accessGranted&&lastState==='current')p.driverHeaderText=txt('Up to date','Up to date');
     if(comparison>0)p.driverHeaderText=txt('Installed build is newer','Installed build is newer');
     if(!p.showUpdate&&!p.updateBusy){p.showUpdate=true;p.updateEnabled=false;p.updateLabel=txt('Uninstall','Uninstall');showUninstallFallback=true;}
   }
   if(!p.accessGranted)p.driverHeaderText=txt('Invitation required','Invitation required');
   else if(!presenceVerified&&displayMetadata)p.driverHeaderText=txt('Build verified; access unavailable','Build verified; access unavailable');
 }else if(shown){
   p.installedDriver={name:'Installed · ShadowPlay NEXT '+shown.channel,version:shown.release};
   p.driverHeaderText=current?txt('No build available','No build available'):txt('Installed Build','Installed Build');
   if(!p.updateBusy){p.showUpdate=true;p.updateEnabled=false;p.updateLabel=txt('Uninstall','Uninstall');showUninstallFallback=true;}
 }else if(presence==='absent'){
   p.driverHeaderText=txt('No build available','No build available');
 }
 pageRef.changeDetectorRef.detectChanges();updateHost.hidden=!showUninstallFallback&&(!presenceVerified||presence==='invalid'||!current||!p.showUpdate);const picker=build.querySelector('.driver-type-preference-menu-button');if(picker){picker.disabled=!current;picker.setAttribute('aria-disabled',String(picker.disabled));}updateRef.changeDetectorRef.detectChanges();queueMicrotask(syncAnnouncementButton);registrationBackground.sync()};
 class AnnouncementButton{constructor(){this.label='';this.activate=()=>{};}click(){this.activate();}}
 AnnouncementButton.ɵfac=()=>new AnnouncementButton();AnnouncementButton.ɵcmp=ng.VBU({type:AnnouncementButton,selectors:[['next-announcement-button']],dependencies:[req(47973).iV],decls:2,vars:1,consts:[['mat-raised-button','','color','accent',1,'font-button2',3,'click']],template(f,c){if(f&1){ng.j41(0,'button',0);ng.bIt('click',()=>c.click());ng.EFF(1);ng.k0s()}if(f&2){ng.R7$();ng.JRh(c.label)}}});
 function removeAnnouncementButton(){announcementButton?.destroy();announcementButtonHost?.remove();announcementButton=null;announcementButtonHost=null;announcementButtonId='';}
 function visibleAnnouncement(){const dots=[...build.querySelectorAll('nv-hig-marquee .marquee-indicators li')],activeIndex=dots.findIndex(x=>x.classList.contains('active'));return announcementView.items[activeIndex<0?0:activeIndex];}
 function syncAnnouncementButton(){if(!active)return;const slot=build.querySelector('nv-hig-marquee .full-bleed-overlay-content'),banner=visibleAnnouncement(),key=announcementKey;
  const label=buttonLabel(banner?.nextAction?.key);const show=slot&&label&&banner?.nextAction&&validAction(banner.nextAction)&&wantedAnnouncement()===key;
  if(announcementButton&&(!show||announcementButtonId!==banner.id||announcementButtonHost.parentElement!==slot)){removeAnnouncementButton();}
  if(!show)return;if(announcementButton){if(announcementButton.instance.label!==label){announcementButton.instance.label=label;announcementButton.changeDetectorRef.detectChanges();}return;}
  announcementButtonHost=document.createElement('next-announcement-button');announcementButtonHost.style.display='flex';announcementButtonHost.style.marginTop='var(--hig-marquee-tile-action-button-margin-top)';slot.append(announcementButtonHost);announcementButton=app.bootstrap(AnnouncementButton,announcementButtonHost);announcementButtonId=banner.id;
  announcementButton.instance.label=label;announcementButton.instance.activate=()=>{const now=visibleAnnouncement();if(active&&announcementKey===key&&wantedAnnouncement()===key&&now?.id===banner.id&&now.nextAction?.uri===banner.nextAction.uri&&validAction(now.nextAction)){if(now.nextAction.uri==='FN.Open_Overlay')void openOverlay?.();else void request('LAUNCHER_OPEN_BUILD_ANNOUNCEMENT',{url:now.nextAction.uri}).catch(()=>{});}};
  announcementButton.changeDetectorRef.detectChanges();
 }
 new MutationObserver(()=>{if(syncScheduled)return;syncScheduled=true;queueMicrotask(()=>{syncScheduled=false;syncAnnouncementButton();});}).observe(build,{childList:true,subtree:true,attributes:true,attributeFilter:['class']});
 function componentDecision(global,selectedInstalled,buildState){
  const version=v=>typeof v==='string'&&/^\d+\.\d+\.\d+\.\d+$/.test(v)&&v.split('.').every(n=>Number.isSafeInteger(Number(n))&&Number(n)<=65535);
  const compareRole=r=>r?.ok===true&&version(r.localVersion)&&version(r.version)?r.version.split('.').map(Number).reduce((c,n,i)=>c||Math.sign(n-Number(r.localVersion.split('.')[i])),0):null;
  const launcher=global?.channel==='Global'?compareRole(global):null,runtime=compareRole(global?.runtime),globalUpdate=launcher>0||runtime>0,globalKnown=launcher!==null&&runtime!==null;
  const available=(!globalUpdate)||(global?.setupReady===true&&(launcher<=0||global.packageReady===true)&&(runtime<=0||global.runtime?.packageReady===true));
  if(buildState==='unverified'||buildState==='newer'||buildState==='unknown')return {label:null,enabled:false,globalUpdate,globalKnown};
  if(!selectedInstalled)return {label:globalUpdate?'Update & Install':'Install',enabled:available,globalUpdate,globalKnown};
  if(buildState==='available')return {label:'Update',enabled:available,globalUpdate,globalKnown};
  if(buildState==='mismatch')return {label:'Check build',enabled:true,globalUpdate,globalKnown};
  // Global-only updates belong to Settings > About. Uninstall UI stays disabled until the native uninstall handoff is available.
  return {label:buildState==='current'?'Uninstall':null,enabled:false,globalUpdate,globalKnown};
 }
 const compare=(a,b)=>{const x=a.split('.').map(Number),y=b.split('.').map(Number);for(let i=0;i<4;i++){if(x[i]!==y[i])return x[i]>y[i]?1:-1}return 0};
 function clear(dropCache=false){downgradeInstalledSnapshot();if(dropCache)catalogCache=null;channels=[];results.clear();current=null;validUntil=0;pruneAnnouncements();const p=pageRef.instance;if(announcementKey!=='no_channel:'){p.releaseContent=null;resetAnnouncement();}p.recommendedDriver=null;p.showUpdate=false;p.updateEnabled=false;p.accessGranted=false;lastState=ownerKnown?'empty':'accountUnknown';paint();void refreshAnnouncement();}
 // Owner-managed announcement DTO. The native provider receives only the
 // selected authorized build key; no discovery or arbitrary fetch from JS.
 // Keep decoded banner images warm while the Launcher is running. All URLs
 // originate from the native sanitized announcement response.
 function createBannerPreloader(ImageCtor,clock,limit=16){
  const cache=new Map();
  function warm(url){if(!url||typeof url!=='string')return;const old=cache.get(url);if(old&&(!old.failedAt||clock()-old.failedAt<30000)){cache.delete(url);cache.set(url,old);return;}if(old)cache.delete(url);
   while(cache.size>=limit)cache.delete(cache.keys().next().value);
   const image=new ImageCtor(),entry={image,failedAt:0};cache.set(url,entry);image.loading='eager';image.decoding='async';
   image.onload=()=>{entry.ready=true;if(typeof image.decode==='function')image.decode().catch(()=>{});};image.onerror=()=>{entry.failedAt=clock()||1;};image.src=url;
  }
  function view(v){for(const item of v?.items||[]){warm(item.heroImage);if(item.fallbackImage!==item.heroImage)warm(item.fallbackImage);}}
  function retain(views){const allowed=new Set();for(const v of views)for(const i of v?.items||[]){if(i.heroImage)allowed.add(i.heroImage);if(i.fallbackImage)allowed.add(i.fallbackImage);}for(const url of cache.keys())if(!allowed.has(url))cache.delete(url);}
  return {view,retain};
 }
 const bannerPreloader=createBannerPreloader(Image,()=>Date.now());
 // Use the verified final Google image endpoint so replacing an image under
 // an existing Drive ID cannot reuse a cached redirect/image. A single epoch
 // is shared by preload and display; it only changes at start/manual Refresh.
 let bannerEpoch=Date.now();
 function freshBannerUrl(url,epoch){
  const thumb=/^https:\/\/drive\.google\.com\/thumbnail\?id=([A-Za-z0-9_-]{10,150})&sz=w1600$/.exec(url||'');
  const direct=/^https:\/\/lh3\.googleusercontent\.com\/d\/([A-Za-z0-9_-]{10,150})$/.exec(url||'');
  if(thumb||direct)return 'https://lh3.googleusercontent.com/d/'+(thumb||direct)[1]+'=w1600?v='+epoch;
  if(/^https:\/\/shadowplay-next\.pages\.dev\/assets\/[A-Za-z0-9_./-]+\.(?:png|jpe?g|webp)$/i.test(url||''))return url+'?v='+epoch;
  return url;
 }

 const buildKeyOf=id=>typeof id==='string'&&/^[A-Za-z0-9_-]{1,32}$/.test(id)?id.toLowerCase():'';
 const {buttonKey,buttonLabel,fnKey,safeLink,safeImage,textValue,escapeText}=announcementPolicy;
 function canOpenOverlay(){const a=getOverlayAccess?.();return !!current&&!!ownerId&&validUntil>Date.now()&&results.get(current.id)?.accessGranted===true&&a?.allowed===true&&a.lane==='Product'&&presenceVerified&&presence==='present'&&!!installedIdentity;}
 function validAction(action){if((action?.key==='BT.Register'||action?.key==='BT.Apply')&&current&&results.get(current.id)?.accessGranted===true)return false;return action?.uri==='FN.Open_Overlay'?action.key==='BT.Open_Overlay'&&canOpenOverlay():action?.key!=='BT.Open_Overlay'&&safeLink(action?.uri);}
 function wantedAnnouncement(){const v=current&&results.get(current.id),k=current&&buildKeyOf(current.id);return k&&validUntil>Date.now()&&(v?.visible==='public'||v?.visible==='private'&&ownerId&&v.accessGranted===true)?k+':':'no_channel:';}
 function scopeParts(key){return {readOnly:false,buildKey:key.split(':')[0]};}
 function matchesLocalReadOnly(){return presenceVerified&&presence==='present'&&!!installedIdentity&&!!readOnlyRelease&&installedIdentity.channel===readOnlyRelease.channel&&installedIdentity.release===readOnlyRelease.installedVersion;}
 function audienceFor(key){const {buildKey}=scopeParts(key);const c=channels.find(x=>buildKeyOf(x.id)===buildKey);return c&&results.get(c.id)?.accessGranted===true?'entitled':'guest';}
 function snapshotId(key){return key==='no_channel:'?key:ownerId+'|'+audienceFor(key)+'|'+key;}
 function announcementAuthorized(key){if(key==='no_channel:')return true;if(validUntil<=Date.now())return false;const {buildKey}=scopeParts(key);const channel=channels.find(c=>buildKeyOf(c.id)===buildKey);const v=channel&&results.get(channel.id);return !!v&&(v.visible==='public'||v.visible==='private'&&!!ownerId&&v.accessGranted===true);}
 function safeReadOnlySnapshot(view){return {...view,items:view.items.map(item=>{const {nextAction,...display}=item;return display;})};}
 function rememberInstalled(v){if(presenceVerified&&presence==='present'&&installedIdentity?.channel===v?.channel&&installedIdentity.release===v?.installedVersion&&/^\d+\.\d+\.\d+\.\d+$/.test(v.version||'')){readOnlyRelease={channel:v.channel,version:v.version,installedVersion:v.installedVersion,packageMatches:v.packageMatches===true,packageMatchKnown:v.packageMatchKnown!==false};readOnlyFresh=true;}}
 function downgradeInstalledSnapshot(){/* No installed-identity exception for channel-private announcements. */}
 function applyAnnouncement(key){
  const id=snapshotId(key),next=announcementSnapshots.get(id)||emptyContent;announcementSnapshotId=id;
  if(announcementKey!==key){removeAnnouncementButton();announcementKey=key;}
  if(announcementView!==next)announcementView=next;
  pageRef.instance.releaseContent=next.content||null;build.setAttribute('data-next-announcement-content',String(!!next.items.length||!!next.content));build.setAttribute('data-next-announcement-banners',String(!!next.items.length));syncAnnouncementLoading();paint();
 }
 function pruneAnnouncements(){
  const validIds=new Set(channels.filter(c=>announcementAuthorized(buildKeyOf(c.id)+':')).map(c=>snapshotId(buildKeyOf(c.id)+':')));
  const permitted=id=>id==='no_channel:'||validIds.has(id);
  for(const id of announcementSnapshots.keys())if(!permitted(id))announcementSnapshots.delete(id);bannerPreloader.retain(announcementSnapshots.values());
  for(const id of announcementFlights.keys())if(!permitted(id))announcementFlights.delete(id);for(const id of announcementAttempted)if(!permitted(id))announcementAttempted.delete(id);
 }
 function resetAnnouncement(){applyAnnouncement(wantedAnnouncement());}
 function parseAnnouncement(r,key){const {readOnly,buildKey}=scopeParts(key);if(r?.ok!==true||r.build!==buildKey||(key!=='no_channel:'&&r.audience!==audienceFor(key))||r.document?.schema_version!==1||!Array.isArray(r.document.builds)||r.document.builds.length>3)return null;
  const matches=r.document.builds.filter(x=>x?.build===buildKey);if(matches.length!==1)return null;const entry=matches[0],slots=new Set(),items=[];
  if(Array.isArray(entry.banners)&&entry.banners.length<=8)for(const item of entry.banners){
   if(!item||!Number.isInteger(item.slot)||item.slot<1||item.slot>8||slots.has(item.slot))continue;slots.add(item.slot);
   const title=textValue(item.title,160),sub=textValue(item.subtext,500),image=freshBannerUrl(safeImage(item.url_banner,buildKey!=='no_channel'&&r.audience==='entitled'),bannerEpoch),actionKey=buttonKey(item.bt),fn=fnKey(item.url),link=actionKey&&(fn?buildKey!=='no_channel'&&actionKey==='BT.Open_Overlay':actionKey!=='BT.Open_Overlay'&&safeLink(item.url))?(fn||item.url):'';
   if(!title&&!sub&&!image)continue;
   const fallback=image==='assets/img/next-cbt1.png'?image:'';
   const row={id:'next-announcement-'+buildKey+'-'+item.slot,title,body:escapeText(sub),heroImage:image,marqueeHeroImage:image,fallbackImage:fallback,type:'FullBleedImage',slot:item.slot};
   if(link&&!readOnly&&r.readOnly!==true)row.nextAction={key:actionKey,uri:link};items.push(row);
  }
  // Native reader supplies the owner-defined ordering for the verified audience.
  const content=notes(entry)||{releaseHighlight:[]};const description=textValue(entry.description,500);if(description)content.releaseNotesAbstract=escapeText(description);
  return {items,overrides:{customBackground:true,disableMask:true,formatImages:false,globalFallbackImageUrl:'',globalFallbackImageType:'FullBleedImage'},content:content.releaseHighlight.length||content.releaseNotesAbstract?content:null};
 }
 async function fetchAnnouncement(key,force=false){
  if(!announcementAuthorized(key))return;const id=snapshotId(key);
  const prior=announcementFlights.get(id);if((prior&&(!force||prior.force))||(!force&&announcementAttempted.has(id)))return;announcementAttempted.add(id);
  const token={account:ownerId,key,force};announcementFlights.set(id,token);syncAnnouncementLoading();const {buildKey}=scopeParts(key);let timer;
  try{
   const reply=await Promise.race([key==='no_channel:'?publicAnnouncementStore.read(force):request('LAUNCHER_GET_BUILD_ANNOUNCEMENTS',{build:buildKey,image_revision:bannerEpoch}),new Promise((_,reject)=>{timer=setTimeout(()=>reject(Error('Announcement timeout')),18000)})]);
   if(announcementFlights.get(id)!==token||!announcementAuthorized(key)||snapshotId(key)!==id)return;
   const next=parseAnnouncement(reply,key);if(next===null)return;const old=announcementSnapshots.get(id);
   if(!old||JSON.stringify(old)!==JSON.stringify(next))announcementSnapshots.set(id,next);bannerPreloader.view(next);
   if(wantedAnnouncement()===key)applyAnnouncement(key);
  }catch(_){/* Retain previous same-account authorized snapshot; no stale authority. */}
  finally{clearTimeout(timer);if(announcementFlights.get(id)===token)announcementFlights.delete(id);syncAnnouncementLoading();}
 }
 function refreshAnnouncement(force=false){
  const key=wantedAnnouncement();if(announcementKey!==key||announcementSnapshotId!==snapshotId(key))applyAnnouncement(key);
  void fetchAnnouncement(key,force);
 }
 function prepareAnnouncements(){
  pruneAnnouncements();void fetchAnnouncement('no_channel:');
  for(const [channel,v] of results)if(v?.visible==='public'||v?.visible==='private'&&v.accessGranted===true)void fetchAnnouncement(buildKeyOf(channel)+':');
  refreshAnnouncement();
 }
 // Original Native DriverContent: group -> subsection -> highlight item.
 // Only plain text and known local icon categories may cross the announcement boundary.
 function notes(value){
  if(!value||typeof value!=='object')return null;
  const localIcons={display:'desktop_windows',laptop:'laptop',gpu:'gpu',ops:'check_circle',game:'game_controller',app:'app',hardware:'memory',whats_new:'star_filled',whats_fixed:'wrench'};
  const allowed=new Set(Object.keys(localIcons));
  const rich=value.release_highlights;
  if(Array.isArray(rich)&&rich.length>0&&rich.length<=2){
   const groups=[];let valid=true;
   for(const group of rich){
    const title=textValue(group?.title,160),sections=group?.elements,subgroups=[];let count=0;
    if(!title||!Array.isArray(sections)||!sections.length||sections.length>8){valid=false;break;}
    for(const section of sections){
     const subtitle=textValue(section?.title,160),items=section?.elements;
     if(!Array.isArray(items)||!items.length||items.length>30||(count+=items.length)>30){valid=false;break;}
     const leaves=[];
     for(const item of items){const body=textValue(item?.title,500),category=item?.category;if(!body||!allowed.has(category)){valid=false;break;}leaves.push({title:escapeText(body),category,svgIcon:localIcons[category]});}
     if(!valid)break;
     subgroups.push({title:subtitle,elements:leaves});
    }
    if(!valid)break;
    groups.push({title,elements:subgroups});
   }
   if(valid)return {releaseHighlight:groups};
  }
  const groups=[];
  for(const [key,title] of [['whats_new',txt("What's New",'มีอะไรใหม่')],['whats_fixed',txt("What's Fixed",'สิ่งที่แก้ไข')]]){
   const list=value[key];if(!Array.isArray(list)||list.length>30||list.some(x=>!textValue(x,500)))continue;
   if(list.length)groups.push({title,elements:[{title:'',elements:list.map(x=>({title:escapeText(textValue(x,500)),category:key,svgIcon:localIcons[key]}))}]});
  }
  return groups.length?{releaseHighlight:groups}:null;
 }
 function select(c,userSelected=false){if(pageRef?.instance.updateBusy||Date.now()>validUntil||!channels.some(x=>x.id===c?.id))return;
  current=channels.find(x=>x.id===c.id);if(userSelected)selectionPreference=current.id;const p=pageRef.instance,v=results.get(c.id);
  const oldScope=announcementKey;if(wantedAnnouncement()!==oldScope)resetAnnouncement();p.releaseContent=announcementView.content||null;p.recommendedDriver=null;p.showUpdate=false;p.updateEnabled=false;p.accessGranted=v?.accessGranted===true;p.updateLabel=txt('Update','อัปเดต');
  const selectedInstalled=presenceVerified&&presence==='present'&&installedIdentity?.channel===c.id&&v.installed===true&&v.installedVersion===installedIdentity.release;
     if(!v?.available){lastState='offline';p.recommendedDriver=v?.version?{name:'ShadowPlay NEXT '+c.title,version:v.version,content:null}:null; paint();void refreshAnnouncement();return;}
     if(presence==='invalid'||presence==='unknown'){lastState='recovery';p.recommendedDriver={name:'ShadowPlay NEXT '+c.title,version:v.version,content:null};}
   else{const buildState=selectedInstalled&&v.installedVersion===v.version&&v.packageMatchKnown===false?'unverified':selectedInstalled&&compare(v.installedVersion,v.version)>0?'newer':selectedInstalled&&v.installedVersion===v.version?(v.packageMatches===true?'current':'mismatch'):'available';const d=componentDecision(currentGlobal(),selectedInstalled,buildState);lastState=buildState==='unverified'?'unverifiedPackage':buildState==='newer'?'newer':!selectedInstalled?'notInstalled':buildState==='mismatch'?'mismatch':buildState==='available'?'available':'current';if(d.label){p.showUpdate=true;p.updateLabel=txt(d.label,({'Uninstall':'ถอนการติดตั้ง','Install':'ติดตั้ง','Update':'อัปเดต','Update & Install':'อัปเดตและติดตั้ง','Check components':'ตรวจสอบส่วนประกอบ','Check build':'ตรวจสอบบิลด์'})[d.label]||d.label);p.updateEnabled=presenceVerified&&v.accessGranted===true&&v.packageReady===true&&v.setupReady===true&&(d.label==='Uninstall'?v.setupStageReady===true:d.enabled);p.recommendedDriver={name:'ShadowPlay NEXT '+c.title,version:v.version,content:null};}}
paint();void refreshAnnouncement();
 }
 async function refreshPresence(force=false){if(presencePending||(!force&&presenceChecked&&Date.now()-presenceChecked<10000))return;presencePending=true;presenceChecked=Date.now();try{displayMetadata=null;try{const m=await request('LAUNCHER_GET_VERIFIED_BUILD_METADATA');if(m?.ok===true&&typeof m.channel==='string'&&/^[A-Za-z0-9_-]{1,32}$/.test(m.channel)&&/^\d+\.\d+\.\d+\.\d+$/.test(m.release||''))displayMetadata={channel:m.channel,release:m.release};}catch(_){}const r=await request('LAUNCHER_GET_INSTALLED_BUILD_PRESENCE');if(r?.ok===true&&r.presence==='unavailable'){presenceTransport=true;presence=r.localBuildEvidence==='none'?'absent':'invalid';presenceVerified=false;installedIdentity=null;}else if(r?.ok===true&&r.presence==='present'&&typeof r.channel==='string'&&/^[A-Za-z0-9_-]{1,32}$/.test(r.channel)&&/^\d+\.\d+\.\d+\.\d+$/.test(r.release||'')){presenceTransport=false;presence='present';presenceVerified=true;installedIdentity={channel:r.channel,release:r.release};}else if(r?.ok===true){presenceTransport=false;presence=r.presence==='absent'?'absent':r.presence==='invalid'?'invalid':'unknown';presenceVerified=presence==='absent';installedIdentity=null;}else{presenceTransport=true;presenceVerified=false;}}catch(_){presenceTransport=true;presenceVerified=false;}finally{presencePending=false;if(presence==='invalid'||readOnlyRelease&&!matchesLocalReadOnly()){readOnlyRelease=null;readOnlyFresh=false;pruneAnnouncements();}if(!current&&freshCache()?.rows.length){const cached=freshCache();applyCatalog(cached.rows,cached.expires);}else if(current&&validUntil>Date.now()&&results.has(current.id)){const preferred=!selectionPreference&&channels.find(c=>c.id===installedIdentity?.channel);select(preferred||current);}else paint();if((ownerId||presenceVerified&&presence==='present')&&!pending&&!freshCache())void refresh(true);}}
 async function refreshManual(){bannerEpoch=Date.now();void refreshGlobal(true);void refreshPresence(true);void fetchAnnouncement('no_channel:',true);void refreshAnnouncement(true);void refresh();try{await refreshAccount?.();}catch(_){}void refresh();}
 function freshCache(){return catalogCache&&catalogCache.account===ownerId&&catalogCache.expires>Date.now()?catalogCache:null;}
 function applyCatalog(rows,expires){results=new Map(rows.map(([c,v])=>[c.id,v]));channels=rows.map(([c])=>c);validUntil=expires;pruneAnnouncements();const next=channels.find(c=>c.id===selectionPreference)||channels.find(c=>c.id===installedIdentity?.channel)||channels.find(c=>results.get(c.id)?.installed===true)||channels.find(c=>c.id===current?.id)||channels[0];if(next){select(next);prepareAnnouncements();}else clear();}
 let globalSnapshot=null,globalExpires=0,globalPending=false;
 function currentGlobal(){return Date.now()<globalExpires?globalSnapshot:null;}
 async function refreshGlobal(force=false){if(globalPending||(!force&&Date.now()<globalExpires))return;globalPending=true;let timer;try{const v=await Promise.race([request('LAUNCHER_GET_VERSION_STATUS',{channel:'Global'}),new Promise((_,reject)=>{timer=setTimeout(()=>reject(Error('Global check timeout')),13000)})]);globalSnapshot=v?.ok===true&&v.channel==='Global'?v:null;globalExpires=Date.now()+(globalSnapshot?45000:10000);}catch(_){globalSnapshot=null;globalExpires=Date.now()+10000;}finally{clearTimeout(timer);globalPending=false;if(current&&Date.now()<validUntil&&!pageRef.instance.updateBusy&&ownerId&&results.has(current.id))select(current);}}
 async function refresh(prefetch=false){
  if(!document.hidden){void refreshPresence();void refreshGlobal();}
  if(document.hidden||pending||pageRef.instance.updateBusy)return;
  if(validUntil&&Date.now()>validUntil)clear();
  if(!current&&!freshCache()&&!matchesLocalReadOnly()){lastState='checking';paint();}
  const check=++seq,account=ownerId;pending=true;prefetchWanted=false;catalogChecked=Date.now();
  let timer;
  try{
   const reply=await Promise.race([request('LAUNCHER_GET_CHANNEL_CATALOG'),new Promise((_,reject)=>{timer=setTimeout(()=>reject(Error('Channel check timeout')),20000)})]);
   if(check!==seq||account!==ownerId)return;
   if(reply?.ok!==true||!Array.isArray(reply.rows)){clear(true);lastState='offline';paint();return;}
   const rows=reply.rows.filter(v=>v?.ok===true&&typeof v.channel==='string'&&/^[A-Za-z0-9_-]{1,32}$/.test(v.channel)&&(v.visible==='public'||v.visible==='private'&&!!ownerId&&v.accessGranted===true)&&(v.version===''||/^\d+\.\d+\.\d+\.\d+$/.test(v.version))).map(v=>[{id:v.channel,title:v.channel,subtitle:''},v]);
   const localRow=rows.find(([c,v])=>installedIdentity?.channel===c.id&&v.installed===true&&v.accessGranted===true);if(localRow)rememberInstalled(localRow[1]);else readOnlyFresh=false;
   catalogCache={account,rows,expires:Date.now()+18000};applyCatalog(rows,catalogCache.expires);prepareAnnouncements();
  }catch(_){if(check===seq&&account===ownerId){clear(true);lastState='offline';paint();}}finally{clearTimeout(timer);pending=false;if(check!==seq)void refresh(prefetchWanted);}
 }
 function ownerChanged(id,known=true){if(id===ownerId&&known===ownerKnown)return;downgradeInstalledSnapshot();ownerId=id;ownerKnown=known;seq++;selectionPreference='';membershipKnown=null;prefetchWanted=!!id;clear(true);void refresh(true);}
 function membershipEvidence(account,channel,granted){
  if(!ownerId||account!==ownerId||channel!=='CBTTEST')return;
  const prior=membershipKnown,changed=prior!==granted;membershipKnown=granted;
  if(!granted){
   if(installedIdentity?.channel===channel)downgradeInstalledSnapshot();
   // Remove any known CBTTEST row immediately; invalidate older in-flight result.
   const cached=freshCache();if(cached?.rows.some(([c])=>c.id===channel)||current?.id===channel||changed&&pending){seq++;prefetchWanted=!!ownerId;if(cached)catalogCache={...cached,rows:cached.rows.filter(([c,v])=>c.id!==channel||v.visible==='public').map(([c,v])=>[c,c.id===channel?{...v,accessGranted:false}:v])};{const remaining=freshCache();if(remaining)applyCatalog(remaining.rows,remaining.expires);else clear();void refresh();}}
  }else if(changed||!freshCache()){
   if(changed&&!freshCache()?.rows.some(([c])=>c.id===channel))catalogCache=null;
   if(prior===false&&pending)seq++;
   prefetchWanted=true;void refresh(true);
  }
 }
 setInterval(()=>{if(document.hidden)return;if(validUntil&&Date.now()>validUntil)clear();if(!catalogChecked||Date.now()-catalogChecked>=(active?5000:8000))void refresh();},5000);
 paint();publicAnnouncementStore.subscribe(reply=>{const next=parseAnnouncement(reply,'no_channel:');if(next){announcementSnapshots.set('no_channel:',next);bannerPreloader.view(next);if(wantedAnnouncement()==='no_channel:')applyAnnouncement('no_channel:');}});void refreshPresence(true);refreshAnnouncement();
 return {ownerChanged,membershipEvidence,setActive(value){if(value===active)return;active=value;registrationBackground.sync();if(active){void refreshGlobal();if(validUntil&&Date.now()>validUntil)clear();paint();void refreshPresence();void fetchAnnouncement('no_channel:',true);refreshAnnouncement(true);if(!freshCache()||Date.now()-catalogChecked>5000)void refresh();}else removeAnnouncementButton();},localeChanged:paint};
}
module.exports=mountLauncherBuild;
