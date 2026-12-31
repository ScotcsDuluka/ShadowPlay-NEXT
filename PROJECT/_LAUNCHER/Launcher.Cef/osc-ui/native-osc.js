// The launcher owns all actions. OSC supplies the compiled Angular controls.
window.launcherNative = function (req, ng, browser, animations, sprite) {
 const nv=req(1229), icons=req(29370), slide=req(62141);
 const widgets={'nv-item-button':req(43822).j,'nv-dropdown':req(83486).T,
   'mat-slide-toggle':slide.P2,'mat-icon':icons.An};
 const byId=id=>document.getElementById(id);
 const ready=()=>document.body.classList.add('isLtr','osc-ready');
 class LauncherModule {
  ngDoBootstrap(app) {
   const injector=app.injector;
   injector.get(icons.tp).addSvgIconSetLiteral(injector.get(browser.up).bypassSecurityTrustHtml(sprite));
   const updates=[];
   function mount(tag,before,css,initial,read) {
     const el=document.createElement(tag);
     before.before(el);
     const ref=app.bootstrap(widgets[tag],el);
     el.classList.add(...css.split(' '));
     const update=(props)=>{
       for (const [key,value] of Object.entries(props)) ref.setInput(key,value);
       ref.changeDetectorRef.detectChanges();
     };
     update(initial);
     if(read) {
       let previous;
       updates.push(()=>{
         const props=read(), key=JSON.stringify(props);
         if(key!==previous) {previous=key; update(props);}
       });
     }
     return ref;
   }
   function action(id,svgIcon,css,iconOnly=false) {
     const source=byId(id);
     const ref=mount('nv-item-button',source,'osc-action '+css,{svgIcon,applyGeometry:true},
       ()=>({titleString:iconOnly?'':source.textContent.trim(),disabled:source.disabled}));
     const button=ref.location.nativeElement.querySelector('button');
     button.type='button';
     updates.push(()=>{
       const selected=source.classList.contains('active');
       ref.location.nativeElement.classList.toggle('current',selected);
       if(selected)button.setAttribute('aria-current','page');else button.removeAttribute('aria-current');
       button.setAttribute('aria-label',source.getAttribute('aria-label')||source.textContent.trim());
       button.title=source.title||button.getAttribute('aria-label');
     });
     ref.instance.clicked.subscribe(()=>source.click());
   }
   action('quickNavPower','heads_up_display','osc-nav');
   action('quickNavCore','view_grid','osc-nav');
   action('quickNavAddons','add_square','osc-nav');
   action('btnAccount','account_circle','osc-account');
   action('btnMin','minimize','osc-window',true);
   action('btnClose','close','osc-window osc-close',true);
   action('quickOpenOverlay','open_in_new','osc-open');
   const toggle=byId('quickPowerToggle');
   const sw=mount('mat-slide-toggle',toggle,'osc-toggle',{},()=>({
      checked:toggle.getAttribute('aria-pressed')==='true',disabled:toggle.disabled,
      'aria-label':toggle.textContent.trim()
   }));
   const input=sw.location.nativeElement.querySelector('input');
   input.setAttribute('aria-describedby','quickPowerState');
   updates.push(()=>input.setAttribute('aria-label',toggle.textContent.trim()));
   sw.instance.change.subscribe(()=>{
      if(!toggle.disabled)toggle.click();
      sw.instance.checked=toggle.getAttribute('aria-pressed')==='true';
      sw.changeDetectorRef.detectChanges();
   });
   for(const id of ['launcherLanguage','overlayUi']){
     const select=byId(id);
     const ref=mount('nv-dropdown',select,'osc-select '+id,{maxHeight:300},
       ()=>({input:Array.from(select.options,o=>o.textContent),selection:select.selectedIndex,disabled:select.disabled}));
     const button=ref.location.nativeElement.querySelector('button');
     updates.push(()=>button.setAttribute('aria-label',select.getAttribute('aria-label')||byId('pickerTitle').textContent));
     ref.instance.selectionChanged.subscribe(i=>{
       if(select.disabled||!select.options[i])return;
       select.selectedIndex=i;
       select.dispatchEvent(new Event('change',{bubbles:true}));
     });
   }
   for(const [i,el] of [...document.querySelectorAll('.wordmark>svg,.control-row>svg,.launcher-empty>svg')].entries()){
     mount('mat-icon',el,'osc-symbol',{svgIcon:['nvidia_symbol','power','desktop_windows','analytics','add_square'][i]});
   }
   const moduleIcons=['storage','heads_up_display','app','videocam','gpu','keyboard','devices','link','photo_camera','movie','settings'];
   document.querySelectorAll('.quick-module-icon').forEach((el,i)=>mount('mat-icon',el,'osc-module',{svgIcon:moduleIcons[i]}));
   const refresh=()=>updates.forEach(fn=>fn());
   refresh();
   const observer=new MutationObserver(refresh);
   for(const id of ['quickNavPower','quickNavCore','quickNavAddons','btnAccount','btnMin','btnClose',
     'quickOpenOverlay','quickPowerToggle','launcherLanguage','overlayUi','quickPowerState','pickerTitle']){
     observer.observe(byId(id),{attributes:true,childList:true,subtree:true,characterData:true});
   }
   ready();
  }
 }
 LauncherModule.ɵfac=()=>new LauncherModule();
 LauncherModule.ɵmod=ng.$C({type:LauncherModule});
 LauncherModule.ɵinj=ng.G2t({imports:[req(94485).q1,browser.Bb,animations,req(96542).h.forRoot(),icons.m_,slide.jm,req(44296).bB,req(44186).uc,req(47973).wG,req(3457).w2,req(28139).Cc],
 providers:[
  // Desktop keyboard and mouse use Material's own menu focus, not gamepad navigation.
  {provide:req(94222).E,useValue:{enabled:false}},
  {provide:req(42884).O,useValue:null},
  {provide:req(68868).p,useValue:{lastFocusOrigin:'keyboard'}},
  {provide:nv.Rvq,useValue:{isTVMode:()=>false,enlargeIGOTextFont:()=>false,isNvApp:()=>true}},
  {provide:nv.o_p,useValue:{disableEscapeEvent:()=>{}}}
 ]});
 return browser.sG().bootstrapModule(LauncherModule).catch(e=>console.error(e.stack||e));
};
