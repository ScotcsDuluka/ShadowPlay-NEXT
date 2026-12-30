'use strict';
// Existing native Marquee / ProgramTile; the Container User is the sole
// authoritative owner of foreground matching and local history.
function mountLauncherHome({home,hero,app,ng,req,NativeProgramTile,homeStyles,onSettings}){
  const scope='data-next-home-scope',host='data-next-home-host';
  const mark=e=>{e.setAttribute(scope,'');return e};
  const el=(tag,cls,parent)=>{const e=mark(document.createElement(tag));e.className=cls;if(parent)parent.append(e);return e};
  home.setAttribute(host,'');home.classList.add('next-home-native');
  const style=document.createElement('style');
  // Original native Home layout rules, scoped to this Home host. No new card style.
  style.textContent=homeStyles.map(s=>s.replaceAll('[_ngcontent-%COMP%]','['+scope+']').replaceAll('[_nghost-%COMP%]','['+host+']')).join('\n')+
  '.next-home-native:not([hidden]){height:100%;min-height:0;overflow:auto;box-sizing:border-box}.next-home-native .programs-carousel{overflow-x:auto;overflow-y:hidden;display:flex;gap:8px;padding:8px var(--rwd-container-side-spacing,16px);box-sizing:border-box}.next-home-native .programs-carousel>nv-app-program-tile{flex:0 0 auto}.next-home-native .program-empty-state{margin:0;padding-top:12px;padding-bottom:20px}';
  document.head.append(style);
  const layout=el('div','app-home-layout',home);mark(hero);hero.classList.add('home-marquee');layout.append(hero);
  const recent=el('section','programs-section',layout);
  const titleRow=el('div','programs-section-title-row',recent),title=el('p','font-header6',titleRow);
  const carousel=el('div','programs-carousel',recent),note=el('p','program-empty-state font-body2 font-color-primary',recent);
  const refs=new Map();const settingsControls=new Map();
  let last=[],busy=false,status='waiting',notice='';
  const trusted=location.protocol==='http:'&&['127.0.0.1','localhost'].includes(location.hostname)&&typeof window.cefQuery==='function';
  const th=()=>document.documentElement.lang.toLowerCase().startsWith('th');
  const label=(a,b)=>th()?b:a;
  function safeGame(row){return row&&typeof row.gameId==='string'&&row.gameId.length<=128&&typeof row.displayName==='string'&&typeof row.exePath==='string'&&/^[a-z]:[\\/].+\.exe$/i.test(row.exePath)&&Number.isFinite(row.lastPlayedUtcMs)}
  async function api(route,body){
    const response=await fetch('/Duluka/v1/ontology/history'+route,{method:body===undefined?'GET':'POST',headers:{'X-NEXT-Game-Profile':'1',...(body===undefined?{}:{'Content-Type':'application/json'})},...(body===undefined?{}:{body:JSON.stringify(body)}),cache:'no-store'});
    const json=await response.json();if(!response.ok||json.error)throw Error(json.error||'History request failed');return json
  }
  async function play(id){if(!trusted)return;notice='';try{const data=await api('/play',{gameId:id});if(data.launched!==true)throw Error('Game did not launch');notice=label('Game launch requested.','ส่งคำขอเปิดเกมแล้ว')}catch{notice=label('Could not launch this game.','ไม่สามารถเปิดเกมนี้ได้')}paint()}
  function paint(){
    title.textContent=label('Game Profile','โปรไฟล์เกม');
    const ids=new Set(last.map(g=>g.gameId));
    for(const [id,ref] of refs)if(!ids.has(id)){settingsControls.get(id)?.observer.disconnect();settingsControls.get(id)?.control?.destroy();settingsControls.delete(id);ref.destroy();refs.delete(id)}
    for(const [index,game] of last.entries()){
      let ref=refs.get(game.gameId);
      const tile={id:game.gameId,title:game.displayName,tvBannerImage:'assets/img/DefaultGameArt.jpg',type:{isCreativeApp:false,isManualAddition:false}};
      if(!ref){
        const e=el('nv-app-program-tile','',carousel);
        // Real component constructor, template, styles and hover buttons.
        ref=app.bootstrap(NativeProgramTile,e);refs.set(game.gameId,ref);
        ref.instance.playEvent.subscribe(()=>play(game.gameId));
        ref.instance.graphicsSettings.subscribe(()=>{const current=last.find(g=>g.gameId===game.gameId);if(current)onSettings(current)});
        // Native ProgramTile has a Settings slot, but the archived bundle leaves it
        // empty when its original NVIDIA service is absent. Mount the original
        // Angular Material raised button into that slot; the card itself is native.
        let control=null,slot=null;
        const observer=new MutationObserver(()=>{
          const nextSlot=e.querySelector('.program-tile-button > div:first-child');
          if(nextSlot===slot)return;
          if(control){control.destroy();control=null}slot=nextSlot;
          if(!slot||slot.querySelector('button'))return;
          class SettingsControl{constructor(){this.label=label('Settings','ตั้งค่า')}}
          SettingsControl.ɵfac=()=>new SettingsControl();
          SettingsControl.ɵcmp=ng.VBU({type:SettingsControl,selectors:[['next-home-settings-button']],dependencies:[req(47973).iV],decls:2,vars:1,consts:[['mat-raised-button','','color','accent','aria-label','Settings',1,'launch-button','font-button2']],template(f,c){if(f&1){ng.j41(0,'button',0);ng.bIt('click',()=>ref.instance.goToGraphicsSettings());ng.EFF(1);ng.k0s()}if(f&2){ng.R7$();ng.JRh(c.label)}}});
          const buttonHost=document.createElement('next-home-settings-button');slot.append(buttonHost);control=app.bootstrap(SettingsControl,buttonHost);const button=buttonHost.querySelector('button');const originalScope=slot.getAttributeNames().find(x=>x.startsWith('_ngcontent-'));if(button&&originalScope)button.setAttribute(originalScope,'');
          settingsControls.get(game.gameId).control=control;
        });
        settingsControls.set(game.gameId,{observer,control:null});observer.observe(e,{childList:true,subtree:true});
      }
      ref.setInput('tile',tile);ref.setInput('tvBannerImage',tile.tvBannerImage);ref.changeDetectorRef.detectChanges();
      // Preserve actual recency order when a game becomes active again.
      if(carousel.children[index]!==ref.location.nativeElement)carousel.insertBefore(ref.location.nativeElement,carousel.children[index]||null);
    }
    carousel.hidden=!last.length;
    note.hidden=!notice&&status!=='unavailable';
    note.textContent=notice||(status==='unavailable'?label('Game history is unavailable.','ไม่สามารถอ่านประวัติเกมได้'):'');
  }
  async function refresh(){if(!trusted||busy)return;busy=true;try{const data=await api('');if(!Array.isArray(data.games))throw Error('Invalid history');last=data.games.filter(safeGame).slice(0,12);status='ready'}catch{status='unavailable'}finally{busy=false;paint()}}
  paint();if(trusted){refresh();setInterval(refresh,15000)}return {paint,refresh};
}
module.exports=mountLauncherHome;