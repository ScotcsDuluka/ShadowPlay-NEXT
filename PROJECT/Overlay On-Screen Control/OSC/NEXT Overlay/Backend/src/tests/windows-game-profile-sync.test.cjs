'use strict';
const {test}=require('node:test');
const assert=require('node:assert/strict');
const vm=require('node:vm');
const methods=require('../Base/Overlay-Base/Game Profiles/game-profile-state.cjs');
const dictionary=require('../Base/Overlay-Base/Game Profiles/game-profile-locales.cjs');
const adapters=[{adapterId:'GPU1',name:'Integrated'},{adapterId:'GPU2',name:'Discrete'}];
const icon='data:image/png;base64,iVBORw0KGgoAAA=';
const local={exePath:'C:/Games/Local.exe',name:'My profile',selectedAdapterId:'GPU2',status:'RuntimeVerified'};
const desktop=(exePath,name,windowsPreference,selectedAdapterId='')=>({exePath,name,windowsPreference,selectedAdapterId,registryValueKind:'String',source:'windows-graphics',iconDataUri:icon});
const snapshot={adapters,profiles:[local,{exePath:'C:\\Games\\LocalOnly.exe',name:'Local only',selectedAdapterId:'GPU2'}],windowsApps:[
    desktop('c:/games/local.exe','Local','SpecificAdapter=adapter1;GpuPreference=1073741824;','GPU1'),
    desktop('C:\\Games\\High.exe','High','GpuPreference=2;'),
    desktop('C:\\Games\\Low.exe','Low','GpuPreference=1;'),
    desktop('C:\\Games\\Default.exe','Default','GpuPreference=0;'),
    desktop('C:\\Games\\Missing.exe','Missing','SpecificAdapter=missing;GpuPreference=1073741824;'),
    desktop('Microsoft.MinecraftUWP_8wekyb3d8bbwe!Game','Game','GpuPreference=2;'),
    desktop('DirectXUserGlobalSettings','Global settings','GpuPreference=2;')
]};
function fixture(handler){
    const calls=[];
    const context={AbortController,setTimeout,clearTimeout,Set,Map,window:{fetch:async(url,opts)=>{
        const route=url.replace('/Duluka/v1/gpu/','');const body=opts.body===undefined?undefined:JSON.parse(opts.body);
        calls.push({route,method:opts.method,body});
        const value=await handler(route,body);return {ok:true,status:200,json:async()=>JSON.parse(JSON.stringify(value))};
    }}};
    const Page=vm.runInNewContext('(class Page {'+methods+'})',context);const page=new Page();
    const refresh=page.refreshProfiles.bind(page);
    let init;page.refreshProfiles=()=>init=refresh();page.initProfiles();
    return {page,calls,init,get:(name)=>page.profiles.find(x=>x.name===name)};
}
function routes(calls){return calls.map(x=>x.method+' '+x.route)}
test('Windows list merges with saved profiles and keeps real OS preference, icon, local-only records and packaged app identity',async()=>{
    const {page,calls,init,get}=fixture(()=>snapshot);await init;
    assert.equal(page.profiles.length,7);assert.equal(get('My profile').selectedAdapterId,'GPU1');
    assert.equal(get('My profile').iconDataUri,icon);assert.equal(get('My profile').nextProfile,true);assert.equal(get('My profile').status,'');
    assert.equal(get('Local only').selectedAdapterId,'');assert.equal(get('Local only').nextSelectedAdapterId,'GPU2');assert.equal(get('Local only').nextProfile,true);
    assert.equal(get('High').nextProfile,false);assert.equal(page.profileGpu(get('High')),'nextGameProfiles.highPerformance');
    assert.equal(page.profileGpu(get('Low')),'nextGameProfiles.powerSaving');
    assert.equal(page.profileGpu(get('Default')),'nextGameProfiles.systemDefault');
    assert.equal(page.profileGpu(get('Missing')),'mainMenu.NotAvailable');
    const packageRow=get('Microsoft.MinecraftUWP');assert.ok(packageRow);assert.equal(packageRow.readOnly,true);assert.equal(page.profileGpu(packageRow),'nextGameProfiles.storeManaged');
    assert.equal(get('Global settings'),undefined);
    assert.deepEqual(routes(calls),['GET manager']);
    const transferred=JSON.parse(JSON.stringify({profiles:page.profiles,adapters:page.adapters}));page.normalizeProfiles(transferred);
    assert.equal(page.profiles.length,7);assert.equal(get('Microsoft.MinecraftUWP').readOnly,true);
    assert.equal(page.profileGpu(get('Low')),'nextGameProfiles.powerSaving');page.stopProfiles();
});
test('Windows low/high policy is selectable in all profiles and reading it causes no mutation',async()=>{
    const {page,calls,init,get}=fixture(()=>snapshot);await init;
    page.openGame(get('High'));assert.equal(page.readOnlyProfile,false);assert.equal(page.windowsPreferenceKind,'highPerformance');
    assert.equal(page.adapterLabels[page.adapterIndex],'nextGameProfiles.highPerformance');
    assert.equal(page.canSave(),true);assert.deepEqual(routes(calls),['GET manager']);
    page.selectAdapter(2);assert.equal(page.selectedAdapterId,'GPU2');assert.equal(page.canSave(),true);
    assert.deepEqual(routes(calls),['GET manager']);page.stopProfiles();
});
test('Store app row read-only even when specific GPU exists, cannot edit/apply/remove/reset',async()=>{
    const {page,calls,init,get}=fixture(()=>snapshot);await init;
    page.openGame(get('Microsoft.MinecraftUWP'));assert.equal(page.readOnlyProfile,true);
    const previous=page.selectedAdapterId;page.selectAdapter(1);page.editName('changed');
    assert.equal(page.selectedAdapterId,previous);assert.equal(page.name,'Microsoft.MinecraftUWP');assert.equal(page.canSave(),false);assert.equal(page.canRemove(),false);
    await page.apply();page.askRemove();assert.equal(page.confirmRemove,false);await page.remove();await page.reset();
    assert.deepEqual(routes(calls),['GET manager']);page.stopProfiles();
});
test('Windows-only desktop remove uses exact preference/remove, never saves a synthetic NEXT profile; saved remove uses profiles/remove',async()=>{
    const {page,calls,init,get}=fixture((route)=>route==='manager'?snapshot:{removed:true});await init;
    page.openGame(get('High'));assert.equal(page.localProfileExists,false);page.askRemove();await page.remove();
    assert.deepEqual(routes(calls),['GET manager','POST preference/remove','GET manager']);assert.equal(calls[1].body.exePath,get('High').exePath);
    page.openGame(get('My profile'));assert.equal(page.localProfileExists,true);page.askRemove();await page.remove();
    assert.equal(calls[3].route,'profiles/remove');page.stopProfiles();
});
test('Windows-only desktop explicit apply creates legitimate NEXT profile then applies chosen concrete adapter, never during merge',async()=>{
    const {page,calls,init,get}=fixture((route)=>route==='manager'?snapshot:route==='profiles/save'?{saved:true}:{applied:true});await init;
    page.openGame(get('High'));page.selectAdapter(1);await page.apply();
    assert.deepEqual(routes(calls),['GET manager','POST profiles/save','POST preference/apply','GET manager']);
    assert.deepEqual(calls[1].body,{exePath:get('High').exePath,name:'High',selectedAdapterId:'GPU1'});
    assert.deepEqual(calls[2].body,{exePath:get('High').exePath,selectedAdapterId:'GPU1'});page.stopProfiles();
});
test('case/slash normalization dedupes but refuses ambiguous registry path mutation',async()=>{
    const {page,init}=fixture(()=>({adapters,profiles:[{exePath:'C:\\Games\\X.exe',name:'X'}],windowsApps:[desktop('C:/Games/X.exe','X','GpuPreference=2;')]}));
    await init;assert.equal(page.profiles.length,1);assert.equal(page.profiles[0].readOnly,true);
    page.openGame(page.profiles[0]);assert.equal(page.canSave(),false);assert.equal(page.canRemove(),false);page.stopProfiles();
});
test('new Windows preference and packaged read-only labels present in all locales',()=>{
    assert.equal(Object.keys(dictionary).length,28);for(const d of Object.values(dictionary))for(const key of ['powerSaving','highPerformance','storeReadOnly'])assert.ok(typeof d[key]==='string'&&d[key]);
});

test('all three Windows modes call only the verified policy writer after saving exact profile metadata',async()=>{
    for(const [option,mode] of [[0,'default'],[3,'powerSaving'],[4,'highPerformance']]){
        const {page,calls,init,get}=fixture((route,body)=>route==='manager'?snapshot:route==='profiles/save'?{saved:true}:route==='preference/mode'?{applied:true,mode}:null);
        await init;page.openGame(get('High'));page.selectAdapter(option);assert.equal(page.canSave(),true);await page.apply();
        assert.deepEqual(routes(calls),['GET manager','POST profiles/save','POST preference/mode','GET manager']);
        assert.equal(calls[1].body.selectedAdapterId,'');
        assert.deepEqual(calls[2].body,{exePath:get('High').exePath,mode});page.stopProfiles();
    }
});