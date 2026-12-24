'use strict';
// Methods of the native OBS settings page. Only fixed same-origin Helper
// routes are used. Password is a write-only, transient draft.
module.exports=`
initializeObs(){
    this.alive=true;this.loaded=false;this.busy=false;this.statusBusy=false;
    this.statusText="Connection status: N/A";this.passwordMessage="Password status: N/A";
    this.requestMessage="Reading OBS settings...";
    const pref=window.__nextObsPreferences;
    this.preferencesLoaded=!pref;
    if(pref){
        this.unsubscribePrefs=pref.subscribe(value=>this.ui(()=>{this.preferencesLoaded=true;this.showNotifications=value.enabled;this.events={...value.events}}));
        pref.ensureLoaded().then(ok=>this.ui(()=>{if(!ok)this.preferenceMessage="Notification preferences unavailable.";else this.preferenceMessage=""}));
    }
    this.loadSettings();
    this.pollTimer=window.setInterval(()=>this.pollStatus(),2000);
    this.pollStatus();
}
stopObs(){
    this.alive=false;if(this.unsubscribePrefs)this.unsubscribePrefs();this.unsubscribePrefs=null;
    if(this.pollTimer!==undefined)window.clearInterval(this.pollTimer);
    this.pollTimer=undefined;this.password="";
}
ui(fn){if(this.alive)this.zone?this.zone.run(fn):fn()}
async request(method,path,payload){
    const opts={method,cache:"no-store"};
    if(payload!==undefined){opts.headers={"Content-Type":"application/json"};opts.body=JSON.stringify(payload)}
    const response=await window.fetch(path,opts);
    if(!response.ok)throw Error("OBS service returned "+response.status);
    return response.json();
}
applySettings(data,replaceDraft){
    if(typeof data?.enabled!=="boolean"||typeof data.host!=="string"||!Number.isInteger(data.port)||data.port<1||data.port>65535||typeof data.passwordConfigured!=="boolean")throw Error("Invalid OBS settings");
    this.savedHost=data.host;this.savedPort=String(data.port);this.connect=data.enabled;this.savedEnabled=data.enabled;
    this.passwordConfigured=data.passwordConfigured;
    this.passwordMessage=data.passwordConfigured?"Password configured. Leave blank to keep it.":"No password configured.";
    if(replaceDraft){this.host=this.savedHost;this.port=this.savedPort;this.password=""}
    this.loaded=true;
}
setNotificationPreference(key,value){
    const pref=window.__nextObsPreferences;
    if(!pref){if(key===null)this.showNotifications=!!value;else this.events[key]=!!value;return;}
    if(!pref.isLoaded())return;
    if(key===null)this.showNotifications=!!value;else this.events[key]=!!value;
    return pref.set(key,!!value).then(()=>this.ui(()=>this.preferenceMessage=""),()=>this.ui(()=>{
        const prior=pref.get();this.showNotifications=prior.enabled;this.events={...prior.events};this.preferenceMessage="Could not save notification preferences.";
    }));
}
async loadSettings(){
    try{
        const data=await this.request("GET","/api/obs/settings");
        this.ui(()=>{this.applySettings(data,true);this.requestMessage=""});
    }catch(e){this.ui(()=>{this.loaded=false;this.requestMessage="OBS settings unavailable. Reopen this page to retry."})}
}
async pollStatus(){
    if(!this.alive||this.statusBusy||this.busy)return;
    this.statusBusy=true;
    const epoch=this.statusEpoch||0;
    try{
        const data=await this.request("GET","/api/obs/status");
        this.ui(()=>{if(epoch!==(this.statusEpoch||0))return;
            if(typeof data.enabled!=="boolean"||typeof data.connected!=="boolean"){this.statusText="Connection status: N/A";return}
            this.statusText="Connection status: "+(data.connected?"Connected":data.enabled?"Connecting / reconnecting":"Disconnected");
            if(data.enabled&&!data.connected&&data.error)this.statusText+=" ("+String(data.error).slice(0,160)+")";
        });
    }catch(e){this.ui(()=>{if(epoch===(this.statusEpoch||0))this.statusText="Connection status: N/A"})}
    finally{this.statusBusy=false}
}
hasDraftChanges(){return this.host!==this.savedHost||this.port!==this.savedPort||!!this.password}
canSave(){const port=Number(this.port);return this.loaded&&!this.busy&&this.hasDraftChanges()&&typeof this.host==="string"&&!!this.host.trim()&&/^\\d{1,5}$/.test(this.port)&&Number.isInteger(port)&&port>=1&&port<=65535}
async commit(payload,replaceDraft){
    if(!this.loaded||this.busy)return;
    this.busy=true;this.statusEpoch=(this.statusEpoch||0)+1;
    this.statusText="Connection status: N/A";this.requestMessage="Saving OBS settings...";
    try{
        const data=await this.request("POST","/api/obs/settings",payload);
        this.ui(()=>{this.applySettings(data,replaceDraft);this.requestMessage="";});
    }catch(e){
        this.ui(()=>{this.connect=this.savedEnabled;this.requestMessage="Could not save OBS settings. Try again."});
    }finally{
        this.ui(()=>this.busy=false);
        this.pollStatus();
    }
}
setConnect(value){
    if(this.busy||!this.loaded){this.connect=this.savedEnabled;return}
    this.connect=!!value;
    return this.commit({enabled:this.connect,host:this.savedHost,port:Number(this.savedPort)},false);
}
save(){
    if(!this.canSave())return;
    const payload={enabled:this.savedEnabled,host:this.host.trim(),port:Number(this.port)};
    if(this.password)payload.password=this.password;
    return this.commit(payload,true);
}
undo(){if(this.busy)return;this.host=this.savedHost;this.port=this.savedPort;this.password=""}
`;