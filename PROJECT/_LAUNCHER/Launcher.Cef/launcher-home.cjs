'use strict';
// Full original WWW Home component: its native marquee, carousel, tile,
// header/empty & app sections and stylesheet. Replace only its data/services.
function mountLauncherHome({home,app,ng,req,NativeHomeLayout,getCbtPublicStatus,openCbt,onSettings,onSeeAll,request,announcementPolicy,createRegistrationBackground,publicAnnouncementStore}){
 const original=NativeHomeLayout.ɵcmp;
 // Discover card is the exact existing WWW template/styles, with a local display-only data lane.
 const cardBase=original.directiveDefs().find(d=>d.selectors[0][0]==='nv-app-card');
 if(!cardBase)throw Error('Original Discover card unavailable');
 let discoverCatalog=null,discoverLocale=null;const discoverSites=Object.freeze({"d101":"https://duluka-studios.pages.dev/","d102":"https://duluka-community.pages.dev/","d103":"https://nv-ontology.pages.dev/"});
 class DiscoverCard{
  constructor(){this.openStateObservable$=new (req(26513).t)(false);this.getStateObservable$=new (req(26513).t)(false);this.installStatusStates={Installed:'__not_applicable__'};this.showHoverState=false;this.isPartiallyInstalled=false;this.isUpdateAvailable=false;this.isUnInstallationTriggered=false;this.appStatusNotFound=false}
  ngOnChanges(changes){if(changes.appMetadata){this.heroImageUrl=this.appMetadata.images.HERO_IMAGE;this.appIconUrl=this.appMetadata.images.GAME_ICON}if(changes.inFocus&&!changes.inFocus.firstChange)this.updateHoverState(!!this.inFocus)}
  updateHoverState(value){if(this.showHoverState===!!value)return;this.showHoverState=!!value;Promise.resolve().then(()=>app.tick())}
  fallbackToDefaultHeroImage(){this.heroImageUrl='assets/img/DefaultGameArt.jpg'}
  fallbackToDefaultAppIcon(){this.appIconUrl='assets/img/fallback-app-icon.svg'}
  onLearnMore(){} onGetClick(){} onOpenClick(){} onRemoveClick(){} onSeeWhy(){} onTryInBrowser(){} onOpenInBrowser(){const id=this.appMetadata?.id,url=discoverSites[id];if(!trusted||!Object.prototype.hasOwnProperty.call(discoverSites,id)||!url||this.appMetadata?.browserClientUrl!==url||typeof request!=='function')return;void request('LAUNCHER_OPEN_DISCOVER_SITE',{id}).catch(e=>console.warn('Discover website:',e.message))} onStopDownloadClick(){}
 }
 DiscoverCard.ɵfac=()=>new DiscoverCard();
 DiscoverCard.ɵcmp=ng.VBU({type:DiscoverCard,selectors:cardBase.selectors,template:cardBase.template,decls:cardBase.decls,vars:cardBase.vars,consts:cardBase.consts,styles:cardBase.styles,features:[ng.OA$],inputs:{appMetadata:'appMetadata',inFocus:'inFocus'},dependencies:[...cardBase.directiveDefs().map(d=>d.type),...(cardBase.pipeDefs?.()||[]).map(d=>d.type)]});
 function paintDiscover(){if(!ref||!discoverCatalog)return;const locale=String(document.documentElement.lang||'').toLowerCase().startsWith('th')?'th':'en';if(discoverLocale===locale)return;discoverLocale=locale;const lane=discoverCatalog[locale];ref.instance.appsTitle=lane.title;ref.instance.appMetadatas=lane.cards.map(row=>({...row,componentName:row.id,supported:false,browserClientUrl:discoverSites[row.id]}));ref.changeDetectorRef.detectChanges()}
 async function loadDiscover(){try{const response=await fetch('assets/img/next-discover/catalog.json',{cache:'no-store'});if(!response.ok)throw Error('Discover catalog unavailable');const data=await response.json();const valid=lane=>lane&&typeof lane.title==='string'&&Array.isArray(lane.cards)&&lane.cards.length===3&&lane.cards.every(row=>typeof row.id==='string'&&typeof row.title==='string'&&typeof row.shortDescription==='string'&&typeof row.longDescription==='string'&&Object.prototype.hasOwnProperty.call(discoverSites,row.id)&&row.website===discoverSites[row.id]&&['GAME_ICON','HERO_IMAGE'].every(key=>/^assets\/img\/next-discover\/[a-f0-9-]+-(?:hero|icon)\.(?:png|jpg)$/.test(row.images?.[key])));if(!valid(data.en)||!valid(data.th)||new Set(data.en.cards.map(x=>x.id)).size!==3||data.en.cards.some((row,i)=>row.id!==data.th.cards[i].id))throw Error('Invalid Discover catalog');discoverCatalog=data;paintDiscover()}catch(e){console.warn('Discover:',e.message)}}
 const trusted=location.protocol==='http:'&&['127.0.0.1','localhost'].includes(location.hostname)&&typeof window.cefQuery==='function';
 let busy=false,last=[],ref,registration=null,paintedKey=null,homeActive=false,registrationPending=false,registrationEpoch=0;
 const {buttonKey,buttonLabel,fnKey,safeLink,safeImage,textValue,escapeText}=announcementPolicy;
 const welcome=()=>({id:"next-welcome",title:"Welcome to ShadowPlay NEXT",heroImage:"assets/img/next-welcome-new.png",marqueeHeroImage:"assets/img/next-welcome-new.png",fallbackImage:"assets/img/next-welcome-new.png",type:"FullBleedImage",body:""});
 const news=()=>registration?[welcome(),registration]:[welcome()];
 function publicRegistration(r){
  if(r?.ok!==true||r.build!=='no_channel'||r.document?.schema_version!==1||!Array.isArray(r.document.builds)||r.document.builds.length>3)return null;
  const entries=r.document.builds.filter(e=>e?.build==='no_channel');if(entries.length!==1||!Array.isArray(entries[0].banners)||entries[0].banners.length>8)return null;
  const matches=entries[0].banners.filter(x=>x?.slot===2);if(matches.length!==1)return null;
  const item=matches[0],title=textValue(item.title,160),body=textValue(item.subtext,500),image=safeImage(item.url_banner),key=buttonKey(item.bt);
  if(!title&&!body&&!image)return null;
  const row={id:'next-cbt1',title,body:escapeText(body),heroImage:image,marqueeHeroImage:image,fallbackImage:image==='assets/img/next-cbt1.png'?image:image?'assets/img/next-welcome-new.png':'',type:'FullBleedImage'};
  if(key&&key!=='BT.Open_Overlay'&&!fnKey(item.url)&&safeLink(item.url))row.nextAction={key,uri:item.url};
  return row;
 }
 const showNotice=message=>{if(!message)return;console.warn('Game Profile:',message)};
 async function api(route,body){
   const response=await fetch('/Duluka/v1/ontology/history'+route,{method:body===undefined?'GET':'POST',headers:{'X-NEXT-Game-Profile':'1',...(body===undefined?{}:{'Content-Type':'application/json'})},...(body===undefined?{}:{body:JSON.stringify(body)}),cache:'no-store'});
   const json=await response.json();if(!response.ok||json.error)throw Error(json.error||'History request failed');return json;
 }
 const safeGame=row=>row&&typeof row.gameId==='string'&&row.gameId.length<=128&&typeof row.displayName==='string'&&typeof row.exePath==='string'&&/^[a-z]:[\\/].+\.exe$/i.test(row.exePath)&&Number.isFinite(row.lastPlayedUtcMs);
 class NativeHome{
  constructor(){
   this.hostClass='nv-app-component-wrapper';this.isLoading=false;this.sectionItems=[];
   this.itemProperty={widthCSSVar:'--program-tile-width',heightCSSVar:'--program-tile-height-with-padding',marginCSSVar:'--program-tile-margins',maxWidthCSSVar:'--program-tile-max-width',maxHeightCSSVar:'--program-tile-max-height-with-padding'};
   this.containerLeftMarginStr='--container-left-margin';this.containerTopMarginStr='--container-top-margin';
   this.showScanningState=false;this.showEmptyState=false;this.allProgramsHidden=false;this.maxSeeAllCount=1;this.errorIndicator={isLocalGameError:false,isNvcplError:false};
   this.enableAnimation=!window.matchMedia('(prefers-reduced-motion: reduce)').matches;this.resizeWindowBufferTime=50;this.scanStatus=false;this.areApplicationsFetched=true;
   this.marqueeGradientOverrides={leftEdge:false,leftMerge:true,bottomEdge:true,background:true,backgroundOverhang:false};
   this.marqueeImageOverrides={disableMask:true,formatImages:false,globalFallbackImageUrl:'assets/img/next-welcome-new.png',customBackground:true};
   this.marqueeOverlayOverrides={contentOverlayType:'FullBleedImage'};
   this.marqueeItems=[welcome()];
   this.appMetadatas=[];this.appsTitle='';this.pageHighlightSection='Discover';this.appCardInFocus=null;
  }
  trackAppId(_,row){return row.id}
  onMarqueeActionClicked(){} marqueeScrolled(){} marqueeAutoScrollCancelled(){} imageLoadFailure(){} beforeChangeSlide(){} onFocusChange(e,i){this.appCardInFocus=e?i:null}
  onSeeAllClicked(){onSeeAll?.()}
  goToGraphicsWithFilterApplied(){onSeeAll?.()}
  goToGraphicsSettings(tile){const game=last.find(g=>g.gameId===tile.id);if(game)onSettings(game)}
  async play(tile){if(!trusted)return;try{const data=await api('/play',{gameId:tile.id});if(data.launched!==true)throw Error('Game did not launch')}catch(e){showNotice(e.message)}}
 }
 NativeHome.ɵfac=()=>new NativeHome();
 NativeHome.ɵcmp=ng.VBU({type:NativeHome,selectors:original.selectors,template:original.template,decls:original.decls,vars:original.vars,consts:original.consts,styles:original.styles,hostVars:original.hostVars,hostBindings:original.hostBindings,data:original.data,dependencies:[...original.directiveDefs().filter(d=>d.selectors[0][0]!=="nv-app-card"&&d.selectors[0][1]!=="nvappScrollHighlight").map(d=>d.type),DiscoverCard,...(original.pipeDefs?.()||[]).map(d=>d.type)]});
 home.id="next-native-home";home.parentElement.classList.add('next-home-page-host');const hideStyle=document.createElement("style");hideStyle.textContent="#next-native-home[hidden]{display:none!important}.next-home-page-host>[hidden]{display:none!important}#next-native-home:not([hidden]){width:100%!important;max-width:100%!important;min-width:0!important;box-sizing:border-box;height:100%;max-height:100%;min-height:0;overflow-y:auto;overflow-x:hidden;overscroll-behavior:contain}#next-native-home .app-home-layout{height:auto!important;min-height:100%;flex:0 0 auto!important}#next-native-home nv-app-card .menu-button,#next-native-home nv-app-card .learn-more-link{display:none!important}#next-native-home nv-app-program-tile .program-tile-image-container>img[src^='data:image/webp;base64,']{object-fit:cover!important;object-position:center center!important}";document.head.append(hideStyle);ref=app.bootstrap(NativeHome,home);void loadDiscover();
 // The archived native Settings slot is empty without NVIDIA services;
 // preserve its original slot, native Angular Material raised-button and CSS.
// Website background: source extracted from public/JS/index/script.js and CSS/index/style.css.
 // Scope its animation to the native CBT1 image slot; no page imports or live website requests.
 const registrationBackground=createRegistrationBackground(home);
  const controls=new Map();let cbtControl=null,cbtHost=null;
 class CbtControl{constructor(){this.label='';this.open=()=>{}}}
 CbtControl.ɵfac=()=>new CbtControl();
 CbtControl.ɵcmp=ng.VBU({type:CbtControl,selectors:[['next-home-cbt-button']],dependencies:[req(47973).iV],decls:2,vars:1,consts:[['mat-raised-button','','color','accent',1,'font-button2']],template(f,c){if(f&1){ng.j41(0,'button',0);ng.bIt('click',()=>c.open());ng.EFF(1);ng.k0s()}if(f&2){ng.R7$();ng.JRh(c.label)}}});
 function registrationIsVisible(){const dots=[...home.querySelectorAll('nv-hig-marquee .marquee-indicators li')],index=dots.findIndex(x=>x.classList.contains('active'));return homeActive&&!home.hidden&&!!registration&&index===1;}
 function syncCbtButton(){
  const slot=home.querySelector('nv-hig-marquee .full-bleed-overlay-content'),action=registration?.nextAction,label=buttonLabel(action?.key);
  const show=registrationIsVisible()&&slot&&label&&safeLink(action?.uri);
  if(cbtControl&&(!show||!cbtHost.isConnected||cbtHost.parentElement!==slot)){cbtControl.destroy();cbtHost.remove();cbtHost=null;cbtControl=null}
  if(!show)return;
  if(!cbtControl){cbtHost=document.createElement('next-home-cbt-button');slot.append(cbtHost);cbtControl=app.bootstrap(CbtControl,cbtHost)}
  const key=action.key,uri=action.uri;cbtControl.instance.open=()=>{const current=registration?.nextAction;if(registrationIsVisible()&&current?.key===key&&current?.uri===uri&&safeLink(uri))void request('LAUNCHER_OPEN_BUILD_ANNOUNCEMENT',{url:uri}).catch(()=>{});};
  if(cbtControl.instance.label!==label){cbtControl.instance.label=label;cbtControl.changeDetectorRef.detectChanges()}
 }
 class SettingsControl{constructor(){this.label=document.documentElement.lang.toLowerCase().startsWith('th')?'ตั้งค่า':'Settings';this.open=()=>{}}}
 SettingsControl.ɵfac=()=>new SettingsControl();
 SettingsControl.ɵcmp=ng.VBU({type:SettingsControl,selectors:[['next-home-settings-button']],dependencies:[req(47973).iV],decls:2,vars:1,consts:[['mat-raised-button','','color','accent','aria-label','Settings',1,'launch-button','font-button2']],template(f,c){if(f&1){ng.j41(0,'button',0);ng.bIt('click',()=>c.open());ng.EFF(1);ng.k0s()}if(f&2){ng.R7$();ng.JRh(c.label)}}});
 const observer=new MutationObserver(()=>{syncCbtButton();registrationBackground.sync();
  for(const [slot,control] of controls)if(!slot.isConnected){controls.delete(slot);control.destroy()}
  for(const slot of home.querySelectorAll('nv-app-program-tile .program-tile-button > div:first-child')){
   if(controls.has(slot)||slot.querySelector('button'))continue;
   const tile=slot.closest('nv-app-program-tile'),name=tile?.querySelector('[aria-label]')?.getAttribute('aria-label');
   const matches=last.filter(g=>g.displayName===name);if(matches.length!==1)continue;
   const id=matches[0].gameId,buttonHost=document.createElement('next-home-settings-button');slot.append(buttonHost);
   const control=app.bootstrap(SettingsControl,buttonHost);controls.set(slot,control);
   control.instance.open=()=>{const game=last.find(g=>g.gameId===id);if(game)onSettings(game)};
   control.changeDetectorRef.detectChanges();const button=buttonHost.querySelector('button'),originalScope=slot.getAttributeNames().find(x=>x.startsWith('_ngcontent-'));if(button&&originalScope)button.setAttribute(originalScope,'');
  }
 });
 observer.observe(home,{childList:true,subtree:true});
 async function refresh(){if(!trusted||busy)return;busy=true;try{const data=await api('');if(!Array.isArray(data.games))throw Error('Invalid history');last=data.games.filter(safeGame).slice(0,12);ref.instance.sectionItems=last.map(game=>({id:game.gameId,title:game.displayName,tvBannerImage:game.artworkVerified===true&&typeof game.artworkDataUri==='string'&&game.artworkDataUri.length<=350000&&/^data:image\/webp;base64,[A-Za-z0-9+/=]+$/.test(game.artworkDataUri)?game.artworkDataUri:'assets/img/DefaultGameArt.jpg',visibility:true,type:{isCreativeApp:false,isManualAddition:false}}));ref.changeDetectorRef.detectChanges()}catch(e){showNotice(e.message)}finally{busy=false}}
 function paint(){paintDiscover();const key=JSON.stringify(registration);if(key!==paintedKey){paintedKey=key;ref.instance.marqueeItems=news();}ref.changeDetectorRef.detectChanges();syncCbtButton();registrationBackground.sync()}
 function applyPublicRegistration(r){const next=publicRegistration(r);if(JSON.stringify(next)!==JSON.stringify(registration)){registration=next;paint();}}
 function setActive(value){if(homeActive===value)return;homeActive=value;registrationBackground.sync();syncCbtButton();}
 publicAnnouncementStore.subscribe(applyPublicRegistration);void publicAnnouncementStore.read(false);
 if(trusted){refresh();setInterval(refresh,15000)}
 return {paint,refresh,setActive};

}
module.exports=mountLauncherHome;