'use strict';
const {test}=require('node:test');
const assert=require('node:assert/strict');
const fs=require('node:fs');
const path=require('node:path');
const vm=require('node:vm');
const methods=require('../Base/Overlay-Base/Game Profiles/game-profile-state.cjs');
const dictionary=require('../Base/Overlay-Base/Game Profiles/game-profile-locales.cjs');
const pageSource=fs.readFileSync(path.join(__dirname,'../Base/Overlay-Base/Game Profiles/native-game-profiles-page.cjs'),'utf8');
const manifest=require('../Module/NativeUI/native-overlay-edits.json');
const source=fs.readFileSync(path.join(__dirname,'../../../Frontend/osc',manifest.vendorFile),'utf8');
const oldPath='C:\\Games\\OldGame.exe';
const newPath='C:\\Games\\NewGame.exe';
const otherPath='C:\\Games\\OtherGame.exe';
const manager={profiles:[{name:'Old Game',exePath:oldPath,selectedAdapterId:'GPU1',status:'RuntimeVerified',statusMessage:'Verified'}],adapters:[{name:'Same GPU',adapterId:'GPU1',pciLocation:'1'},{name:'Same GPU',adapterId:'GPU2',pciLocation:'2'}]};
function copy(data){return JSON.parse(JSON.stringify(data))}
function mock(handler){
    const calls=[];
    const context={AbortController,setTimeout,clearTimeout,Set,window:{fetch:async(url,options)=>{
        const route=url.replace('/Duluka/v1/gpu/','');
        calls.push({route,method:options.method,headers:copy(options.headers),body:options.body===undefined?undefined:JSON.parse(options.body)});
        const result=await handler(route,options);
        const status=result?.statusCode||200;
        return {ok:status>=200&&status<300,status,json:async()=>copy(result?.body??result)};
    }}};
    const Page=vm.runInNewContext('(class Page {'+methods+'})',context);
    const page=new Page();
    let init;
    const refresh=page.refreshProfiles.bind(page);
    page.refreshProfiles=()=>init=refresh();
    page.initProfiles();
    return {page,calls,init};
}
function routes(calls){return calls.map(c=>c.method+' '+c.route)}
test('route is native Angular component; static vendor controls remain intact',()=>{
    const edits=manifest.edits.filter(edit=>/Game Profiles/.test(edit.label));
    assert.equal(edits.length,10);const hit=edits.find(e=>e.label==="native Game Profiles app bar hit-test above scrolling rows");assert.ok(hit.replacement.includes(":has(igo-next-game-profiles)>nv-app-bar"));assert.ok(hit.replacement.includes("isolation:isolate;z-index:0"));
    let output=source;
    for(const e of manifest.edits)output=output.replace(e.anchor,()=>e.replacement);
    assert.match(output,/path:"game-profiles",component:NextGameProfilesPage,data:\{level:1,gpPage:"main"\}/);
    assert.match(output,/selectors:\[\["igo-next-game-profiles"\]\]/);
    const page=edits.find(e=>e.label==='owned native Game Profiles child page').replacement;
    for(const key of ['nv-item-button','nv-input','nv-divider','mat-raised-button','mat-button','nvcamera.Profiles','nextGameProfiles.preference','nextGameProfiles.profileName','nextGameProfiles.path','nvcamera.Details'])assert.ok(page.includes(key),key);
    assert.doesNotMatch(page,/MutationObserver|setInterval|window\.angular/);
    assert.doesNotThrow(()=>new vm.Script(output));
});
test('initial route fetches manager once; no process scan or Windows preference mutation',async()=>{
    const {page,calls,init}=mock(route=>{assert.equal(route,'manager');return manager});
    await init;
    assert.deepEqual(routes(calls),['GET manager']);
    assert.equal(page.loaded,true);
    assert.equal(page.name,'Old Game');
    assert.equal(page.adapterIndex,1);
    assert.deepEqual([...page.adapterLabels],['nextGameProfiles.systemDefault','Same GPU (1)','Same GPU (2)','nextGameProfiles.powerSaving','nextGameProfiles.highPerformance']);
    assert.equal(page.profileMessage,'nextGameProfiles.runtimeVerified');
    assert.equal(page.profileDetail,'Verified');
    assert.equal(calls[0].headers['X-NEXT-Game-Profile'],'1');
    page.stopProfiles();
});
test('cancel picker has no write; select executable then save profile, without apply',async()=>{
    let picked=false;
    const {page,calls,init}=mock((route,options)=>{
        if(route==='manager')return manager;
        if(route==='file-picker/executable')return picked?{cancelled:false,exePath:newPath}:{cancelled:true};
        if(route==='profiles/save')return {saved:true};
        throw Error(route);
    });
    await init;await page.browse();
    assert.equal(page.exePath,oldPath);
    assert.deepEqual(routes(calls),['GET manager','GET file-picker/executable']);
    picked=true;await page.browse();assert.equal(page.exePath,newPath);assert.equal(page.name,'NewGame');
    page.selectAdapter(2);await page.save();
    assert.deepEqual(routes(calls),['GET manager','GET file-picker/executable','GET file-picker/executable','POST profiles/save','GET manager']);
    assert.deepEqual(calls[3].body,{exePath:newPath,name:'NewGame',selectedAdapterId:'GPU2'});
    assert.equal(calls[3].headers['Content-Type'],'application/json');
    page.stopProfiles();
});
test('running games list is user-requested and addition only persists selected real candidate',async()=>{
    const {page,calls,init}=mock(route=>{
        if(route==='manager')return manager;
        if(route==='running-games')return {games:[{name:'Other',exePath:otherPath}]};
        if(route==='running-profile-paths')return {paths:[]};
        if(route==='profiles/add')return {added:true};
        throw Error(route);
    });
    await init;await page.refreshRunningGames();page.selectGame(1);await page.addRunningGame();
    assert.deepEqual(routes(calls),['GET manager','GET running-games','GET running-profile-paths','POST profiles/add','GET manager']);
    assert.deepEqual(calls[3].body,{exePath:otherPath});
    page.stopProfiles();
});
test('GPU Apply saves first, applies explicitly, and reports verification message',async()=>{
    const {page,calls,init}=mock(route=>{
        if(route==='manager')return manager;
        if(route==='profiles/save')return {saved:true};
        if(route==='preference/apply')return {applied:true,message:'Windows GPU preference applied and verified.',preferenceEventPublished:true};
        throw Error(route);
    });
    await init;page.selectAdapter(2);await page.apply();
    assert.deepEqual(routes(calls),['GET manager','POST profiles/save','POST preference/apply','GET manager']);
    assert.deepEqual(calls[2].body,{exePath:oldPath,selectedAdapterId:'GPU2'});
    assert.equal(page.statusText,'nextGameProfiles.applied');
    assert.match(page.statusDetail,/applied and verified/);
    page.stopProfiles();
});
test('preference failure never claims success, preserves selected draft and server error',async()=>{
    const {page,calls,init}=mock(route=>{
        if(route==='manager')return manager;
        if(route==='profiles/save')return {saved:true};
        if(route==='preference/apply')return {statusCode:409,body:{error:'GPU not available.'}};
        throw Error(route);
    });
    await init;page.selectAdapter(2);await page.apply();
    assert.deepEqual(routes(calls),['GET manager','POST profiles/save','POST preference/apply']);
    assert.equal(page.statusText,'nextGameProfiles.partial');
    assert.equal(page.statusDetail,'GPU not available.');
    assert.equal(page.selectedAdapterId,'GPU2');
    assert.equal(page.busy,false);
    page.stopProfiles();
});
test('unknown saved GPU cannot be silently reset or applied; user can choose default explicitly',async()=>{
    const data=copy(manager);data.profiles[0].selectedAdapterId='unplugged';
    const {page,calls,init}=mock(route=>{
        if(route==='manager')return data;
        if(route==='profiles/save')return {saved:true};
        if(route==='preference/mode')return {applied:true,mode:'default'};
        throw Error(route);
    });
    await init;assert.equal(page.canSave(),false);assert.equal(page.adapterLabels.at(-1),"mainMenu.NotAvailable");await page.apply();
    assert.deepEqual(routes(calls),['GET manager']);
    page.selectAdapter(0);assert.equal(page.canSave(),true);await page.apply();
    assert.equal(calls[1].body.selectedAdapterId,'');
    assert.equal(calls[2].route,'preference/mode');assert.deepEqual(calls[2].body,{exePath:oldPath,mode:'default'});
    page.stopProfiles();
});
test('remove requires explicit confirmation and cancels cleanly; reset clears stored selection',async()=>{
    const {page,calls,init}=mock(route=>{
        if(route==='manager')return manager;
        if(route==='profiles/save')return {saved:true};
        if(route==='preference/remove')return {removed:true};
        if(route==='profiles/remove')return {removed:true};
        throw Error(route);
    });
    await init;await page.remove();page.askRemove();page.cancelRemove();await page.remove();
    assert.deepEqual(routes(calls),['GET manager']);
    await page.reset();assert.equal(calls[1].body.selectedAdapterId,'');assert.equal(calls[2].route,'preference/remove');
    page.askRemove();await page.remove();
    assert.deepEqual(calls[4].body,{exePath:oldPath});
    assert.equal(calls[4].route,'profiles/remove');
    page.stopProfiles();
});
test('closing page aborts inflight picker and performs no follow-up write',async()=>{
    let release;
    const blocked=new Promise(resolve=>release=resolve);
    const {page,calls,init}=mock(route=>route==='manager'?manager:blocked);
    await init;const pick=page.browse();await new Promise(resolve=>setImmediate(resolve));page.stopProfiles();
    release({cancelled:false,exePath:newPath});await pick;
    assert.deepEqual(routes(calls),['GET manager','GET file-picker/executable']);
    assert.equal(page.exePath,oldPath);
});
test('all 28 supported locales expose every custom Game Profiles key using the native loader',()=>{
    const codes=Object.keys(dictionary);assert.equal(codes.length,28);
    const customKeys=[...new Set([...(methods+pageSource).matchAll(/nextGameProfiles\.([A-Za-z]+)/g)].map(m=>m[1]))];
    assert.ok(customKeys.length>=20);
    const loader=manifest.edits.find(e=>e.label==='native Game Profiles 28-locale translation loader namespace');
    assert.ok(loader);
    const nativeLoader=vm.runInNewContext('({'+loader.replacement+'})',{c:{T:fn=>fn}});
    const nativeKeys=['commonLabels.Back','nvcamera.Details','nvcamera.EditFieldTitleGameName','perfmon.GPU','settings.None','settings.ResetToDefaults','confirmation.save','confirmation.remove','confirmation.cancel','mainMenu.NotAvailable'];
    for(const locale of codes){
        const raw=JSON.parse(fs.readFileSync(path.join(__dirname,'../../../Frontend/osc/assets/i18n',locale+'.json'),'utf8'));
        for(const key of nativeKeys)assert.equal(typeof key.split('.').reduce((v,k)=>v?.[k],raw),'string',locale+': '+key);
        for(const key of customKeys)assert.equal(typeof dictionary[locale][key],'string',locale+': '+key);
        let requests=[];
        const context={config:{localeFileHashes:{}},prefix:'assets/i18n/',suffix:'.json',http:{get(url){requests.push(url);return {pipe(fn){return fn(raw)}}}}};
        const result=nativeLoader.getTranslation.call(context,locale);
        assert.deepEqual(requests,['assets/i18n/'+locale+'.json']);
        assert.deepEqual(copy(result.nextGameProfiles),dictionary[locale]);
        for(const [key,value] of Object.entries(raw))assert.equal(result[key],value,'Native key must remain unmodified: '+key);
        assert.equal(raw.nextGameProfiles,undefined);
    }
    const fallback=nativeLoader.getTranslation.call({config:{localeFileHashes:{}},prefix:'',suffix:'',http:{get(){return{pipe(fn){return fn({original:true})}}}}},'ar_SA');
    assert.equal(fallback.original,true);assert.deepEqual(copy(fallback.nextGameProfiles),dictionary.en_US);
    assert.notEqual(dictionary.th_TH.title,dictionary.en_US.title);
    assert.match(dictionary.th_TH.partial,/[\u0e00-\u0e7f]/);
});
test('localized status keys preserve separate successful write, notification and refresh diagnostics',async()=>{
    let managerCalls=0;
    const {page,init}=mock(route=>{
        if(route==='manager')return ++managerCalls===1?manager:{statusCode:503,body:{error:'Manager unavailable'}};
        if(route==='profiles/save')return {saved:true};
        if(route==='preference/apply')return {applied:true,message:'Windows preference verified',preferenceEventPublished:false};
        throw Error(route);
    });
    await init;page.selectAdapter(2);await page.apply();
    assert.equal(page.statusText,'nextGameProfiles.applied');
    assert.equal(page.statusNotice,'nextGameProfiles.notifyFailed');
    assert.equal(page.refreshNotice,'nextGameProfiles.refreshFailed');
    assert.match(page.statusDetail,/Windows preference verified.*Manager unavailable/);
    page.stopProfiles();
});

test('running programs and details are opt-in; opening details performs no request',async()=>{
  const {page,calls,init}=mock(route=>route==='manager'?manager:route==='running-profile-paths'?{paths:[]}:{games:[]});
  await init;
  assert.equal(page.showDetails,false);assert.equal(page.showRunning,false);
  page.toggleDetails();assert.equal(page.showDetails,true);
  assert.deepEqual(routes(calls),['GET manager']);
  page.toggleDetails();await page.toggleRunning();
  assert.equal(page.showRunning,true);assert.deepEqual(routes(calls),['GET manager','GET running-games','GET running-profile-paths']);
  page.closeRunning();assert.equal(page.showRunning,false);
  page.stopProfiles();
});

test('dynamic list opens a profile or a running program draft without a write',async()=>{
    const {page,calls,init}=mock(route=>route==='manager'?manager:route==='running-profile-paths'?{paths:[]}:{games:[{name:'Other Game',exePath:otherPath}]});
    await init;assert.equal(page.showEditor,false);
    page.openGame(page.profiles[0]);assert.equal(page.showEditor,true);
    assert.equal(page.profileGpu(page.profiles[0]),'Same GPU');
    assert.deepEqual(routes(calls),['GET manager']);
    page.openList();assert.equal(page.showEditor,false);
    await page.toggleRunning();page.chooseRunning(page.games[0]);
    assert.equal(page.showEditor,true);assert.equal(page.showRunning,false);assert.equal(page.exePath,otherPath);
    assert.equal(page.profileExists,false);assert.deepEqual(routes(calls),['GET manager','GET running-games','GET running-profile-paths']);
    page.stopProfiles();
});

test('running draft confirmation calls validated Add before saving fields; a duplicate never writes preference',async()=>{
    let duplicate=true;
    const {page,calls,init}=mock(route=>{
        if(route==='manager')return manager;
        if(route==='profiles/add')return duplicate?{statusCode:409,body:{error:'Profile already exists'}}:{added:true};
        if(route==='profiles/save')return {saved:true};
        if(route==='preference/apply')return {applied:true,message:'Verified'};
        throw Error(route);
    });
    await init;page.chooseRunning({name:'Other',exePath:otherPath});page.draftSource='running';page.selectAdapter(2);
    assert.deepEqual(routes(calls),['GET manager']);await page.apply();
    assert.deepEqual(routes(calls),['GET manager','POST profiles/add']);assert.equal(page.profileExists,false);
    duplicate=false;await page.apply();
    assert.deepEqual(routes(calls),['GET manager','POST profiles/add','POST profiles/add','POST profiles/save','POST preference/apply','GET manager']);
    assert.deepEqual(calls[3].body,{exePath:otherPath,name:'Other',selectedAdapterId:'GPU2'});
    page.stopProfiles();
});

test('EXE PNG only, including valid high-resolution icons over old size limit; no generic fallback',async()=>{
    const data=copy(manager);data.profiles[0].iconDataUri='data:image/png;base64,iVBORw0KGgo'+'A'.repeat(200000);
    const {page,init}=mock(()=>data);await init;
    assert.equal(page.safeIcon(data.profiles[0]),true);
    assert.equal(page.selectedIcon,data.profiles[0].iconDataUri);
    assert.equal(page.safeIcon({iconDataUri:'https://example.com/icon.png'}),false);
    assert.equal(page.safeIcon({iconDataUri:'data:image/svg+xml;base64,AAAA'}),false);
    page.clearProfile();assert.equal(page.selectedIcon,null);page.stopProfiles();
});
test('restart prompt only after changing a saved preference while exact profile is running',async()=>{
    for(const scenario of [{running:false,confirm:false,change:true,prompt:0,restart:0},{running:true,confirm:false,change:true,prompt:1,restart:0},{running:true,confirm:true,change:true,prompt:1,restart:1},{running:true,confirm:true,change:false,prompt:0,restart:0}]){
        let prompts=0;
        const {page,calls,init}=mock(route=>{
            if(route==='manager')return manager;
            if(route==='profiles/save')return {saved:true};
            if(route==='preference/apply')return {applied:true,message:'Saved.'};
            if(route==='running-profile-paths')return {paths:scenario.running?[oldPath]:[otherPath]};
            if(route==='restart')return {restarted:true,oldPid:100,newPid:101};
            throw Error(route);
        });
        await init;page.offerRestart=async name=>{assert.equal(name,'Old Game');prompts++;return scenario.confirm};
        if(scenario.change)page.selectAdapter(2);
        await page.apply();
        assert.equal(prompts,scenario.prompt);
        assert.equal(calls.filter(c=>c.route==='restart').length,scenario.restart);
        if(scenario.restart)assert.deepEqual(calls.find(c=>c.route==='restart').body,{exePath:oldPath,confirmed:true});
        assert.equal(calls.filter(c=>c.route==='running-profile-paths').length,scenario.change?1:0);
        page.stopProfiles();
    }
});
