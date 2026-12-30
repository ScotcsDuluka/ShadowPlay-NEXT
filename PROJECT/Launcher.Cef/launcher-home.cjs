'use strict';
// Full original WWW Home component: its native marquee, carousel, tile,
// header/empty & app sections and stylesheet. Replace only its data/services.
function mountLauncherHome({home,app,ng,req,NativeHomeLayout,getCbtPublicStatus,openCbt,onSettings,onSeeAll}){
 const original=NativeHomeLayout.ɵcmp;
 const trusted=location.protocol==='http:'&&['127.0.0.1','localhost'].includes(location.hostname)&&typeof window.cefQuery==='function';
 let busy=false,last=[],ref,cbtOpen=false,paintedKey=null;const th=()=>String(document.documentElement.lang||"").toLowerCase().startsWith("th");const cbtLabel=()=>th()?"สมัคร CBT1":"Apply for CBT1";const welcome=()=>({id:"next-welcome",title:"Welcome to ShadowPlay NEXT",heroImage:"assets/img/next-welcome-new.png",marqueeHeroImage:"assets/img/next-welcome-new.png",fallbackImage:"assets/img/next-welcome-new.png",type:"FullBleedImage",body:""});
 const cbtNews=()=>({...welcome(),id:"next-cbt1",heroImage:"assets/img/next-cbt1.png",marqueeHeroImage:"assets/img/next-cbt1.png",fallbackImage:"assets/img/next-cbt1.png",title:th()?"เปิดรับสมัคร CBT1 แล้ว":"CBT1 registration is open",body:""});const news=()=>cbtOpen?[welcome(),cbtNews()]:[welcome()];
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
   this.enableAnimation=false;this.resizeWindowBufferTime=50;this.scanStatus=false;this.areApplicationsFetched=true;
   this.marqueeGradientOverrides={leftEdge:false,leftMerge:true,bottomEdge:true,background:true,backgroundOverhang:false};
   this.marqueeImageOverrides={disableMask:true,formatImages:false,globalFallbackImageUrl:'assets/img/next-welcome-new.png',customBackground:true};
   this.marqueeOverlayOverrides={contentOverlayType:'FullBleedImage'};
   this.marqueeItems=[welcome()];
   this.appMetadatas=[];this.appsTitle='';this.pageHighlightSection=0;
  }
  trackAppId(_,row){return row.id}
  onMarqueeActionClicked(e){if(cbtOpen&&e?.id==="next-cbt1"&&e?.action?.uri==="https://shadowplay-next.pages.dev/cbt/")void openCbt?.().catch(()=>{})} marqueeScrolled(){} marqueeAutoScrollCancelled(){} imageLoadFailure(){} beforeChangeSlide(){} onFocusChange(){}
  onSeeAllClicked(){onSeeAll?.()}
  goToGraphicsWithFilterApplied(){onSeeAll?.()}
  goToGraphicsSettings(tile){const game=last.find(g=>g.gameId===tile.id);if(game)onSettings(game)}
  async play(tile){if(!trusted)return;try{const data=await api('/play',{gameId:tile.id});if(data.launched!==true)throw Error('Game did not launch')}catch(e){showNotice(e.message)}}
 }
 NativeHome.ɵfac=()=>new NativeHome();
 NativeHome.ɵcmp=ng.VBU({type:NativeHome,selectors:original.selectors,template:original.template,decls:original.decls,vars:original.vars,consts:original.consts,styles:original.styles,hostVars:original.hostVars,hostBindings:original.hostBindings,data:original.data,dependencies:[...original.directiveDefs().map(d=>d.type),...(original.pipeDefs?.()||[]).map(d=>d.type)]});
 home.id="next-native-home";const hideStyle=document.createElement("style");hideStyle.textContent="#next-native-home[hidden]{display:none!important}#next-native-home nv-app-program-tile .program-tile-image-container>img[src^='data:image/webp;base64,']{object-fit:cover!important;object-position:center center!important}";document.head.append(hideStyle);ref=app.bootstrap(NativeHome,home);
 // The archived native Settings slot is empty without NVIDIA services;
 // preserve its original slot, native Angular Material raised-button and CSS.
// Website background: source extracted from public/JS/index/script.js and CSS/index/style.css.
 // Scope its animation to the native CBT1 image slot; no page imports or live website requests.
 const cbStyle=document.createElement('style');cbStyle.textContent=".next-cbt-animated-bg {\n  background: linear-gradient(-45deg, #000000, #0a0a0a, #0f1510, #0a0f0a);\n  background-size: 400% 400%; animation: next-cbt-gradient-shift 15s ease infinite;\n}\n.next-cbt-animated-bg::before {\n  content: ''; position: absolute; top: 0; left: 0; right: 0; bottom: 0;\n  background: radial-gradient(circle at 30% 40%, rgba(118, 185, 0, 0.08) 0%, transparent 60%),\n              radial-gradient(circle at 70% 60%, rgba(0, 212, 255, 0.04) 0%, transparent 60%);\n  pointer-events: none; z-index: 0;\n}\n.next-cbt-animated-bg::after {\n  content: ''; position: absolute; top: 0; left: 0; right: 0; bottom: 0;\n  background-image: \n    radial-gradient(2px 2px at 20% 30%, rgba(118, 185, 0, 0.4), transparent),\n    radial-gradient(2px 2px at 40% 70%, rgba(118, 185, 0, 0.3), transparent),\n    radial-gradient(2px 2px at 80% 40%, rgba(0, 212, 255, 0.3), transparent),\n    radial-gradient(2px 2px at 90% 80%, rgba(0, 212, 255, 0.2), transparent);\n  background-size: 200% 200%; animation: next-cbt-float 20s linear infinite;\n  pointer-events: none; z-index: 0;\n}\n@keyframes next-cbt-gradient-shift {\n  0% { background-position: 0% 50%; }\n  50% { background-position: 100% 50%; }\n  100% { background-position: 0% 50%; }\n}\n@keyframes next-cbt-float {\n  0%,100% { transform: translateY(0px); }\n  50% { transform: translateY(-20px); }\n}\n.next-cbt-animated-bg{position:absolute;inset:0;overflow:hidden;pointer-events:none;z-index:0}.next-cbt-animated-bg canvas{position:absolute;inset:0;width:100%;height:100%;pointer-events:none;z-index:1}.next-cbt-animated-bg[data-running=\"false\"],.next-cbt-animated-bg[data-running=\"false\"]::after{animation-play-state:paused}@media(prefers-reduced-motion:reduce){.next-cbt-animated-bg,.next-cbt-animated-bg::after{animation:none}}";document.head.append(cbStyle);
 let bg=null;
 function createCbtBackground(img){
  const layer=document.createElement('div');layer.className='next-cbt-animated-bg';layer.setAttribute('aria-hidden','true');layer.dataset.running='false';const canvas=document.createElement('canvas');layer.append(canvas);const ctx=canvas.getContext('2d');if(!ctx)return null;
  let particlesArray=[],particleCount=80,hasFinePointer=true,mouse={x:null,y:null,radius:120},frame=0,last=0,visible=false,destroyed=false;
     class Particle {
      constructor() {
        this.x = Math.random() * canvas.width;
        this.y = Math.random() * canvas.height;
        this.size = Math.random() * 0.5 + 1;
        this.speedX = Math.random() * 1.2 - 0.5;
        this.speedY = Math.random() * 1.2 - 0.5;
        this.opacity = Math.random() * 0.9 + 0.4;
      }
      update() {
        this.x += this.speedX;
        this.y += this.speedY;
        if (this.x > canvas.width || this.x < 0) this.speedX *= -1;
        if (this.y > canvas.height || this.y < 0) this.speedY *= -1;
        if (mouse.x && mouse.y) {
          const dx = this.x - mouse.x;
          const dy = this.y - mouse.y;
          const distance = Math.sqrt(dx * dx + dy * dy);
          if (distance < mouse.radius) {
            const force = (mouse.radius - distance) / mouse.radius;
            const angle = Math.atan2(dy, dx);
            this.x += Math.cos(angle) * force * 3;
            this.y += Math.sin(angle) * force * 3;
            this.x += (Math.random() - 0.5) * 2;
            this.y += (Math.random() - 0.5) * 2;
          }
        }
      }
      draw() {
        ctx.fillStyle = `rgba(118, 185, 0, ${this.opacity})`;
        ctx.beginPath();
        ctx.arc(this.x, this.y, this.size, 0, Math.PI * 2);
        ctx.fill();
      }
    }

    function initParticles() {
      particlesArray = [];
      for (let i = 0; i < particleCount; i++) particlesArray.push(new Particle());
    }

    function animateParticles() {
      if (!ctx) return;
      ctx.clearRect(0, 0, canvas.width, canvas.height);
      particlesArray.forEach(p => { p.update(); p.draw(); });
      if (hasFinePointer) {
        for (let a = 0; a < particlesArray.length; a++) {
          for (let b = a; b < particlesArray.length; b++) {
            const dx = particlesArray[a].x - particlesArray[b].x;
            const dy = particlesArray[a].y - particlesArray[b].y;
            const distance = Math.sqrt(dx * dx + dy * dy);
            if (distance < 120) {
              ctx.strokeStyle = `rgba(118, 185, 0, ${(110 - distance) / 120 * 0.95})`;
              ctx.lineWidth = 1;
              ctx.beginPath();
              ctx.moveTo(particlesArray[a].x, particlesArray[a].y);
              ctx.lineTo(particlesArray[b].x, particlesArray[b].y);
              ctx.stroke();
            }
          }
        }
      }
      
    }


 function resize(){const b=layer.getBoundingClientRect();if(b.width<1||b.height<1)return;const width=Math.max(1,Math.round(b.width)),height=Math.max(1,Math.round(b.height));if(canvas.width===width&&canvas.height===height)return;canvas.width=width;canvas.height=height;particleCount=Math.max(20,Math.min(80,Math.round(width*height*80/(1664*762))));initParticles();animateParticles()}
 function tick(now){frame=0;if(destroyed||!visible||document.hidden||home.hidden)return;if(now-last>=32){last=now;animateParticles()}frame=requestAnimationFrame(tick)}
 const reduce=window.matchMedia('(prefers-reduced-motion: reduce)');function sync(){if(destroyed)return;const running=visible&&!document.hidden&&!home.hidden&&!reduce.matches;layer.dataset.running=String(running);if(running&&!frame){last=0;frame=requestAnimationFrame(tick)}else if(!running&&frame){cancelAnimationFrame(frame);frame=0}}
 const io=new IntersectionObserver(e=>{visible=!!e[0]?.isIntersecting;sync()},{threshold:0.01});const ro=new ResizeObserver(resize);const vis=()=>sync();document.addEventListener('visibilitychange',vis);reduce.addEventListener('change',vis);img.parentElement.append(layer);img.style.visibility='hidden';ro.observe(layer);io.observe(layer);resize();
 return {img,layer,sync,dispose(){destroyed=true;if(frame)cancelAnimationFrame(frame);io.disconnect();ro.disconnect();document.removeEventListener('visibilitychange',vis);reduce.removeEventListener('change',vis);img.style.visibility='';layer.remove()}}
 }
 function syncCbtBackground(){const img=home.querySelector('nv-hig-marquee img[src="assets/img/next-cbt1.png"]');if(bg&&(!img||img!==bg.img||!bg.layer.isConnected)){bg.dispose();bg=null}if(img&&cbtOpen&&!bg)bg=createCbtBackground(img);bg?.sync()}
  const controls=new Map();let cbtControl=null,cbtHost=null;
 class CbtControl{constructor(){this.label=cbtLabel();this.open=()=>{if(cbtOpen)void openCbt?.().catch(()=>{})}}}
 CbtControl.ɵfac=()=>new CbtControl();
 CbtControl.ɵcmp=ng.VBU({type:CbtControl,selectors:[['next-home-cbt-button']],dependencies:[req(47973).iV],decls:2,vars:1,consts:[['mat-raised-button','','color','accent',1,'font-button2']],template(f,c){if(f&1){ng.j41(0,'button',0);ng.bIt('click',()=>c.open());ng.EFF(1);ng.k0s()}if(f&2){ng.R7$();ng.JRh(c.label)}}});
 function syncCbtButton(){
  const slot=Array.from(home.querySelectorAll('nv-hig-marquee .full-bleed-overlay-content')).find(el=>el.textContent.includes(cbtNews().title));if(cbtControl&&(!cbtOpen||!cbtHost.isConnected||cbtHost.parentElement!==slot)){cbtControl.destroy();cbtHost.remove();cbtHost=null;cbtControl=null}
  if(!slot||!cbtOpen)return;
  // Original marquee action may be omitted by the local data lane; reuse actual Launcher button.
  if(!cbtControl&&!Array.from(slot.querySelectorAll('button')).some(b=>b.textContent.trim()===cbtLabel())){cbtHost=document.createElement('next-home-cbt-button');slot.append(cbtHost);cbtControl=app.bootstrap(CbtControl,cbtHost)}
  if(cbtControl){const label=cbtLabel();if(cbtControl.instance.label!==label){cbtControl.instance.label=label;cbtControl.changeDetectorRef.detectChanges()}}
 }
 class SettingsControl{constructor(){this.label=document.documentElement.lang.toLowerCase().startsWith('th')?'ตั้งค่า':'Settings';this.open=()=>{}}}
 SettingsControl.ɵfac=()=>new SettingsControl();
 SettingsControl.ɵcmp=ng.VBU({type:SettingsControl,selectors:[['next-home-settings-button']],dependencies:[req(47973).iV],decls:2,vars:1,consts:[['mat-raised-button','','color','accent','aria-label','Settings',1,'launch-button','font-button2']],template(f,c){if(f&1){ng.j41(0,'button',0);ng.bIt('click',()=>c.open());ng.EFF(1);ng.k0s()}if(f&2){ng.R7$();ng.JRh(c.label)}}});
 const observer=new MutationObserver(()=>{syncCbtButton();syncCbtBackground();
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
 function paint(){const key=(cbtOpen?"open":"closed")+":"+th();if(key!==paintedKey){paintedKey=key;ref.instance.marqueeItems=news();}ref.changeDetectorRef.detectChanges();syncCbtButton();syncCbtBackground()}
 async function refreshCbt(){try{const r=await getCbtPublicStatus();cbtOpen=r?.ok===true&&r.accepting===true}catch(_){cbtOpen=false}paint()}
 if(typeof getCbtPublicStatus==="function"){void refreshCbt();setInterval(refreshCbt,60000)}
 if(trusted){refresh();setInterval(refresh,15000)}
 return {paint,refresh};
}
module.exports=mountLauncherHome;