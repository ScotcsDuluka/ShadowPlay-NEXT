'use strict';

// Mount into the original nv-app program-settings layout. The NativeTheme
// component is the shipped WWW preference-base + Material select template;
// the view model here binds GPU choices instead of theme choices.
function mountGameProfiles({app,ng,req,icons,t,prefModel,adapt,nativeTheme,base,createClient}){
  const client=createClient((...args)=>fetch(...args));
  const scope=base.getAttributeNames().find(x=>x.startsWith('_ngcontent'));
  const local=k=>'nextLauncherGpu.'+k;
  function node(parent,cls='',tag='div'){
    const el=document.createElement(tag);
    if(scope)el.setAttribute(scope,'');
    el.className=cls;parent.append(el);return el;
  }
  const grid=node(base,'apps-grid'),left=node(grid,'apps-list');
  const list=node(left,'appList-container'),filter=node(list,'apps-filter');
  const count=node(filter,'font-sub1'),controls=node(filter,'program-update-controls');
  const programs=node(list,'program-container program-rows');
  const right=node(grid,'app-settings'),header=node(right,'app-preview geometry-top-rounded-lg');
  const title=node(header,'settings-list-header font-sub1');
  const content=node(right,'settings-scroll-container'),preferences=node(content,'app-settings-list');
  const editor=node(preferences,'settings-list-header');
  const selectedName=node(editor,'font-sub1');
  const path=node(preferences,'font-body2 font-color-secondary');path.style.cssText='overflow-wrap:anywhere;padding:0 16px';
  const gpuHost=node(preferences,'preference-base-section');gpuHost.style.padding='0 16px';
  const current=node(preferences,'font-body2 font-color-secondary');current.style.padding='0 16px';
  const actions=node(preferences,'settings-list-header');
  actions.style.cssText='justify-content:flex-start;gap:8px;flex-wrap:wrap';
  const removeNotice=node(preferences,'font-body2');removeNotice.style.padding='0 16px';removeNotice.hidden=true;
  const status=node(preferences,'font-body2 font-color-secondary');status.style.padding='8px 16px';status.setAttribute('role','status');status.setAttribute('aria-live','polite');
  const runningHost=node(preferences,'preference-base-section');runningHost.style.padding='0 16px';
  const runningActions=node(preferences,'settings-list-header');runningActions.style.justifyContent='flex-start';
  let active=false, busy=false, loaded=false, state={profiles:[],adapters:[]},games=[];
  let selectedKey='',adapterId='',runningKey='',confirming=false,notice='',noticeDetail='';
  let gRef,rRef;
  const messages=[];
  function action(parent,key,fn){
    const host=node(parent,'','next-profile-action');host.style.display='contents';
    class Action{constructor(){this.label=t(key);this.disabled=false}run(){if(!this.disabled)fn()}}
    Action.ɵfac=()=>new Action();
    Action.ɵcmp=ng.VBU({type:Action,selectors:[['next-profile-action']],dependencies:[req(47973).iV],decls:2,vars:2,
      consts:[['mat-button','',1,'font-button2',3,'disabled','click']],
      template(f,x){if(f&1){ng.j41(0,'button',0);ng.bIt('click',()=>x.run());ng.EFF(1);ng.k0s()}if(f&2){ng.Y8G('disabled',x.disabled);ng.R7$();ng.JRh(x.label)}}});
    const ref=app.bootstrap(Action,host);
    const button=host.querySelector('button');if(scope&&button)button.setAttribute(scope,'');
    const a={ref,host,key,setDisabled(v){ref.instance.disabled=!!v;ref.changeDetectorRef.detectChanges()},setKey(k){this.key=k;this.localize()},
      localize(){ref.instance.label=t(this.key);ref.changeDetectorRef.detectChanges()}};
    messages.push(a);return a;
  }
  function select(parent,feature,label,onChange){
    const host=node(parent,'','next-profile-select');
    class Selector{constructor(){this.themeFeatureSection=prefModel(feature,label,[],true);
      this.translatedThemes=[{key:null,name:t(local('selectProgram'))}];this.selectedTheme=this.translatedThemes[0]}
      onThemeChange(e){if(!busy&&active&&e?.value){this.selectedTheme=e.value;onChange(e.value.key)}}}
    adapt(nativeTheme.ɵcmp,Selector,()=>true);
    const ref=app.bootstrap(Selector,host);
    return {ref,host,set(options,value,disabled){const x=ref.instance;
      x.translatedThemes=options;
      x.selectedTheme=options.find(o=>o.key===value)||options[0];ref.changeDetectorRef.detectChanges();
      host.inert=!!disabled;const selectEl=host.querySelector('mat-select');selectEl?.setAttribute('aria-label',t(label));
    }};
  }
  const chosen=()=>state.profiles.find(p=>client.pathKey(p.exePath)===selectedKey);
  const validAdapter=()=>!adapterId||state.adapters.some(a=>a.adapterId===adapterId);
  const findAdapter=id=>state.adapters.find(a=>client.pathKey(a.adapterId)===client.pathKey(id));
  function selectProfile(k){
    if(busy)return;selectedKey=k;const p=chosen();
    adapterId=findAdapter(p?.selectedAdapterId)?.adapterId||p?.selectedAdapterId||'';
    confirming=false;setNotice('');paintSelection();paintRows();
  }
  const refresh=action(controls,'common.refresh',()=>run(()=>reload(true)));
  const browse=action(controls,'manage3dSettings.addProgram',()=>run(async()=>{
    const picked=await client.pick();if(!picked)return;
    const existing=state.profiles.find(p=>client.pathKey(p.exePath)===client.pathKey(picked.exePath));
    if(!existing)await client.save(picked,'');
    selectedKey=client.pathKey(picked.exePath);await reload(true);setNotice('common.ok');
  }));
  gRef=select(gpuHost,'gpu-preference',local('preference'),value=>{adapterId=value;confirming=false;paintSelection()});
  const apply=action(actions,'common.apply',()=>applyChoice(false));
  const reset=action(actions,'manage3dSettings.restoreProgram.buttonText',()=>applyChoice(true));
  const remove=action(actions,'common.remove',()=>{
    if(!chosen())return;confirming=true;paintSelection();
  });
  const yes=action(actions,'common.ok',()=>run(async()=>{
    const p=chosen();if(!p||!confirming)return;
    confirming=false;
    const result=await client.remove(p);
    selectedKey='';await reload(false);
    setNotice(result.notificationPublished?'common.ok':local('notifyFailed'));
  }));
  const cancel=action(actions,'common.cancel',()=>{confirming=false;paintSelection()});
  rRef=select(runningHost,'gpu-running',local('running'),value=>{runningKey=value;paintSelection()});
  const addRunning=action(runningActions,'common.add',()=>run(async()=>{
    const game=games.find(g=>client.pathKey(g.exePath)===runningKey);
    if(!game)return;
    // A legacy Windows-only entry is already in the list. Don't overwrite it.
    if(!state.profiles.some(p=>client.pathKey(p.exePath)===runningKey))await client.addRunning(game);
    selectedKey=runningKey;await reload(true);setNotice('common.ok');
  }));
  const refreshRunning=action(runningActions,'common.refresh',()=>run(async()=>{await loadRunning();setNotice('')}));
  function setNotice(key='',detail=''){
    notice=key;noticeDetail=String(detail||'');
    status.textContent=notice?t(notice):'';status.title=noticeDetail;
  }
  function applyChoice(resetToDefault){
    return run(async()=>{
      const profile=chosen();if(!profile||(!resetToDefault&&!validAdapter()))return;
      confirming=false;
      try{
        const result=await client.apply(profile,resetToDefault?'':adapterId);
        await reload(false);
        setNotice(result.notificationPublished?local('restart'):local('notifyFailed'));
      }catch(e){
        // Save and Windows preference are separate backend steps. Reload actual
        // state even on a partial failure; never display "Applied" optimistically.
        try{await reload(false)}catch{}
        setNotice(e.profileSaved?local('partial'):'common.somethingWentWrong',e.message);
      }
    });
  }
  let iconRefs=[];
  function paintRows(){
    for(const ref of iconRefs)ref.destroy();iconRefs=[];
    programs.replaceChildren();
    count.textContent=state.profiles.length+' '+t('manage3dSettings.scan.gamesAndApps');
    if(!state.profiles.length){
      if(!busy)node(programs,'font-body2 no-apps-text').textContent=t(loaded?'manage3dSettings.scan.noProgramsFound':'common.notAvailable');
      return;
    }
    for(const p of state.profiles){
      const key=client.pathKey(p.exePath);
      const row=node(programs,'font-body2 program-list-button geometry-rounded-none-imp mat-button mat-mdc-button mat-button-base','button');
      row.type='button';row.disabled=busy;row.setAttribute('aria-pressed',String(key===selectedKey));row.title=p.exePath;
      row.classList.toggle('selected-program',key===selectedKey);
      if(key===selectedKey)row.style.backgroundColor='var(--primary-850)';
      const txt=node(row,'program-text'),ic=node(txt,'program-icon-container');
      if(typeof p.iconDataUri==='string'&&/^data:image\/(?:png|jpeg);base64,[A-Za-z0-9+/=]+$/.test(p.iconDataUri)){
        const img=node(ic,'material-icons program-icon','img');img.src=p.iconDataUri;img.alt='';
        img.addEventListener('error',()=>img.remove(),{once:true});
      }else{
        const el=node(ic,'material-icons program-icon','mat-icon');const ref=app.bootstrap(icons.An,el);ref.setInput('svgIcon','game_controller');iconRefs.push(ref);
      }
      node(txt,'program-name','span').textContent=p.name||p.exePath;
      row.addEventListener('click',()=>selectProfile(key));
    }
  }
  function paintSelection(){
    const p=chosen(), blocked=busy||!active, unavailable=blocked||!loaded;
    title.textContent=t('manage3dSettings.programSettings');
    selectedName.textContent=p?.name||t(local('selectProgram'));path.textContent=p?.exePath||'';
    const options=[{key:'',name:t('common.default')},...state.adapters.map(a=>({key:a.adapterId,name:a.name}))];
    if(adapterId&&!validAdapter())options.push({key:adapterId,name:t('common.notAvailable')+' ('+adapterId+')'});
    gRef.set(options,adapterId,unavailable||!p);
    const cur=findAdapter(p?.currentAdapterId);
    current.textContent=p?t('manage3dSettings.current')+': '+(cur?.name||t(p.hasWindowsPreference?'common.custom':'common.default')):'';
    apply.setDisabled(unavailable||!p||!validAdapter());reset.setDisabled(unavailable||!p);
    remove.setDisabled(unavailable||!p);removeNotice.hidden=!confirming;
    removeNotice.textContent=confirming?t(local('confirmRemove')):'';
    yes.host.hidden=!confirming;cancel.host.hidden=!confirming;
    // display:contents overrides the browser's ordinary [hidden] stylesheet.
    yes.host.style.display=confirming?'contents':'none';cancel.host.style.display=confirming?'contents':'none';
    yes.setDisabled(unavailable||!p||!confirming);cancel.setDisabled(blocked);
    const runningOptions=[{key:'',name:t(games.length?local('selectProgram'):'manage3dSettings.scan.noProgramsFound')},
      ...games.map(g=>({key:client.pathKey(g.exePath),name:g.name||g.exePath}))];
    rRef.set(runningOptions,runningKey,unavailable);
    addRunning.setDisabled(unavailable||!runningKey);refreshRunning.setDisabled(unavailable);
    browse.setDisabled(unavailable);refresh.setDisabled(blocked);base.setAttribute('aria-busy',String(busy));
  }
  async function loadRunning(){
    games=await client.running();if(!games.some(g=>client.pathKey(g.exePath)===runningKey))runningKey='';
  }
  async function reload(includeRunning){
    loaded=false;const next=await client.manager();state=next;loaded=true;
    if(!chosen())selectedKey=state.profiles.length?client.pathKey(state.profiles[0].exePath):'';
    const p=chosen();adapterId=findAdapter(p?.selectedAdapterId)?.adapterId||p?.selectedAdapterId||'';
    confirming=false;
    if(includeRunning){try{await loadRunning()}catch(e){games=[];runningKey='';setNotice('common.somethingWentWrong',e.message)}}
  }
  async function run(task){
    if(busy||!active)return;
    busy=true;setNotice(local('loading'));paintSelection();paintRows();
    try{await task();if(notice===local('loading'))setNotice('')}
    catch(e){setNotice('common.somethingWentWrong',e.message)}
    finally{busy=false;paintSelection();paintRows()}
  }
  function setActive(value){
    const entering=value&&!active;active=value;
    paintSelection();
    if(entering)run(()=>reload(true));
  }
  function localeChanged(){for(const a of messages)a.localize();paintSelection();paintRows();setNotice(notice,noticeDetail)}
  paintSelection();paintRows();
  return {setActive,localeChanged};
}
module.exports=mountGameProfiles;
