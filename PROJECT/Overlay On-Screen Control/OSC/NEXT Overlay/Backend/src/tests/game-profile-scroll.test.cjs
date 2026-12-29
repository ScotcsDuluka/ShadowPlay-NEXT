
'use strict';
const {test}=require('node:test');
const assert=require('node:assert/strict');
const fs=require('fs'),path=require('path'),vm=require('vm');
const factory=require('../Base/Overlay-Base/Game Profiles/native-game-profiles-page.cjs');
const vendor=fs.readFileSync(path.join(__dirname,'../../../Frontend/osc/main.497d57969ef1c036.js'),'utf8');
let candidate;factory((label,anchor,replacement)=>{if(label==='owned native Game Profiles child page')candidate=replacement},vendor);
const start=candidate.indexOf('function NextGPSelectLease()');
const end=candidate.indexOf('static{this.\\u0275fac',start);
const begin=start;
assert.ok(start>=0&&end>start);
const program='(function(){'+candidate.slice(begin,end)+'}return rn})();return NextGameProfilesPage})()';
const games=Array.from({length:24},(_,i)=>({exePath:'C:\\Games\\Game'+i+'.exe',name:'Game '+i,selectedAdapterId:''}));
const running=Array.from({length:12},(_,i)=>({exePath:'C:\\Temp\\Running'+i+'.exe',name:'Running '+i}));
const adapters=[{adapterId:'A',name:'GPU'}];
function manager(profiles=games){return {profiles,adapters}}
function copy(value){return JSON.parse(JSON.stringify(value))}
function setup(restartScenario=null){
    const requests=[],navs=[],pending=[];
    let profileRows=games, removeResponse={removed:true}, deferRefresh=false,deferRemove=false, delayRemove, delayRefresh, holdNavigation=false, nextNavResult=true;
    let page;
    const context={AbortController,setTimeout,clearTimeout,Set,window:{
        requestAnimationFrame(fn){pending.push(fn);return pending.length},
        cancelAnimationFrame(){},
        fetch:async(url,opts)=>{
            const route=url.replace('/Duluka/v1/gpu/','');requests.push({route,method:opts.method});
            let result;
            if(route==='manager'){if(deferRefresh)result=await new Promise(resolve=>delayRefresh=resolve);else result=manager(profileRows);}
            else if(route==='running-games')result={games:running};
            else if(route==='running-profile-paths')result={paths:restartScenario?[games[0].exePath]:[]};
            else if(route==='profiles/save'){const payload=JSON.parse(opts.body);profileRows=profileRows.map(row=>row.exePath===payload.exePath?{...row,selectedAdapterId:payload.selectedAdapterId}:row);result={saved:true};}
            else if(route==='preference/apply')result={applied:true};
            else if(route==='restart'){
                if(restartScenario==='transport')throw Error('bridge disconnected');
                if(restartScenario==='rejection')return {ok:false,status:409,json:async()=>({error:'exact process not eligible'})};
                if(restartScenario==='no-launch')result={restarted:false,error:'launch not confirmed'};
                else result={restarted:true,oldPid:100,newPid:101};
            }
            else if(route==='profiles/remove'){if(deferRemove)result=await new Promise(resolve=>delayRemove=resolve);else result=removeResponse}
            else throw Error(route);
            return {ok:true,status:200,json:async()=>copy(result)};
        }},
        r:class {constructor(nav,route){this.navigationService=nav;this.route=route;}bar(){}ngOnInit(){}ngOnDestroy(){}},
        i:{SKi:'zone'},s:()=>({eo6:'dialog'}),f:{jby:{settings:1,mainMenu:2}}
    };
    const Page=vm.runInNewContext(program,context);
    const kinds={'game-profiles':'main','game-profiles-detail':'detail','game-profiles-running':'running'};
    function newPage(kind,height=500,scrollHeight=2000){
        const nav={navigate:async (path,opts,telemetry)=>{
            navs.push({path:path[0],opts,telemetry});
            if(!nextNavResult)return false;
            if(holdNavigation)return new Promise(resolve=>pending.push(resolve));
            if(path[0]==='../main-menu'){page.ngOnDestroy();page=null;return true}
            const old=page;
            newPage(kinds[path[0].split('/').pop()]);
            old?.ngOnDestroy();
            return true;
        }};
        const route={snapshot:{data:{gpPage:kind}},parent:{}};
        const host={scrollTop:0,clientHeight:height,scrollHeight};
        page=new Page(nav,route,{}, {get(){return null}}, {nativeElement:host});
        page.ngOnInit();
        page.ngAfterViewInit();
        return page;
    }
    async function tick(){await new Promise(resolve=>setImmediate(resolve));}
    return {newPage,get page(){return page},requests,navs,tick,pending,
        setDeferRefresh(v){deferRefresh=v},setDeferRemove(v){deferRemove=v},
        resolveRemove(v){delayRemove(v)},resolveRefresh(v){delayRefresh(v)},
        setHoldNavigation(v){holdNavigation=v},setNextNavResult(v){nextNavResult=v}};
}
test('main list scroll is transferred to detail and back; genuine reentry resets',async()=>{
    const app=setup();const main=app.newPage('main');await app.tick();
    main.nextGPElement.nativeElement.scrollTop=760;
    await main.pickSaved(games[15]);
    assert.equal(app.page.pageKind,'detail');assert.equal(app.page.exePath,games[15].exePath);
    await app.page.onBackClicked();
    assert.equal(app.page.pageKind,'main');assert.equal(app.page.nextGPElement.nativeElement.scrollTop,760);
    await app.page.onBackClicked();assert.equal(app.page,null);
    const fresh=app.newPage('main');await app.tick();
    assert.equal(fresh.nextGPElement.nativeElement.scrollTop,0);
    assert.equal(app.requests.filter(r=>r.method==='POST').length,0);
});
test('unsaved Running detail Back restores correct route, running scroll and main scroll; no write',async()=>{
    const app=setup();const main=app.newPage('main');await app.tick();
    main.nextGPElement.nativeElement.scrollTop=300;
    await main.openAddPage();await app.tick();
    const list=app.page;assert.equal(list.pageKind,'running');list.nextGPElement.nativeElement.scrollTop=250;
    await list.pickRunning(running[7]);
    const detail=app.page;assert.equal(detail.pageKind,'detail');assert.equal(detail.originPage,'running');assert.equal(detail.profileExists,false);
    await detail.onBackClicked();assert.equal(app.page.pageKind,'running');
    assert.equal(app.page.nextGPElement.nativeElement.scrollTop,250);assert.equal(app.page.games.length,running.length);
    await app.page.onBackClicked();assert.equal(app.page.pageKind,'main');assert.equal(app.page.nextGPElement.nativeElement.scrollTop,300);
    assert.equal(app.requests.filter(r=>r.method==='POST').length,0);
});
test('successful confirmed Remove preserves departing detail, routes immediately, refreshes returned list asynchronously',async()=>{
    const app=setup();const main=app.newPage('main');await app.tick();main.nextGPElement.nativeElement.scrollTop=620;
    await main.pickSaved(games[12]);const outgoing=app.page;
    app.setDeferRemove(true);app.setDeferRefresh(true);
    outgoing.askRemove();const removing=outgoing.remove();
    await app.tick();assert.equal(app.page,outgoing);assert.equal(outgoing.exePath,games[12].exePath);assert.equal(outgoing.showEditor,true);
    app.resolveRemove({removed:true});await app.tick();
    assert.equal(app.page.pageKind,'main');assert.equal(app.page.nextGPElement.nativeElement.scrollTop,620);
    assert.equal(outgoing.exePath,games[12].exePath);assert.equal(outgoing.showEditor,true,'detail stays rendered through native transition');
    assert.ok(!app.page.profiles.some(p=>p.exePath===games[12].exePath));assert.equal(app.page.loaded,true);
    assert.equal(app.page.statusText,'nextGameProfiles.removed');
    app.resolveRefresh(manager(games.filter((_,i)=>i!==12)));await app.tick();await removing;
    assert.equal(app.page.nextGPElement.nativeElement.scrollTop,620);
    assert.equal(app.requests.filter(r=>r.route==='profiles/remove').length,1);
});
test('failed Remove retains selected profile; no list navigation',async()=>{
    const app=setup();const main=app.newPage('main');await app.tick();await main.pickSaved(games[4]);const detail=app.page;
    app.setDeferRemove(true);detail.askRemove();const op=detail.remove();await app.tick();app.resolveRemove({removed:false});await op;
    assert.equal(app.page,detail);assert.equal(detail.exePath,games[4].exePath);assert.equal(detail.profileExists,true);
    assert.equal(detail.statusText,'nextGameProfiles.failed');
});
test('duplicate navigation clicks and stale outgoing page Back cannot overwrite the transfer',async()=>{
    const app=setup();const main=app.newPage('main');await app.tick();
    app.setHoldNavigation(true);
    const p=main.pickSaved(games[0]);await main.pickSaved(games[1]);await main.onBackClicked();
    assert.equal(app.navs.length,1);
    app.pending.shift()(false);await p;
    app.setHoldNavigation(false);
    await main.pickSaved(games[3]);assert.equal(app.page.exePath,games[3].exePath);
    await main.onBackClicked();assert.equal(app.page.pageKind,'detail');
});


test('read-only Store entries sort below editable ones and show management subtitle; saved Windows policy stays factual in detail',async()=>{
    const app=setup();const page=app.newPage('main');await app.tick();
    const rows=[
        {name:'Alpha Store',exePath:'Example.Package_abc!App',windowsPreference:'GpuPreference=2;'},
        {name:'ZZZ editable',exePath:'C:\\Games\\ZZZ.exe',windowsPreference:'GpuPreference=1;'},
        {name:'Beta Store',exePath:'Example.Other_abc!App',windowsPreference:'GpuPreference=0;'},
        {name:'Gamma Store',exePath:'Example.Third_abc!App',windowsPreference:'SpecificAdapter=00010002;',selectedAdapterId:'A'},
        {name:'Delta Store',exePath:'Example.Fourth_abc!App',windowsPreference:'SpecificAdapter=00010003;',selectedAdapterId:'missing'},
        {name:'AAA editable',exePath:'C:\\Games\\AAA.exe',windowsPreference:'GpuPreference=0;'}
    ];
    page.normalizeProfiles({profiles:[],windowsApps:rows,adapters});
    assert.deepEqual(Array.from(page.profiles,p=>p.name),['AAA editable','ZZZ editable','Alpha Store','Beta Store','Delta Store','Gamma Store']);
    const editable=page.profiles.find(p=>p.name==='ZZZ editable');
    assert.equal(page.profileGpu(editable),'nextGameProfiles.powerSaving');
    assert.equal(page.profiles.filter(p=>p.readOnly).length,4);
    for(const [name,want] of [
        ['Alpha Store','nextGameProfiles.highPerformance'],
        ['Beta Store','nextGameProfiles.systemDefault'],
        ['Gamma Store','GPU'],
        ['Delta Store','mainMenu.NotAvailable']
    ]){
        const row=page.profiles.find(p=>p.name===name);
        assert.equal(page.profileGpu(row),'nextGameProfiles.storeManaged');
        page.useProfile(row);assert.equal(page.readOnlyProfile,true);
        assert.equal(page.gpuDropdownNames()[page.adapterIndex],want);
        assert.equal(page.canSave(),false);assert.equal(page.canRemove(),false);
    }
    // Transfer uses normalized rows and preserves the same grouping.
    const transfer={profiles:[...page.profiles].reverse(),adapters};
    const grouped=page.mergeProfileRows(transfer);
    assert.deepEqual(Array.from(grouped,p=>p.name),['ZZZ editable','AAA editable','Gamma Store','Delta Store','Beta Store','Alpha Store']);
    const locales=require('../Base/Overlay-Base/Game Profiles/game-profile-locales.cjs');
    assert.equal(Object.keys(locales).length,28);
    for(const dict of Object.values(locales))assert.ok(typeof dict.storeManaged==='string'&&dict.storeManaged.length>0);
    assert.equal(locales.en_US.storeManaged,'Managed by Windows Graphics Settings');
});

test('restart outcome visible separately from saved preference, no game-ready claim',async()=>{
    for(const [scenario,expectedText,expectedDetail] of [
        ['transport','nextGameProfiles.restartUnconfirmed','bridge disconnected'],
        ['rejection','nextGameProfiles.restartUnconfirmed','exact process not eligible'],
        ['no-launch','nextGameProfiles.restartUnconfirmed','launch not confirmed'],
        ['success','nextGameProfiles.restartStarted','']
    ]){
        const app=setup(scenario);const main=app.newPage('main');await app.tick();
        await main.pickSaved(games[0]);const detail=app.page;
        detail.offerRestart=async()=>true;detail.selectAdapter(1);await detail.apply();
        assert.equal(detail.statusText,'nextGameProfiles.applied');
        assert.equal(detail.restartText,expectedText);
        assert.equal(detail.restartDetail,expectedDetail);
        assert.equal(detail.selectedAdapterId,'A');
        assert.equal(detail.busy,false);
        assert.equal(app.requests.filter(r=>r.route==='restart').length,1);
        assert.equal(app.page,detail);
        detail.selectAdapter(0);assert.equal(detail.restartText,'');assert.equal(detail.restartDetail,'');
    }
    assert.ok(candidate.includes('Rt.restartText?i.bMT'));
    assert.ok(candidate.includes('i.JRh(Rt.restartDetail)'));
    const locales=require('../Base/Overlay-Base/Game Profiles/game-profile-locales.cjs');
    for(const dict of Object.values(locales))for(const key of ['restartPending','restartStarted','restartUnconfirmed'])assert.ok(dict[key]);
    assert.equal(locales.en_US.restartStarted,'New process launched. Game readiness is not verified.');
});