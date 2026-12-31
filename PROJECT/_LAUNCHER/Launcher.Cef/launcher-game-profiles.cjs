'use strict';

// Launcher-native program page; NEXT Overlay's main -> running -> detail flow.
// The Launcher Angular bundle provides Material controls and theme tokens.
// No parallel registry layer, polling, capture changes or externally hosted UI.
function mountGameProfiles({app,ng,req,icons,t,prefModel,adapt,nativeTheme,base,createClient}){
  const client=createClient((...args)=>fetch(...args));
  const scope=base.getAttributeNames().find(x=>x.startsWith('_ngcontent'));
  const local=k=>'nextLauncherGpu.'+k;
  function node(parent,cls='',tag='div'){
    const el=document.createElement(tag);if(scope)el.setAttribute(scope,'');
    el.className=cls;parent.append(el);return el;
  }
  const grid=node(base,'apps-grid');grid.dataset.nextGameProfile='true';
  // Original nv-app-program-settings / nv-app-program-profiles layout & responsive grid.
  // The real launcher WWW styles are installed by the existing package.
  const left=node(grid,'apps-list');const leftPanel=node(left,'appList-container');
  leftPanel.style.cssText='flex:1;min-width:0;overflow:hidden';left.style.borderRight='1px solid var(--primary-contrast-80)';
  const filter=node(leftPanel,'apps-filter');
  const count=node(filter,'font-sub1');
  const toolbar=node(filter,'program-update-controls');
  toolbar.style.cssText='display:flex;align-items:center;flex-wrap:wrap;gap:4px;justify-content:flex-end';
  filter.style.cssText='height:auto;min-height:56px;gap:6px;flex-wrap:wrap;flex-shrink:0';count.style.whiteSpace='nowrap';
  const list=node(leftPanel,'program-container program-rows');list.dataset.nextGpList='true';
  list.style.cssText='flex:1;min-height:0;min-width:0;overflow-y:auto;overflow-x:hidden';
  const nativeHost=node(list,'','next-native-program-rows');nativeHost.style.cssText='display:flex;flex-direction:column;min-height:0;width:100%';
  const empty=node(list,'font-body2 no-apps-text');empty.style.cssText='padding:16px 8px';
  const box=node(grid,'app-settings');
  box.style.cssText='min-width:0;min-height:0;grid-template-rows:52px minmax(0,1fr) auto;overflow:hidden;row-gap:0';box.dataset.nextGpPane='true';
  const header=node(box,'app-preview geometry-top-rounded-lg');
  header.style.cssText='min-width:0;min-height:0;height:52px;box-sizing:border-box;display:flex;align-items:center;justify-content:space-between;gap:8px;overflow:hidden;margin-right:calc(var(--rwd-container-side-spacing) + var(--scrollbar-width,0px));padding:0 12px 0 0;box-shadow:none';
  const headLeft=node(header,'program-title geometry-top-rounded-lg');headLeft.style.cssText='display:flex;align-items:center;min-width:0;flex:1;height:100%;gap:0;overflow:hidden';
  const identity=node(headLeft,'program-icon');identity.style.cssText='display:flex;align-items:center';
  const detailIcon=node(identity,'program-icon-container');detailIcon.style.cssText='width:32px;height:32px;display:grid;place-items:center;flex-shrink:0;margin:10px 16px';
  const identityText=node(headLeft,'program-path');identityText.style.cssText='min-width:0;display:flex;flex-direction:column';
  const selectedName=node(identityText,'font-sub1');
  const rightActions=node(headLeft,'program-text');rightActions.style.cssText='display:flex;align-items:center;height:100%;flex:none;padding:0 0 0 12px;background:transparent';headLeft.insertBefore(rightActions,identity);
  const scroll=node(box,'settings-scroll-container');scroll.style.cssText='grid-row:2;min-height:0;overflow-y:auto;overflow-x:hidden;padding:0 var(--rwd-container-side-spacing) 0 0;margin:0;scrollbar-gutter:stable';
  const section=node(scroll,'app-settings-list');section.style.cssText='display:flex;flex-direction:column;min-width:0;gap:0;margin:0;padding:0';
  const panelTitle=node(section,'settings-list-header');panelTitle.style.cssText='background:var(--primary-850);min-height:48px;display:flex;align-items:center;justify-content:space-between;gap:16px;margin:0;padding:8px 16px;box-sizing:border-box;border-top:1px solid var(--primary-contrast-80);border-bottom:1px solid var(--primary-contrast-80)';
  const heading=node(panelTitle,'font-sub1');
  const current=node(panelTitle,'font-body2 font-color-secondary');current.style.cssText='min-width:0;text-align:end;overflow-wrap:anywhere';
  const detail=node(section,'preference-base-section');detail.dataset.nextGpDetail='true';
  detail.style.cssText='display:none;flex-direction:column;gap:0;width:100%;min-width:0;padding:0;box-sizing:border-box';
  const rowStyle='display:grid;grid-template-columns:minmax(0,32%) minmax(0,1fr);align-items:center;min-height:64px;gap:16px;box-sizing:border-box;padding:10px 16px;border-bottom:1px solid var(--primary-contrast-80);';const nameLabel=node(detail,'font-body2','label');nameLabel.style.cssText=rowStyle;
  const nameHost=node(nameLabel,'','next-native-profile-name');
  class ProfileNameField{}
  ProfileNameField['\u0275fac']=()=>new ProfileNameField();
  ProfileNameField['\u0275cmp']=ng.VBU({type:ProfileNameField,selectors:[['next-native-profile-name']],dependencies:[req(50599).fg],decls:1,vars:0,
    consts:[['matInput','','type','text','autocomplete','off',1,'couponcode-input','font-body2','geometry-rounded-md']],template(f){if(f&1)ng.nrm(0,'input',0)}});
  app.bootstrap(ProfileNameField,nameHost);
  const nameInput=nameHost.querySelector('input');nameInput.maxLength=128;

  nameHost.style.cssText='display:block;min-width:0;width:100%;max-width:560px';nameInput.style.cssText='display:block;box-sizing:border-box;margin:0;width:100%;height:40px;padding:8px 12px;background:var(--primary-800);border:var(--input-border);border-bottom:var(--input-border-bottom-width) solid var(--input-border-bottom-color);color:inherit;font:inherit;border-radius:4px';
  const nameCaption=node(nameLabel,'font-body2','span');nameLabel.insertBefore(nameCaption,nameHost);
  const pathLabel=node(detail,'font-body2');pathLabel.style.cssText=rowStyle;const path=node(pathLabel,'font-body2 font-color-secondary');path.style.cssText='overflow-wrap:anywhere;min-width:0;margin:0;user-select:text';
  const pathCaption=node(pathLabel,'font-body2','span');pathLabel.insertBefore(pathCaption,path);
  const gpuHost=node(detail,'preference-base-section');gpuHost.style.cssText='min-width:0;width:100%;padding:0;margin:0';
  const readonlyNotice=node(detail,'font-body2 font-color-secondary');readonlyNotice.style.cssText='padding:12px 16px;border-bottom:1px solid var(--primary-contrast-80)';
  // Native Graphics footer: an independent, always-bottom grid row.
  const footer=node(box,'geometry-bottom-rounded-lg');footer.dataset.nextGpFooter='true';
  footer.style.cssText='display:none;grid-row:3;grid-column:1;min-width:0;margin:0 calc(var(--rwd-container-side-spacing) + var(--scrollbar-width,0px)) 16px 0;flex-direction:column;background:var(--primary-850);border-top:1px solid var(--primary-contrast-80);z-index:2;box-shadow:none';
  const confirmBox=node(footer,'preference-base-section');confirmBox.style.cssText='display:none;flex-direction:column;gap:8px;padding:12px 16px';
  const confirmMessage=node(confirmBox,'font-body2');const confirmActions=node(confirmBox,'settings-list-header');confirmActions.style.cssText='display:flex;justify-content:flex-end;gap:8px;padding:0';
  const bottomLine=node(footer,'settings-list-header');bottomLine.style.cssText='display:flex;min-height:52px;box-sizing:border-box;align-items:center;justify-content:space-between;gap:8px;padding:8px 16px;flex-wrap:wrap;background:transparent;margin:0';
  const status=node(bottomLine,'font-body2 font-color-secondary');status.style.cssText='flex:1 1 180px;min-width:0;overflow-wrap:anywhere';status.setAttribute('role','status');status.setAttribute('aria-live','polite');
  const actions=node(bottomLine,'settings-list-header');actions.style.cssText='display:flex;justify-content:flex-end;align-items:center;gap:8px;flex-wrap:wrap;padding:0;margin:0 0 0 auto;min-width:0;background:transparent';

  let active=false,busy=false,loaded=false,epoch=0,state={profiles:[],adapters:[]},games=[],page='main',origin='main',draft=null,confirming=false,notice='',noticeDetail='';
  let gRef,nativeRowsRef,nativeRowsPromise,mainSelectionKey='',paintedRows=null,paintedIconKey=null,paintedIconData=null;const messages=[],listScroll={main:0,running:0};let detailIconRefs=[];

  function action(parent,key,fn,primary=false){
    const host=node(parent,'','next-profile-action');host.style.display='contents';
    class Action{constructor(){this.label=t(key);this.disabled=false}run(){if(!this.disabled)fn()}}
    Action.ɵfac=()=>new Action();
    Action.ɵcmp=ng.VBU({type:Action,selectors:[['next-profile-action']],dependencies:[req(47973).iV],decls:2,vars:2,
      consts:[primary?['mat-raised-button','','color','accent',1,'font-button2',3,'disabled','click']:['mat-button','',1,'font-button2',3,'disabled','click']],
      template(f,x){if(f&1){ng.j41(0,'button',0);ng.bIt('click',()=>x.run());ng.EFF(1);ng.k0s()}if(f&2){ng.Y8G('disabled',x.disabled);ng.R7$();ng.JRh(x.label)}}});
    const ref=app.bootstrap(Action,host);
    const button=host.querySelector('button');if(scope&&button)button.setAttribute(scope,'');if(primary)button.style.cssText='min-width:96px;height:36px;white-space:nowrap';
    const a={ref,host,key,setDisabled(v){v=!!v;if(ref.instance.disabled!==v){ref.instance.disabled=v;ref.changeDetectorRef.detectChanges()}},setKey(k){if(this.key!==k){this.key=k;this.localize()}},
      localize(){const label=t(this.key);if(ref.instance.label!==label){ref.instance.label=label;ref.changeDetectorRef.detectChanges()}}};
    messages.push(a);return a;
  }
  // Use the same Angular Material button and icon primitives as the original
  // nv-app-program-profiles toolbar; expose only controls the NEXT backend supports.
  function iconAction(parent,key,icon,fn){
    const host=node(parent,'','next-profile-icon-action');host.style.display='contents';
    class Action{constructor(){this.disabled=false}run(){if(!this.disabled)fn()}}
    Action['\u0275fac']=()=>new Action();
    Action['\u0275cmp']=ng.VBU({type:Action,selectors:[['next-profile-icon-action']],dependencies:[req(47973).iV,icons.An],decls:3,vars:1,
      consts:[['mat-button','',1,'font-body2',3,'disabled','click'],[1,'material-icons']],
      template(f,x){if(f&1){ng.j41(0,'button',0);ng.bIt('click',()=>x.run());ng.j41(1,'mat-icon',1);ng.EFF(2,icon);ng.k0s()()}if(f&2)ng.Y8G('disabled',x.disabled)}});
    const ref=app.bootstrap(Action,host),button=host.querySelector('button');button.style.cssText='min-width:28px;width:28px;height:28px;padding:0;display:flex;align-items:center;justify-content:center';
    const a={ref,host,key,setDisabled(v){v=!!v;if(ref.instance.disabled!==v){ref.instance.disabled=v;ref.changeDetectorRef.detectChanges()}},setKey(k){if(this.key!==k){this.key=k;this.localize()}},localize(){const label=t(this.key);if(button.getAttribute('aria-label')!==label){button.setAttribute('aria-label',label);button.title=label;ref.changeDetectorRef.detectChanges()}}};
    a.localize();messages.push(a);return a;
  }
  function select(parent,feature,label,onChange){
    const host=node(parent,'','next-profile-select');
    class Selector{constructor(){this.themeFeatureSection=prefModel(feature,label,[],true);
      this.translatedThemes=[{key:null,name:t(local('selectProgram'))}];this.selectedTheme=this.translatedThemes[0]}
      onThemeChange(e){if(!busy&&active&&e?.value){this.selectedTheme=e.value;onChange(e.value.key)}}}
    adapt(nativeTheme.ɵcmp,Selector,()=>true);
    const ref=app.bootstrap(Selector,host);
    host.style.cssText='display:grid;grid-template-columns:minmax(0,32%) minmax(0,1fr);align-items:center;min-height:64px;gap:16px;padding:10px 16px;box-sizing:border-box;min-width:0;border-bottom:1px solid var(--primary-contrast-80)';
    const pref=host.querySelector('.preference-base');if(pref){pref.style.margin='0';pref.style.minWidth='0';}
    let signature='';
    return {ref,host,set(options,value,disabled){
      const x=ref.instance,nextSignature=JSON.stringify(options.map(o=>[o.key,o.name]));
      // Do not destroy/recreate native MatOptions on every program click.
      // The selected value is the stable object already present in the menu.
      if(signature!==nextSignature){signature=nextSignature;x.translatedThemes=options;
        x.selectedTheme=options.find(o=>o.key===value)||options[0];ref.changeDetectorRef.detectChanges();}
      else {const selected=x.translatedThemes.find(o=>o.key===value)||x.translatedThemes[0];
        if(x.selectedTheme!==selected){x.selectedTheme=selected;ref.changeDetectorRef.detectChanges();}}
      if(host.inert!==!!disabled)host.inert=!!disabled;
      const selectEl=host.querySelector('mat-select');if(selectEl){selectEl.setAttribute('aria-label',t(label));selectEl.style.cssText='width:100%;max-width:560px;min-width:0;margin:0;flex-shrink:1';}
    }};

  }
  function showAction(a,v){a.host.hidden=!v;a.host.style.display=v?'contents':'none'}
  function setNotice(key='',detail=''){notice=key;noticeDetail=String(detail||'');status.textContent=notice?t(notice):'';status.title=noticeDetail;status.style.display=notice?'block':'none';footer.style.display=(notice||draft&&!draft.readOnly)?'flex':'none';}
  const keyOf=row=>client.pathKey(row?.exePath);
  const find=row=>state.profiles.find(p=>keyOf(p)===keyOf(row));
  const findGpu=id=>state.adapters.find(a=>client.pathKey(a.adapterId)===client.pathKey(id));
  const canSelect=id=>!id||!!findGpu(id);
  const gpuName=(id,kind)=>findGpu(id)?.name||t(local(kind==='powerSaving'?'powerSaving':kind==='highPerformance'?'highPerformance':id?'unavailable':'systemDefault'));
  const editable=()=>active&&loaded&&!busy&&draft&&!draft.readOnly;
  const validDraft=()=>editable()&&!!draft.name.trim()&&draft.name.trim().length<=128&&canSelect(draft.adapterId);
  const existingDraft=()=>draft?.source==='existing';
  const listKind=()=>page==='detail'?origin:page;
  const listScroller=()=>nativeHost.querySelector('.program-container.program-rows')||list;
  function setPage(next){
    const before=listKind();listScroll[before]=listScroller().scrollTop;
    page=next;confirming=false;paint();
    const after=listKind();listScroller().scrollTop=listScroll[after]||0;
    if(before!==after||next==='detail')scroll.scrollTop=0;
  }
  function makeDraft(p,source='existing'){
    const selected=p.selectedAdapterId||'';
    return {...p,name:String(p.name||p.exePath||'').slice(0,128),source,adapterId:findGpu(selected)?.adapterId||selected};
  }
  function restoreMain(preferred){
    const p=state.profiles.find(row=>keyOf(row)===(preferred?keyOf(preferred):mainSelectionKey))||state.profiles[0];
    draft=p?makeDraft(p):null;
    mainSelectionKey=p?keyOf(p):'';
    setNotice();setPage('main');origin='main';
  }
  function openDetail(row,source){
    const current=find(row),before=listKind();
    if(page==='main'&&draft?.source==='existing')mainSelectionKey=keyOf(draft);
    origin=before;draft=makeDraft(current||row,current?'existing':source);
    setNotice();if(current&&before==='main'){mainSelectionKey=keyOf(current);setPage('main');origin='main';}else setPage('detail');
  }
  function goBack(){
    if(!active||busy)return;
    if(page==='detail'&&origin==='running'){draft=null;setNotice();setPage('running');return}
    restoreMain();
  }
  function destroyIcons(refs){for(const r of refs)r.destroy();refs.length=0}
  function paintIcon(host,row,refs,size){
    host.replaceChildren();
    if(typeof row?.iconDataUri==='string'&&row.iconDataUri.length<=1024*1024&&/^data:image\/(?:png|jpeg);base64,[A-Za-z0-9+/=]+$/.test(row.iconDataUri)){
      const img=node(host,'program-icon','img');img.src=row.iconDataUri;img.alt='';
      img.style.cssText='width:'+size+'px;height:'+size+'px;object-fit:contain';
      img.addEventListener('error',()=>{img.remove()},{once:true});
    }else{
      const el=node(host,'material-icons program-icon','mat-icon');const ref=app.bootstrap(icons.An,el);ref.setInput('svgIcon','game_controller');refs.push(ref);
    }
  }
  // Reuse the actual compiled row subtemplate and const/style definitions
  // from the original Launcher nv-app-program-profiles component in chunk 600.
  // Bind it to NEXT data; never instantiate the vendor driver/scan services.
  async function loadNativeRows(){
    if(nativeRowsRef)return nativeRowsRef;
    if(!nativeRowsPromise)nativeRowsPromise=(async()=>{
      await req.e(600);
      const native=req(39600),ctor=native.NativeProgramProfiles,render=native.NativeProgramRows;
      if(!ctor||!render)throw Error('Original Launcher program row component unavailable');
      const cmp=ctor['\u0275cmp'];
      class Rows{
        constructor(){this.localGamesAndApps=[];this.highlightSelectedIndex=-1;this.opsSupported=false;this.ready=true}
        trackById(i,row){return row.id}
        selectProgram(i){if(!active||busy||!loaded)return;const row=this.localGamesAndApps[i]?.row;if(row)openDetail(row,(page==='detail'?origin:page)==='running'?'running':'existing')}
      }
      Rows['\u0275fac']=()=>new Rows();
      Rows['\u0275cmp']=ng.VBU({type:Rows,selectors:[['next-native-program-rows']],styles:cmp.styles,consts:cmp.consts,decls:1,vars:1,
        dependencies:[...cmp.directiveDefs().map(d=>d.type),...(cmp.pipeDefs?.()||[]).map(d=>d.type)],
        template(f,c){if(f&1)ng.DNE(0,render,3,2,'ng-container',16);if(f&2)ng.Y8G('ngIf',c.ready)}});
      nativeRowsRef=app.bootstrap(Rows,nativeHost);
      nativeHost.dataset.nativeLauncherRows='600:39600:nv-app-program-profiles';
      return nativeRowsRef;
    })().catch(e=>{nativeRowsPromise=null;throw e});
    return nativeRowsPromise;
  }
  function paintRows(){
    const listKind=page==='detail'?origin:page,rows=listKind==='running'?games:state.profiles;
    count.textContent=listKind==='running'?t(local('running')):rows.length+'/'+rows.length+' '+t('manage3dSettings.scan.gamesAndApps');
    empty.hidden=rows.length>0||busy;
    empty.textContent=t(local(loaded?(listKind==='running'?'noRunning':'noProfiles'):'unavailable'));
    if(!nativeRowsRef)return;
    const vm=nativeRowsRef.instance;
    const changed=paintedRows!==rows;
    if(changed){paintedRows=rows;
      vm.localGamesAndApps=rows.map(row=>({id:keyOf(row),displayName:row.name||row.exePath,isVisible:true,
        images:{GAME_ICON:typeof row.iconDataUri==='string'&&row.iconDataUri.length<=1024*1024&&/^data:image\/(?:png|jpeg);base64,[A-Za-z0-9+/=]+$/.test(row.iconDataUri)?row.iconDataUri:null},row}));}
    const selected=draft?rows.findIndex(row=>keyOf(row)===keyOf(draft)):-1;
    if(changed||vm.highlightSelectedIndex!==selected){vm.highlightSelectedIndex=selected;nativeRowsRef.changeDetectorRef.detectChanges();}

    for(const [i,button] of [...nativeHost.querySelectorAll('.program-list-button')].entries()){button.disabled=busy||!active||!loaded;button.setAttribute('aria-label',rows[i]?.name||rows[i]?.exePath||'');button.title=rows[i]?.exePath||''}
  }
  const back=iconAction(rightActions,local('back'),'arrow_back',goBack);

  const refresh=iconAction(toolbar,'common.refresh','refresh',()=>run(async()=>{if((page==='detail'?origin:page)==='running')await loadRunning();else await loadManager(draft)}));
  const add=iconAction(toolbar,'manage3dSettings.addProgram','add',()=>{if(draft?.source==='existing'&&listKind()==='main')mainSelectionKey=keyOf(draft);listScroll.running=0;draft=null;setPage('running');origin='main';run(()=>loadRunning())});
  const browse=iconAction(toolbar,local('browseFile'),'folder_open',()=>run(async()=>{const token=epoch,picked=await client.pick();if(!active||token!==epoch)return;if(picked)openDetail(picked,'browse');else setNotice(local('cancelled'))}));
  gRef=select(gpuHost,'gpu-preference',local('preference'),value=>{if(draft&&canSelect(value)){draft.adapterId=value;confirming=false;setNotice();paintDetail()}});
  const apply=action(actions,'common.apply',()=>applyChoice(false),true);
  const save=action(actions,local('save'),()=>run(async()=>{const token=epoch,p={...draft};await client.save(p,p.adapterId);if(!active||token!==epoch)return;await loadManager(p);if(!active||token!==epoch)return;setNotice(local('saved'))}));
  const reset=action(actions,'manage3dSettings.restoreProgram.buttonText',()=>applyChoice(true));
  const remove=action(actions,'common.remove',()=>{if(editable()&&existingDraft()){confirming=true;paintDetail()}});actions.append(apply.host);
  const confirm=action(confirmActions,'common.ok',()=>run(async()=>{
    const token=epoch,removed=draft;const result=await client.remove(removed);if(!active||token!==epoch)return;
    draft=null;await loadManager();if(!active||token!==epoch)return;restoreMain();setNotice(local(result.notificationPublished?'removed':'notifyFailed'));
  }));
  const cancel=action(confirmActions,'common.cancel',()=>{confirming=false;paintDetail()});
  nameInput.addEventListener('input',()=>{if(!busy&&draft&&!draft.readOnly){draft.name=nameInput.value;selectedName.textContent=draft.name;confirming=false;paintDetail(false)}});
  function paintDetail(syncInput=true){
    if(!draft)return;
    selectedName.textContent=draft.name||draft.exePath;
    current.textContent=t('manage3dSettings.current')+': '+gpuName(draft.currentAdapterId,draft.windowsPreferenceKind);
    nameCaption.textContent=t(local('profileName'));nameInput.setAttribute('aria-label',t(local('profileName')));nameInput.disabled=!editable();if(syncInput&&nameInput.value!==draft.name)nameInput.value=draft.name;
    pathCaption.textContent=t(local('path'));path.textContent=draft.exePath;
    const iconKey=keyOf(draft);if(iconKey!==paintedIconKey||draft.iconDataUri!==paintedIconData){paintedIconKey=iconKey;paintedIconData=draft.iconDataUri;destroyIcons(detailIconRefs);paintIcon(detailIcon,draft,detailIconRefs,32);}
    const options=[{key:'',name:t(local('systemDefault'))},...state.adapters.map((a,i)=>({key:a.adapterId,name:a.name+(state.adapters.filter(x=>x.name===a.name).length>1?' ('+(a.pciLocation?.split(',').slice(0,2).join(',')||String(i+1))+')':'')}))];
    if(!canSelect(draft.adapterId))options.push({key:draft.adapterId,name:gpuName(draft.adapterId,draft.windowsPreferenceKind)+' ('+t(local('unavailable'))+')'});
    gRef.set(options,draft.adapterId,!editable());
    readonlyNotice.textContent=draft.readOnly?t(local('storeReadOnly')):'';
    readonlyNotice.hidden=!draft.readOnly;
    apply.setKey(existingDraft()?'common.apply':'common.add');
    showAction(apply,!draft.readOnly);apply.setDisabled(!validDraft()||confirming);
    for(const a of [save,reset,remove])showAction(a,existingDraft()&&!draft.readOnly);
    save.setDisabled(!validDraft()||confirming);reset.setDisabled(!editable()||!draft.name.trim()||confirming);remove.setDisabled(!editable()||confirming);
    confirmBox.style.display=confirming?'flex':'none';confirmMessage.textContent=t(local('confirmRemove'));
    confirm.setDisabled(!editable()||!confirming);cancel.setDisabled(busy);
  }
  function paint(){
    grid.dataset.nextGpPage=page;
    const listKind=page==='detail'?origin:page;heading.textContent=t('manage3dSettings.programSettings');
    showAction(back,page==='running'||page==='detail'&&(origin==='running'||draft?.source!=='existing'));showAction(refresh,true);showAction(add,listKind==='main');showAction(browse,listKind==='running');
    back.setDisabled(busy);refresh.setDisabled(busy||!active);add.setDisabled(!active||busy||!loaded);browse.setDisabled(!active||busy||!loaded);
    list.style.display='flex';detail.style.display=draft?'flex':'none';actions.style.display=draft&&!draft.readOnly?'flex':'none';footer.style.display=(notice||draft&&!draft.readOnly)?'flex':'none';if(!draft)confirmBox.style.display='none';paintRows();
    identity.hidden=!draft;if(draft)paintDetail();else {selectedName.textContent=t(local('selectProgram'));current.textContent='';}
    base.setAttribute('aria-busy',String(busy));setNotice(notice,noticeDetail);
  }
  let pendingHomeProfile=null;
  function openProfile(row){if(!row||typeof row.exePath!=="string")return;pendingHomeProfile={exePath:row.exePath,name:row.displayName||row.name};if(active&&loaded&&!busy){const request=pendingHomeProfile;pendingHomeProfile=null;openDetail(request,"browse")}}
  async function loadManager(preferred){
    const token=epoch;loaded=false;const result=await client.manager();if(!active||token!==epoch)return;
    state=result;loaded=true;
    if(pendingHomeProfile){const request=pendingHomeProfile;pendingHomeProfile=null;openDetail(request,"browse");return}
    if(preferred){const p=find(preferred);draft=p?makeDraft(p):null;if(p&&listKind()==='main')mainSelectionKey=keyOf(p);}
    if(!draft&&page==='main'&&state.profiles.length){const first=state.profiles.find(p=>keyOf(p)===mainSelectionKey)||state.profiles[0];draft=makeDraft(first);mainSelectionKey=keyOf(first);}if(!state.profiles.length&&page==='main')setNotice(local('noProfiles'));
  }
  async function loadRunning(){const token=epoch,result=await client.running();if(!active||token!==epoch)return;games=result;if(!games.length)setNotice(local('noRunning'))}
  async function applyChoice(resetDefault){
    if(!draft||!editable()||(!resetDefault&&!validDraft()))return;
    const token=epoch,p={...draft},source=p.source,adapter=resetDefault?'':p.adapterId;
    return run(async()=>{
      let added=false;
      try{
        if(source==='running'){await client.addRunning(p);added=true}
        else if(source==='browse')await client.checkNew(p);
        if(!active||token!==epoch)return;
        const result=await client.apply(p,adapter);
        if(!active||token!==epoch)return;
        await loadManager(p);if(!active||token!==epoch)return;
        if(source!=='existing'){restoreMain(p)}
        setNotice(local(result.notificationPublished?(resetDefault?'reset':'restart'):'notifyFailed'));
      }catch(e){
        if(!active||token!==epoch)return;
        try{await loadManager(p)}catch{}if(!active||token!==epoch)return;
        setNotice(added||e.profileSaved?local('partial'):local('failed'),e.message);
      }
    });
  }
  async function run(task){
    if(!active||busy)return;
    const token=epoch;busy=true;confirming=false;setNotice(local('loading'));paint();
    try{await task();if(active&&token===epoch&&notice===local('loading'))setNotice()}
    catch(e){if(active&&token===epoch)setNotice(local(e.name==='AbortError'?'timeout':'failed'),e.message)}
    finally{if(token===epoch){busy=false;if(active)paint()}}
  }
  function setActive(value){
    if(value===active)return;
    active=value;epoch++;busy=false;confirming=false;
    if(!active){pendingHomeProfile=null;client.cancel();draft=null;page='main';loaded=false;return}
    draft=null;page='main';origin='main';mainSelectionKey='';scroll.scrollTop=0;listScroll.main=0;listScroll.running=0;games=[];loaded=false;paint();run(()=>Promise.all([loadNativeRows(),loadManager()]));
  }
  function localeChanged(){for(const a of messages)a.localize();paint()}
  paint();return {setActive,localeChanged,openProfile};
}
module.exports=mountGameProfiles;
