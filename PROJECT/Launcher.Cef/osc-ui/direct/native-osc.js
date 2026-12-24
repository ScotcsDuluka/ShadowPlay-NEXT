// Bind existing Launcher state to the original OSC sidebar, app bar and Angular router.
window.launcherNative = function(req, ng, browser, animations, sprite) {
 const nv=req(1229), icons=req(29370), slide=req(62141), router=req(14354);
 const {of}=req(43848), Subject=req(26513).t;
 const widgets={'nv-item-button':req(43822).j,'nv-dropdown':req(83486).T,'mat-slide-toggle':slide.P2};
 const sidebar=req(27216).kc;
 const menu=req(23540).MainMenuModule.ɵinj.imports[4].providers[0].useValue[0].component.ɵcmp;
 widgets['nv-main-menu-item']=menu.directiveDefs().find(d=>d.selectors[0][0]==='nv-main-menu-item').type;
 const settings=req(39216).SettingsModule.ɵinj.imports[4].providers[0].useValue[0].component.ɵcmp;
 const byId=id=>document.getElementById(id);
 const title$=new Subject({title:'NEXT Launcher',params:{}}),navButton$=new Subject('');
 let app, routes, page, sync=()=>{};
 const go=path=>routes.navigateByUrl('/'+path,{skipLocationChange:true});
 const bar={title$,navButton$,active$:of(false),icons$:of([
    {id:'btnClose',icon:'close'},{id:'btnMin',icon:'minimize'},{id:'btnAccount',icon:'account_circle'}
 ]),clickBack:()=>go(page==='Core10'?'Core5':page==='Core5'?'Core':''),clickIcon:id=>byId(id).click()};
 const display={setHideSidebar(){},getHideSidebar:()=>false,isDisplayStateCheckComplete:()=>of(false),
   getRtxHdrStatus$:()=>of(false),getCurrentDesktopModeImmediate:()=>true,getOutsideClickState:()=>false};
 const labels=['Power','Core','Addons'];
 function route(name){
  class LauncherRoute {
   constructor(){this.host=ng.rXU(ng.aKT).nativeElement;this.refs=[]}
   ngAfterViewInit(){queueMicrotask(()=>{if(this.host.isConnected)render(this,name)})}
   ngOnDestroy(){
     const cleanup=()=>this.refs.forEach(r=>r.destroy());
     if(!this.host.isConnected)return cleanup();
     const observer=new MutationObserver(()=>{if(!this.host.isConnected){observer.disconnect();cleanup()}});
     observer.observe(this.host.parentNode,{childList:true});
   }
  }
  LauncherRoute.ɵfac=()=>new LauncherRoute();
  LauncherRoute.ɵcmp=ng.VBU({type:LauncherRoute,selectors:[['igo-launcher-'+(name||'home')]],decls:0,vars:0,template(){},styles:settings.styles});
  return {path:name,component:LauncherRoute,data:{level:name==='Core10'?3:name==='Core5'?2:name?1:0}};
 }
 function render(owner,name) {
  const updates=[];
  page=name;
  const key=name.startsWith('Core')?'Core':name;
  if(key)byId('quickNav'+key).click();
  function mount(tag,read){
    const node=document.createElement(tag);
    owner.host.append(node);
    const ref=app.bootstrap(widgets[tag],node);
    owner.refs.push(ref);
    let prev;
    updates.push(()=>{
      const props=read(),key=JSON.stringify(props);
      if(key===prev)return;
      prev=key;
      for(const [k,v] of Object.entries(props))ref.setInput(k,v);
      ref.changeDetectorRef.detectChanges();
    });
    return ref;
  }
  const text=id=>byId(id).textContent.trim();
  function item(icon,title,sub,click,disabled=()=>false,chevron=false){
    const button=mount('nv-item-button',()=>({svgIcon:icon,titleString:title(),subTitle:sub?.()||'',
     subtitleVisible:!!sub,disabled:disabled(),chevron,applyGeometry:true}));
    if(click)button.instance.clicked.subscribe(click);
    else button.location.nativeElement.querySelector('button').tabIndex=-1;
  }
  function select(id){
    const el=byId(id);
    const ref=mount('nv-dropdown',()=>({maxHeight:300,input:Array.from(el.options,o=>o.textContent),selection:el.selectedIndex,disabled:el.disabled}));
    ref.instance.selectionChanged.subscribe(i=>{
      if(!el.disabled&&el.options[i]){el.selectedIndex=i;el.dispatchEvent(new Event('change',{bubbles:true}))}
    });
    updates.push(()=>ref.location.nativeElement.querySelector('button').setAttribute('aria-label',el.getAttribute('aria-label')||text('pickerTitle')));
  }
  if(!name){
    labels.forEach((key,i)=>item(['heads_up_display','view_grid','add_square'][i],()=>text('quickNav'+key),null,()=>go(key),undefined,true));
    select('launcherLanguage');
  }else if(name==='Power'){
    const toggle=byId('quickPowerToggle');
    const row=mount('nv-main-menu-item',()=>({icon:'power',titleString:text('quickPowerState'),subTitle:text('quickPowerNote'),subtitleVisible:true,disabled:toggle.disabled}));
    const sw=mount('mat-slide-toggle',()=>({checked:toggle.getAttribute('aria-pressed')==='true',disabled:toggle.disabled,'aria-label':text('quickPowerToggle')}));
    row.location.nativeElement.firstElementChild.lastElementChild.append(sw.location.nativeElement);
    sw.instance.change.subscribe(()=>{toggle.click();sw.instance.checked=toggle.getAttribute('aria-pressed')==='true'});
    item('desktop_windows',()=>text('pickerTitle'),()=>text('overlayUiHint'));
    select('overlayUi');
    item('open_in_new',()=>text('quickOpenOverlay'),()=>text('actionStatus')||text('bridgeState'),()=>byId('quickOpenOverlay').click(),()=>byId('quickOpenOverlay').disabled);
  }else if(key==='Core'){
    const list=['storage','heads_up_display','app','videocam','gpu','keyboard','devices','link','photo_camera','movie','settings'];
    const offset=Number(name.slice(4))||0;
    Array.from(document.querySelectorAll('.quick-module-head')).slice(offset,offset+5).forEach((el,i)=>item(list[i+offset],()=>el.querySelector('.quick-module-copy').lastElementChild.textContent,()=>el.querySelector('.quick-module-state').textContent));
    if(offset+5<list.length)item('chevron_right',()=>text('quickNavCore')+' '+(offset+6)+'–'+Math.min(offset+10,list.length),null,()=>go('Core'+(offset+5)));
  }else{
    const empty=document.querySelector('.launcher-empty');
    item('add_square',()=>empty.querySelector('h2,h3,strong').textContent,()=>empty.querySelector('p').textContent);
  }
  let previous;
  sync=()=>{
    const title=name?text('quickNav'+key):'NEXT Launcher';
    if(previous!==title){previous=title;title$.next({title,params:{}});navButton$.next(name?'arrow_left':'')}
    updates.forEach(fn=>fn());
  };
  sync();
 }
 class LauncherModule {
  ngDoBootstrap(application){
    app=application;
    const injector=app.injector;
    injector.get(icons.tp).addSvgIconSetLiteral(injector.get(browser.up).bypassSecurityTrustHtml(sprite));
    routes=injector.get(router.Ix);
    app.bootstrap(sidebar,document.querySelector('nv-sidebar'));
    routes.initialNavigation();
    new MutationObserver(()=>sync()).observe(byId('commands'),{subtree:true,attributes:true,childList:true,characterData:true});
    window.addEventListener('keydown',e=>{
      if(document.querySelector('.cdk-overlay-pane')||e.altKey||e.ctrlKey||e.metaKey)return;
      const name=labels[Number(e.key)-1];
      if(name||(e.key==='Escape'&&page)){e.stopImmediatePropagation();e.preventDefault();name?go(name):bar.clickBack()}
    },true);
  }
 }
 LauncherModule.ɵfac=()=>new LauncherModule();
 LauncherModule.ɵmod=ng.$C({type:LauncherModule});
 LauncherModule.ɵinj=ng.G2t({imports:[req(94485).q1,browser.Bb,animations,req(96542).h.forRoot(),icons.m_,slide.jm,req(44296).bB,req(44186).uc,req(47973).wG,req(3457).w2,req(28139).Cc,
 router.iI.forRoot(['',...labels,'Core5','Core10'].map(route),{useHash:true,initialNavigation:'disabled'})],
 providers:[
 {provide:req(99469).J6,useValue:{getLogger:()=>console}},{provide:req(99469).iH,useValue:{isRTLLayoutEnabled:false}},
 {provide:req(56785).ED,useValue:{enabled:false}},{provide:req(56785).c_,useValue:{}},
 {provide:nv.gZv,useValue:bar},{provide:nv.Bqk,useValue:display},{provide:nv.k$F,useValue:{GFNCefClient:false}},
 ...[nv.Vlf,nv.h8x,nv.zX$].map(provide=>({provide,useValue:{}})),
  // Desktop keyboard and mouse use Material's own menu focus, not gamepad navigation.
  {provide:req(94222).E,useValue:{enabled:false}},
  {provide:req(42884).O,useValue:null},
  {provide:req(68868).p,useValue:{lastFocusOrigin:'keyboard'}},
  {provide:nv.Rvq,useValue:{isTVMode:()=>false,enlargeIGOTextFont:()=>false,isNvApp:()=>true}},
  {provide:nv.o_p,useValue:{disableEscapeEvent:()=>{}}}
 ]});
 return browser.sG().bootstrapModule(LauncherModule).catch(e=>console.error(e.stack||e));
};
