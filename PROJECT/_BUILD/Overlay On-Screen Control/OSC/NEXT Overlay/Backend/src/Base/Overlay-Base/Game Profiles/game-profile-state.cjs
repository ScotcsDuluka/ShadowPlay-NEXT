'use strict';

// The page shares the Container's real per-user GPU manager. Only explicit
// user actions perform writes; there is no polling or background process scan.
// Keep the runtime as class methods so the same methods can be unit-tested.
module.exports=String.raw`
initProfiles(){
    this.alive=true;this.controllers=new Set();this.busy=false;this.loaded=false;
    this.profiles=[];this.profileLabels=["settings.None"];this.profileIndex=0;
    this.adapters=[];this.adapterLabels=["nextGameProfiles.systemDefault"];this.adapterIndex=0;
    this.games=[];this.gameLabels=["settings.None"];this.gameIndex=0;
    this.exePath="";this.name="";this.selectedIcon=null;this.selectedAdapterId="";this.profileExists=false;this.localProfileExists=false;this.readOnlyProfile=false;this.windowsPreferenceKind="";this.windowsPreferenceLabel="";
    this.showEditor=false;this.showRunning=false;this.showDetails=false;this.adapterRows=[];this.confirmRemove=false;this.profileMessage="";this.profileDetail="";this.setStatus("nextGameProfiles.loading");
    if(!this.restorePage?.()){
        const preview=window.__nextGameProfilePreview?.get();
        if(preview){
            try{this.normalizeProfiles(preview);this.loaded=true;this.useProfile(this.profiles[0]);this.setStatus(this.profiles.length?"":"nextGameProfiles.noProfiles");}catch(_){this.loaded=false;}
        }
        if(this.loaded)this.refreshPreview();else this.refreshProfiles();
    }
}
stopProfiles(){
    this.alive=false;this.confirmRemove=false;
    for(const controller of this.controllers||[]) controller.abort();
    this.controllers?.clear();
}
ui(fn){if(!this.alive)return;if(this.zone)this.zone.run(fn);else fn();}
setStatus(key="",detail="",notice=""){this.statusText=key;this.statusDetail=String(detail||"");this.statusNotice=notice;this.refreshNotice="";this.restartText="";this.restartDetail=""}
samePath(a,b){return typeof a==="string"&&typeof b==="string"&&this.normalizedKey(a)===this.normalizedKey(b);}
normalizedKey(value){return String(value||"").trim().replace(/\//g,"\\").toLowerCase()}
validPackageId(value){return typeof value==="string"&&value.length<=512&&/^[A-Za-z0-9][A-Za-z0-9._-]*_[A-Za-z0-9]+![A-Za-z0-9][A-Za-z0-9._-]*$/.test(value)}
windowsMode(row){
    const parts=new Map();
    for(const part of String(row.windowsPreference||"").split(";")){
        const e=part.indexOf("=");if(e>0)parts.set(part.slice(0,e).trim().toLowerCase(),part.slice(e+1).trim());
    }
    const specific=parts.get("specificadapter");
    if(specific){
        const matched=this.adapters.find(a=>this.samePath(a.adapterId,row.selectedAdapterId));
        return matched?{kind:"specific",id:matched.adapterId,label:matched.name}:{kind:"unknown",id:"__windows_unavailable_specific__",label:"mainMenu.NotAvailable"};
    }
    switch(parts.get("gpupreference")){
        case "0":return {kind:"default",id:"",label:"nextGameProfiles.systemDefault"};
        case "1":return {kind:"powerSaving",id:"__windows_policy_1__",label:"nextGameProfiles.powerSaving"};
        case "2":return {kind:"highPerformance",id:"__windows_policy_2__",label:"nextGameProfiles.highPerformance"};
        default:return {kind:"unknown",id:"__windows_unknown_policy__",label:"mainMenu.NotAvailable"};
    }
}
mergeProfileRows(state){
    // Transfers between native pages already carry normalized merged rows. Old
    // manager responses without windowsApps remain compatible, without guessing OS data.
    if(!Array.isArray(state.windowsApps)){
        return state.profiles.filter(row=>row&&typeof row.name==="string"&&
            (this.validPath(row.exePath)||(row.mergedWindowsProfile===true&&row.readOnly===true&&this.validPackageId(row.exePath)))).sort((a,b)=>Number(a.readOnly===true)-Number(b.readOnly===true));
    }
    const rows=new Map();
    for(const local of state.profiles){
        if(!local||!this.validPath(local.exePath)||typeof local.name!=="string")continue;
        const key=this.normalizedKey(local.exePath);if(rows.has(key))continue;
        rows.set(key,{...local,nextProfile:true,windowsProfile:false,mergedWindowsProfile:true,readOnly:false,
            nextExePath:local.exePath,nextSelectedAdapterId:local.selectedAdapterId||"",
            selectedAdapterId:"",windowsPreferenceKind:"default",windowsPreferenceLabel:"nextGameProfiles.systemDefault"});
    }
    for(const os of state.windowsApps){
        if(!os||typeof os.name!=="string"||typeof os.exePath!=="string")continue;
        const desktop=this.validPath(os.exePath),packaged=this.validPackageId(os.exePath);
        // DirectXUserGlobalSettings and arbitrary nonapplication registry keys are
        // not programs. Keep identifiable Microsoft Store entries in the list read-only.
        if(!desktop&&!packaged)continue;
        const key=this.normalizedKey(os.exePath),previous=rows.get(key);
        const mode=this.windowsMode(os),packageName=packaged?os.exePath.split("!")[0].replace(/_[A-Za-z0-9]+$/,""):"";
        const ambiguous=!!previous?.windowsProfile&&!this.sameRegistryName(previous.windowsExePath,os.exePath);
        const localPathConflict=!!previous?.nextProfile&&!this.sameRegistryName(previous.nextExePath,os.exePath);
        const readOnly=packaged||ambiguous||localPathConflict||previous?.readOnly===true||os.registryValueKind!=="String"&&os.registryValueKind!==undefined;
        const actualChanged=previous?.nextProfile&&!this.samePath(previous.nextSelectedAdapterId,mode.id);
        const label=packaged?(os.name==="App"||os.name==="Game"||!os.name?packageName:os.name):(previous?.nextProfile&&previous.name?previous.name:os.name||this.plainName(os.exePath));
        rows.set(key,{...(previous||{}),exePath:os.exePath,name:label,
            iconDataUri:this.safeIcon(os)?os.iconDataUri:this.safeIcon(previous)?previous.iconDataUri:null,
            selectedAdapterId:mode.id,
            nextProfile:!!previous?.nextProfile,windowsProfile:true,mergedWindowsProfile:true,
            windowsExePath:os.exePath,windowsDisplayName:os.name,windowsPreference:os.windowsPreference,
            windowsPreferenceKind:mode.kind,windowsPreferenceLabel:mode.label,readOnly,
            ...(actualChanged?{status:"",statusMessage:""}:{})});
    }
    // A locally saved record with no OS entry has the real Windows default.
    // Keep the local selection metadata, but don't display its old GPU as an applied OS preference.
    for(const row of rows.values())if(!row.windowsProfile&&row.nextSelectedAdapterId){row.status="";row.statusMessage=""}
    return [...rows.values()].sort((a,b)=>Number(a.readOnly===true)-Number(b.readOnly===true)||a.name.localeCompare(b.name,undefined,{sensitivity:"base"})||this.normalizedKey(a.exePath).localeCompare(this.normalizedKey(b.exePath)));
}
sameRegistryName(a,b){return typeof a==="string"&&typeof b==="string"&&a.toLowerCase()===b.toLowerCase();}
plainName(file){return String(file||"").split(/[\\/]/).pop().replace(/\.exe$/i,"").slice(0,128);}
validPath(file){return typeof file==="string"&&file.length<=512&&/^[A-Za-z]:[\\/].+\.exe$/i.test(file)&&!file.includes("\0");}
async requestProfile(route,body){
    if(body!==undefined)window.__nextGameProfilePreview?.invalidate();
    const controller=new AbortController();this.controllers.add(controller);
    const picker=route==="file-picker/executable";
    const timeout=setTimeout(()=>controller.abort(),picker?125000:route==="restart"?45000:15000);
    try{
        const headers={"X-NEXT-Game-Profile":"1"};
        const options={method:body===undefined?"GET":"POST",headers,signal:controller.signal,cache:"no-store"};
        if(body!==undefined){headers["Content-Type"]="application/json";options.body=JSON.stringify(body)}
        const response=await window.fetch("/Duluka/v1/gpu/"+route,options);
        let result;
        try{result=await response.json()}catch(e){throw Error("Invalid game profile response.")}
        if(!response.ok||!result||typeof result!=="object")
            throw Error(typeof result?.error==="string"?result.error:"Game profile request failed ("+response.status+").");
        if((route==="manager"||route==="manager-fresh")&&!result.nextSnapshotRefreshing&&!result.nextSnapshotStale)window.__nextGameProfilePreview?.remember(result);
        return result;
    }finally{clearTimeout(timeout);this.controllers.delete(controller)}
}
async operation(message,fn){
    if(!this.alive||this.busy)return;
    this.busy=true;this.confirmRemove=false;this.setStatus(message);
    try{await fn()}catch(e){
        this.ui(()=>this.setStatus(e.statusKey||(e.name==="AbortError"?"nextGameProfiles.timeout":"nextGameProfiles.failed"),e.message));
    }finally{this.ui(()=>this.busy=false)}
}
normalizeProfiles(state){
    if(!Array.isArray(state.profiles)||!Array.isArray(state.adapters))throw Error("Invalid GPU manager response.");
    this.adapters=state.adapters.filter(row=>row&&typeof row.adapterId==="string"&&row.adapterId&&typeof row.name==="string");
    this.profiles=this.mergeProfileRows(state);
    this.profileLabels=["settings.None",...this.profiles.map(row=>row.name||this.plainName(row.exePath))];
    const labels=this.adapters.map(row=>row.name);
    this.adapterLabels=["nextGameProfiles.systemDefault",...this.adapters.map((row,i)=>labels.indexOf(row.name)!==labels.lastIndexOf(row.name)?
        row.name+" ("+(row.pciLocation||String(i+1))+")":row.name)];
}
syncAdapter(){
    const base=this.adapterLabels.slice(0,this.adapters.length+1);
    base.push("nextGameProfiles.powerSaving","nextGameProfiles.highPerformance");this.adapterLabels=base;this.adapterRows=base.map((label,index)=>({label,index}));
    if(!this.selectedAdapterId){this.adapterIndex=0;return}
    const found=this.adapters.findIndex(row=>this.samePath(row.adapterId,this.selectedAdapterId));
    if(found>=0){this.adapterIndex=found+1;return}const mode=this.modeForAdapter(this.selectedAdapterId);if(mode==="powerSaving"||mode==="highPerformance"){this.adapterIndex=this.adapters.length+(mode==="powerSaving"?1:2);return}
    const unavailableLabel=this.selectedAdapterId.startsWith("__windows_")&&this.windowsPreferenceLabel?this.windowsPreferenceLabel:"mainMenu.NotAvailable";
    this.adapterLabels=[...base,unavailableLabel];
    this.adapterIndex=this.adapterLabels.length-1;this.adapterRows=[...this.adapterRows,{label:unavailableLabel,index:this.adapterIndex,unavailable:true}];
}
clearProfile(){
    this.profileLabels=["settings.None",...this.profiles.map(row=>row.name||this.plainName(row.exePath))];this.profileIndex=0;this.exePath="";this.name="";this.selectedIcon=null;this.selectedAdapterId="";
    this.profileExists=false;this.localProfileExists=false;this.readOnlyProfile=false;this.windowsPreferenceKind="";this.windowsPreferenceLabel="";this.draftSource="";this.profileMessage="";this.profileDetail="";this.confirmRemove=false;this.syncAdapter();
}
useProfile(profile){
    if(!profile){this.clearProfile();return}
    this.profileLabels=["settings.None",...this.profiles.map(row=>row.name||this.plainName(row.exePath))];this.profileIndex=this.profiles.findIndex(row=>this.samePath(row.exePath,profile.exePath))+1;
    this.exePath=profile.exePath;this.name=profile.name||this.plainName(profile.exePath);this.selectedIcon=this.safeIcon(profile)?profile.iconDataUri:null;
    this.selectedAdapterId=typeof profile.selectedAdapterId==="string"?profile.selectedAdapterId:"";
    this.profileExists=true;this.localProfileExists=profile.nextProfile!==false;this.readOnlyProfile=profile.readOnly===true;this.windowsPreferenceKind=profile.windowsPreferenceKind||"";this.windowsPreferenceLabel=profile.windowsPreferenceLabel||"";this.confirmRemove=false;
    this.profileDetail=String(profile.statusMessage||"");
    this.profileMessage=({NotConfigured:"nextGameProfiles.notConfigured",Configured:"nextGameProfiles.configured",Applied:"nextGameProfiles.applied",RuntimeNotVerified:"nextGameProfiles.runtimeUnverified",RuntimeVerified:"nextGameProfiles.runtimeVerified",Error:"nextGameProfiles.failed"})[profile.status]||(this.profileDetail?"mainMenu.NotAvailable":"");
    this.syncAdapter();
}
selectProfile(index){
    if(this.busy||!this.loaded)return;
    if(Number(index)===0&&this.exePath&&!this.profileExists)return;this.useProfile(this.profiles[Number(index)-1]);this.showEditor=!!this.exePath;this.showRunning=false;this.showDetails=false;this.setStatus();
}
rowKey(index,row){return row.exePath||row.index} 
safeIcon(row){return typeof row?.iconDataUri==="string"&&row.iconDataUri.length<=1024*1024&&/^data:image\/png;base64,iVBORw0KGgo[A-Za-z0-9+/=]*$/.test(row.iconDataUri)}
profileGpu(row){if(row.readOnly===true)return "nextGameProfiles.storeManaged";if(row.windowsPreferenceLabel)return row.windowsPreferenceLabel;if(!row.selectedAdapterId)return "nextGameProfiles.systemDefault";return this.adapters.find(a=>this.samePath(a.adapterId,row.selectedAdapterId))?.name||"mainMenu.NotAvailable"}
openGame(row){if(this.busy||!this.loaded)return;this.useProfile(row);this.showEditor=true;this.showRunning=false;this.showDetails=false;this.setStatus()}
openList(){if(this.busy)return;this.showEditor=false;this.showRunning=false;this.showDetails=false;this.confirmRemove=false;this.setStatus()}
chooseRunning(row){if(this.busy||!this.loaded||!this.validPath(row?.exePath))return;const existing=this.profiles.find(p=>this.samePath(p.exePath,row.exePath));if(existing){this.useProfile(existing);this.showEditor=true;this.showRunning=false;this.showDetails=false;this.setStatus();return}this.clearProfile();this.exePath=row.exePath;this.name=row.name||this.plainName(row.exePath);this.selectedIcon=this.safeIcon(row)?row.iconDataUri:null;this.showEditor=true;this.showRunning=false;this.showDetails=false;this.setStatus()}
editName(value){if(!this.busy&&!this.readOnlyProfile){this.name=String(value??"").slice(0,128);this.confirmRemove=false;if(!this.profileExists&&this.exePath)this.profileLabels=[this.name||this.plainName(this.exePath),...this.profileLabels.slice(1)]}}
toggleDetails(){if(!this.busy){this.showDetails=!this.showDetails;this.confirmRemove=false}}
toggleRunning(){if(this.busy||!this.loaded)return;this.showRunning=!this.showRunning;this.showEditor=false;if(this.showRunning)return this.refreshRunningGames()}
closeRunning(){if(!this.busy){this.showRunning=false;this.setStatus()}}
selectAdapter(index){
    if(this.busy||!this.loaded||this.readOnlyProfile)return;
    index=Number(index);
    if(index===0){this.selectedAdapterId="";this.syncAdapter();this.setStatus();return}
    if(index===this.adapters.length+1||index===this.adapters.length+2){this.selectedAdapterId=index===this.adapters.length+1?"__windows_policy_1__":"__windows_policy_2__";this.syncAdapter();this.setStatus();return}const adapter=this.adapters[index-1];if(!adapter)return;
    this.selectedAdapterId=adapter.adapterId;this.syncAdapter();this.setStatus();
}
selectGame(index){
    if(this.busy)return;
    index=Number(index);this.gameIndex=index>=0&&index<=this.games.length?index:0;
}
modeForAdapter(adapter){return adapter===""?"default":adapter==="__windows_policy_1__"?"powerSaving":adapter==="__windows_policy_2__"?"highPerformance":null}
canSave(){
    return this.loaded&&!this.busy&&!this.nextGPRemoved&&!this.readOnlyProfile&&this.validPath(this.exePath)&&typeof this.name==="string"&&!!this.name.trim()&&
        this.name.trim().length<=128&&(this.modeForAdapter(this.selectedAdapterId)!==null||
        this.adapters.some(row=>this.samePath(row.adapterId,this.selectedAdapterId)));
}
canRemove(){return this.loaded&&!this.busy&&!this.nextGPRemoved&&!this.readOnlyProfile&&this.profileExists&&this.validPath(this.exePath)}
profilePayload(adapter=this.selectedAdapterId){return {exePath:this.exePath,name:this.name.trim(),selectedAdapterId:adapter}}
async loadManager(preferredPath="",doneMessage="",doneDetail="",notice=""){
    let state;try{state=await this.requestProfile(window.__nextGameProfilePreview?"manager-fresh":"manager")}catch(error){
        if(!doneMessage)throw error;
        this.ui(()=>{this.setStatus(doneMessage,[doneDetail,error.message].filter(Boolean).join(" | "),notice);this.refreshNotice="nextGameProfiles.refreshFailed"});return
    }
    this.ui(()=>{
        this.normalizeProfiles(state);this.loaded=true;
        // Explicit refresh clears stale selection rather than silently rewriting a removed profile.
        const profile=this.profiles.find(row=>this.samePath(row.exePath,preferredPath));
        this.useProfile(profile||(!preferredPath?this.profiles[0]:undefined));
        this.setStatus(doneMessage||(!this.profiles.length?"nextGameProfiles.noProfiles":""),doneDetail,notice);
    });
}
refreshPreview(){
    const preview=window.__nextGameProfilePreview;
    if(!preview)return;
    preview.prepare().then(state=>{if(!state||!this.alive||this.busy||this.pageKind!=="main")return;this.ui(()=>{try{this.normalizeProfiles(state);this.loaded=true;this.useProfile(this.profiles[0]);this.setStatus(this.profiles.length?"":"nextGameProfiles.noProfiles")}catch(_){this.refreshNotice="nextGameProfiles.refreshFailed"}})});
}
refreshProfiles(){return this.operation("nextGameProfiles.loading",()=>this.loadManager(this.exePath))}
refreshRunningGames(){
    return this.operation("nextGameProfiles.loading",async()=>{
        const result=await this.requestProfile("running-games");
        const saved=await this.requestProfile("running-profile-paths");
        if(!Array.isArray(saved.paths))throw Error("Invalid running profile response.");
        if(!Array.isArray(result.games))throw Error("Invalid running games response.");
        this.ui(()=>{
            const visible=result.games.filter(row=>row&&this.validPath(row.exePath)&&typeof row.name==="string");
            for(const profile of this.profiles){if(saved.paths.some(p=>this.samePath(p,profile.exePath))&&!visible.some(p=>this.samePath(p.exePath,profile.exePath)))visible.push(profile)}
            this.games=visible.sort((a,b)=>a.name.localeCompare(b.name));
            this.gameLabels=["settings.None",...this.games.map(row=>row.name||this.plainName(row.exePath))];this.gameIndex=0;
            this.setStatus(this.games.length?"":"nextGameProfiles.noRunning");
        });
    });
}
addRunningGame(){
    const game=this.games[this.gameIndex-1];if(!this.loaded||!game)return;
    return this.operation("nextGameProfiles.loading",async()=>{
        const result=await this.requestProfile("profiles/add",{exePath:game.exePath});
        if(result.added!==true)throw Error("Game was not added.");
        this.ui(()=>{this.games=this.games.filter(row=>!this.samePath(row.exePath,game.exePath));this.gameLabels=["settings.None",...this.games.map(row=>row.name||this.plainName(row.exePath))];this.gameIndex=0});
        this.ui(()=>this.showRunning=false);await this.loadManager(game.exePath,"nextGameProfiles.added");
    });
}
browse(){
    if(!this.loaded)return;
    return this.operation("nextGameProfiles.browse",async()=>{
        const result=await this.requestProfile("file-picker/executable");
        if(result.cancelled===true){this.ui(()=>this.setStatus("nextGameProfiles.cancelled"));return}
        if(result.cancelled!==false||!this.validPath(result.exePath))throw Error("The picker did not return an executable.");
        this.ui(()=>{
            const existing=this.profiles.find(row=>this.samePath(row.exePath,result.exePath));
            if(existing){this.useProfile(existing);this.showEditor=true;this.showRunning=false;this.showDetails=false;this.setStatus();return}
            this.clearProfile();this.exePath=result.exePath;
            this.name=this.plainName(result.exePath);this.selectedIcon=this.safeIcon(result)?result.iconDataUri:null;this.showEditor=true;this.profileLabels=[this.name,...this.profileLabels.slice(1)];this.showDetails=false;this.showRunning=false;this.setStatus();
        });
    });
}
async writeProfile(payload){
    const response=await this.requestProfile("profiles/save",this.modeForAdapter(payload.selectedAdapterId)?{...payload,selectedAdapterId:""}:payload);
    if(response.saved!==true)throw Error("Game profile was not saved.");
}
async writePreference(payload,resetToRemove=false){
    const mode=this.modeForAdapter(payload.selectedAdapterId);
    if(mode&&!resetToRemove){
        const response=await this.requestProfile("preference/mode",{exePath:payload.exePath,mode});
        if(response.applied!==true||response.mode!==mode)throw Error("Windows GPU preference was not verified.");
        return {key:"nextGameProfiles.applied",detail:String(response.message||""),notice:response.preferenceEventPublished===false?"nextGameProfiles.notifyFailed":""};
    }
    const reset=!payload.selectedAdapterId;
    const response=await this.requestProfile(reset?"preference/remove":"preference/apply",
        reset?{exePath:payload.exePath}:{exePath:payload.exePath,selectedAdapterId:payload.selectedAdapterId});
    if(reset?response.removed!==true:response.applied!==true)throw Error("Windows GPU preference was not changed.");
    return {key:reset?"nextGameProfiles.reset":"nextGameProfiles.applied",detail:String(response.message||""),notice:response.preferenceEventPublished===false?"nextGameProfiles.notifyFailed":""};
}
save(){
    if(!this.canSave())return;
    const payload=this.profilePayload();
    return this.operation("nextGameProfiles.loading",async()=>{
        await this.writeProfile(payload);
        this.ui(()=>{this.profileExists=true;this.localProfileExists=true;this.setStatus("nextGameProfiles.saved")});
        await this.loadManager(payload.exePath,"nextGameProfiles.saved");
    });
}
apply(){
    if(!this.canSave())return;
    return this.applyPayload(this.profilePayload());
}
reset(){
    if(!this.canRemove()||!this.name.trim())return;
    return this.applyPayload(this.profilePayload(""),true);
}
applyPayload(payload,resetToRemove=false){
    const adding=!this.profileExists;const before=this.profiles.find(row=>this.samePath(row.exePath,payload.exePath));const changed=String(before?.selectedAdapterId||"").toLowerCase()!==String(payload.selectedAdapterId||"").toLowerCase();
    return this.operation("nextGameProfiles.loading",async()=>{
        if(adding&&this.draftSource==="running"){
            // The backend's native Add validates visibility and duplicates at confirmation time.
            const added=await this.requestProfile("profiles/add",{exePath:payload.exePath});
            if(added.added!==true)throw Error("Game was not added.");
            this.ui(()=>{this.profileExists=true;this.localProfileExists=true});
        }else if(adding&&this.draftSource==="browse"){
            // Do not knowingly replace a profile added elsewhere while the file picker was open.
            const current=await this.requestProfile("profiles");
            if(!Array.isArray(current.profiles)||current.profiles.some(row=>this.samePath(row.exePath,payload.exePath)))throw Error("The program is already in Profiles. Go back and select it again.");
        }
        try{await this.writeProfile(payload)}catch(e){if(adding&&this.profileExists)e.statusKey="nextGameProfiles.partial";throw e}
        this.ui(()=>{this.profileExists=true;this.localProfileExists=true;this.selectedAdapterId=payload.selectedAdapterId;this.syncAdapter()});
        if(!this.alive)return;
        let message;
        try{message=await this.writePreference(payload,resetToRemove)}
        catch(e){e.statusKey="nextGameProfiles.partial";throw e}
        this.ui(()=>this.setStatus(message.key,message.detail,message.notice));
        // Reload authoritative state after the completed action. No optimistic
        // Windows GPU state or claimed success before the server verifies it.
        await this.loadManager(payload.exePath,message.key,message.detail,message.notice);
        if(changed&&this.alive&&typeof this.offerRestart==="function"){
            try{
                const running=await this.requestProfile("running-profile-paths");
                if(!Array.isArray(running.paths))throw Error("Invalid running profile response.");
                if(this.alive&&running.paths.some(path=>this.samePath(path,payload.exePath))){
                    const approved=await new Promise(resolve=>this.ui(()=>resolve(this.offerRestart(payload.name))));
                    if(approved&&this.alive){
                        this.ui(()=>{this.restartText="nextGameProfiles.restartPending";this.restartDetail=""});const restarted=await this.requestProfile("restart",{exePath:payload.exePath,confirmed:true});
                        if(restarted.restarted!==true)throw Error(typeof restarted.error==="string"?restarted.error:"The program launch was not confirmed.");
                        this.ui(()=>{this.restartText="nextGameProfiles.restartStarted";this.restartDetail=""});
                    }
                }
            }catch(e){this.ui(()=>{this.restartText="nextGameProfiles.restartUnconfirmed";this.restartDetail=String(e?.message||"")});}
        }
        if(adding&&this.alive&&!this.refreshNotice&&!this.restartText)this.ui(()=>this.afterAdded?.());
    });
}
askRemove(){if(this.canRemove())this.confirmRemove=true}
cancelRemove(){this.confirmRemove=false;this.setStatus()}
remove(){
    if(!this.canRemove()||!this.confirmRemove)return;
    const exePath=this.exePath;const local=this.localProfileExists;
    return this.operation("nextGameProfiles.loading",async()=>{
        // A Windows-only registry entry has no NEXT profile to delete. The existing
        // preference/remove route validates/backups that exact Windows entry.
        const result=await this.requestProfile(local?"profiles/remove":"preference/remove",{exePath});
        if(result.removed!==true)throw Error("Game profile was not removed.");
        const message="nextGameProfiles.removed",detail=String(result.message||""),notice=result.preferenceEventPublished===false?"nextGameProfiles.notifyFailed":"";
        if(typeof this.afterRemoved==="function"){
            // Removal is acknowledged by the backend. Keep the outgoing detail intact
            // for the native route animation; refresh the returned list independently.
            let transition;
            this.ui(()=>{this.nextGPRemoved=true;this.profiles=this.profiles.filter(row=>!this.samePath(row.exePath,exePath));this.setStatus(message,detail,notice);transition=this.afterRemoved({key:message,detail,notice})});
            await transition;return;
        }
        this.ui(()=>{this.clearProfile();this.showEditor=false;this.showDetails=false;this.setStatus(message,detail,notice)});
        await this.loadManager("",message,detail,notice);
    });
}
`;
