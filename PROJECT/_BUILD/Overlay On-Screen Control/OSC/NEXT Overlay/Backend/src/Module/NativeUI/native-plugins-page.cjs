'use strict';
// Both routes use the same native sidebar, navigation, theme and focus controls.
const providers = [
    {id:'pawnio', name:'PawnIO', icon:'memory', category:'Hardware monitoring',
        url:'https://pawnio.eu/', host:'pawnio.eu',
        description:'Gives supported hardware monitors access to CPU sensors. Readings depend on your processor and the monitoring software.'},
    {id:'obs', name:'OBS Studio', icon:'videocam', category:'Recording and streaming',
        url:'https://obsproject.com/download', host:'obsproject.com',
        description:'Record or stream with OBS Studio. Configure the OBS connection separately after installation.'}
];

// This factory is serialized into the pinned Settings module by build-manifest.
function makePage(r,i,f,l,n,a,c,m,catalog,styles,detail) {
    function create(flags,page) {
        if (!(flags&1)) return;
        i.j41(0,'div',0)(1,'div',1);
        i.EFF(2,page.item ? page.item.category : 'Optional plugins');
        i.j41(3,'span',2);i.EFF(4);i.k0s()();
        if (page.item) {
            i.j41(5,'div',3);i.EFF(6,page.item.description);i.k0s();
            i.j41(7,'div',4);i.EFF(8,'Status');i.j41(9,'span',5);i.EFF(10);i.k0s()();
            i.j41(11,'div',4);i.EFF(12,'Installed version');i.j41(13,'span',5);i.EFF(14);i.k0s()();
            i.nrm(15,'nv-divider');
            i.j41(16,'nv-item-button',6);i.bIt('clicked',()=>page.action('download'));i.k0s();
            i.j41(17,'nv-item-button',7);i.bIt('clicked',()=>page.action('remove'));i.k0s();
            i.nrm(18,'nv-divider');
        } else {
            catalog.forEach((item,k)=>{
                i.j41(5+2*k,'nv-item-button',8);
                i.bIt('clicked',()=>page.navigate('plugins-'+item.id));i.k0s();
                i.nrm(6+2*k,'nv-divider');
            });
        }
        const end=page.item?19:5+2*catalog.length;
        i.j41(end,'nv-item-button',9);i.bIt('clicked',()=>page.check());i.k0s();
        i.j41(end+1,'div',10);i.EFF(end+2);i.k0s()();
    }
    function template(flags,page) {
        create(flags,page);
        if (!(flags&2)) return;
        const item=page.item;
        i.R7$(4);i.JRh(page.summary);
        if (item) {
            const installed=page.installed(item);
            i.R7$(5);i.AVh('plugin-installed',installed && !page.busy);
            i.R7$();i.JRh(page.status(item));
            i.R7$(4);i.JRh(page.version(item));
            i.R7$(2);
            i.Y8G('titleString',installed?'Download latest version':'Install '+item.name)
                ('subTitle',item.host+' · Opens in your browser')('disabled',page.busy || !!page.pending);
            i.R7$();
            i.Y8G('subTitle',installed?'Manage in Windows Settings':'Available after installation')
                ('disabled',!installed || page.busy || !!page.pending);
        } else {
            catalog.forEach((p,k)=>{
                i.R7$(k?2:1);
                i.Y8G('svgIcon',p.icon)('titleString',p.name)
                    ('subTitle',page.busy?'Checking…':page.status(p)+'  ·  Version '+page.version(p))
                    ('chevron',true);
                i.AVh('plugin-detected',!page.busy && page.installed(p));
            });
        }
        i.R7$(2);
        i.Y8G('titleString',page.busy?'Checking…':'Check again')('disabled',page.busy || !!page.pending);
        i.AVh('plugin-checking',page.busy);
        i.R7$(2);i.JRh(page.notice || (page.preview?'Preview only · Sample installation data':''));
    }
    class Plugins extends r {
        constructor(nav,route,config) {
            super(nav,route,config);
            const id=detail?route.snapshot?.data?.plugin:null;
            this.item=catalog.find(p=>p.id===id);
            if(detail && !this.item) throw Error('Unknown plugin route');
            super.bar(this.item?.name || 'Plugins');
            const cfg=window.__CRIMSON_CONFIG__;
            this.preview=cfg?.nativeUiPlayground===true && cfg.nativeSdkStatistics===false;
            this.data={};this.busy=false;this.pending='';this.notice='';
            this.leave=()=>{this.away=true;};
            this.resume=()=>{
                if (!this.away || window.document?.hidden) return;
                this.away=false;
                if (this.busy || this.pending) this.recheck=true;
                else this.check();
            };
            this.visibility=()=>window.document.hidden?this.leave():this.resume();
        }
        ngOnInit() {
            super.ngOnInit();
            window.addEventListener('blur',this.leave);
            window.addEventListener('focus',this.resume);
            window.document?.addEventListener('visibilitychange',this.visibility);
            this.check();
        }
        ngOnDestroy() {
            this.closed=true;
            this.controller?.abort();
            window.removeEventListener('blur',this.leave);
            window.removeEventListener('focus',this.resume);
            window.document?.removeEventListener('visibilitychange',this.visibility);
            super.ngOnDestroy();
        }
        navigate(name) {
            return this.navigationService.navigate(['../settings/'+name],{relativeTo:this.route.parent,skipLocationChange:true},f.jby.settings);
        }
        onBackClicked() { return this.navigate(this.item?'plugins':'settings'); }
        async request(path,body) {
            const ctrl=new window.AbortController();
            this.controller=ctrl;
            const timer=window.setTimeout(()=>ctrl.abort(),5000);
            try {
                const result=await window.fetch('/__crimson/'+path,{
                    method:'POST',mode:'same-origin',cache:'no-store',body,signal:ctrl.signal
                });
                if (result.ok) return await result.json();
            } catch {} finally {
                window.clearTimeout(timer);
                this.controller=null;
            }
            return null;
        }
        async check() {
            if (this.closed || this.busy || this.pending) return;
            this.busy=true;this.notice='';
            let data;
            if (this.preview) {
                await new Promise(done=>window.setTimeout(done,360));
                data={pawnio:'absent',obs:'installed',versions:{obs:'33.0.3'}};
            } else data=await this.request('plugins');
            if (this.closed) return;
            this.data=data || {};this.busy=false;
            if (this.recheck) {this.recheck=false;this.check();}
        }
        installed(p) { return ['installed','running'].includes(this.data[p.id]); }
        version(p) {
            const v=this.data.versions?.[p.id];
            if (this.busy) return '…';
            return this.installed(p) && typeof v==='string' && /^[0-9]+(?:\.[0-9]+){1,3}$/.test(v) ? v : 'N/A';
        }
        status(p) {
            if (this.busy) return 'Checking…';
            switch (this.data[p.id]) {
                case 'running':return 'Installed · Running';
                case 'installed':return p.id==='pawnio'?'Installed · Not running':'Installed';
                case 'absent':return 'Not detected';
                default:return 'Status unavailable';
            }
        }
        get summary() {
            if (this.item) return this.preview?'Preview':'';
            if (this.busy) return 'Checking…';
            const count=catalog.filter(p=>this.installed(p)).length;
            if (catalog.some(p=>!this.installed(p) && this.data[p.id]!=='absent'))
                return count?count+' detected':'Check incomplete';
            return count+' of '+catalog.length+' installed';
        }
        async action(kind) {
            if (!this.item || this.pending || this.closed || !['remove','download'].includes(kind)) return;
            const remove=kind==='remove';
            if (remove && (!this.installed(this.item) || this.busy)) return;
            if (this.preview) {
                if (remove) this.notice='Preview only. In the app you confirm removal in Windows Settings.';
                else window.open(this.item.url,'_blank','noopener,noreferrer');
                return;
            }
            if(this.busy)return;
            this.pending=kind;this.notice='';
            const result=await this.request(remove?'plugin-uninstall':'plugin-download',this.item.id);
            if (this.closed) return;
            this.pending='';
            this.notice=result?.opened===true
                ? remove?'Select '+this.item.name+' in Windows Settings to uninstall.':'Complete installation in your browser, then check again.'
                : 'Could not open '+(remove?'Windows Settings.':this.item.host+'.');
            if (this.recheck) {this.recheck=false;this.check();}
        }
        static { this.ɵfac=t=>new (t||Plugins)(i.rXU(f.o_p),i.rXU(l.nX),i.rXU(f.gZv)); }
        static {
            this.ɵcmp=i.VBU({
                type:Plugins,selectors:[[detail?'igo-next-plugin-detail':'igo-next-plugins']],features:[i.Vt3],
                decls:detail?22:8+2*catalog.length,vars:detail?15:6+6*catalog.length,
                consts:[
                    ['fxLayout','column','fxFlex','',1,'plugin-list'],
                    [1,'plugin-heading','font-body1','font-color-primary'],
                    [1,'font-body2','font-color-secondary'],
                    [1,'plugin-description','font-body2','font-color-secondary'],
                    [1,'plugin-meta','font-body2','font-color-secondary'],
                    [1,'font-color-primary'],
                    ['svgIcon','download','urlIcon','open_in_new',3,'clicked','titleString','subTitle','disabled'],
                    ['svgIcon','delete','titleString','Uninstall',3,'clicked','subTitle','disabled'],
                    [1,'plugin-row',3,'clicked','svgIcon','titleString','subTitle','chevron'],
                    ['svgIcon','sync',3,'clicked','titleString','disabled'],
                    ['role','status','aria-live','polite',1,'plugin-note','font-body2','font-color-secondary']
                ],
                template,dependencies:[n.bT,a.$,c.j,m.DJ,m.BO,m.UI],styles:[styles]
            });
        }
    }
    return Plugins;
}

// Scope motion to the small state transitions. Sidebar slide, click ripple,
// keyboard focus, separators, typography and iconography are native.
const styles=`
[_nghost-%COMP%]{position:absolute;inset:0;display:flex;box-sizing:border-box}
.plugin-list[_ngcontent-%COMP%]{min-height:0;overflow:auto;overscroll-behavior:contain;padding-block:4px 16px}
.plugin-list[_ngcontent-%COMP%]> *{flex:none}
.plugin-heading[_ngcontent-%COMP%],.plugin-meta[_ngcontent-%COMP%]{display:flex;align-items:center;justify-content:space-between;gap:8px;flex-wrap:wrap;padding-inline:16px;font-variant-numeric:tabular-nums}
.plugin-heading[_ngcontent-%COMP%]{padding-block:12px 16px}
.plugin-heading[_ngcontent-%COMP%]>span{white-space:nowrap}
.plugin-meta[_ngcontent-%COMP%]{padding-block:6px}
.plugin-description[_ngcontent-%COMP%]{line-height:1.45;margin:0 16px 16px;padding-inline-start:14px;border-inline-start:2px solid var(--accent-500)}
.plugin-note[_ngcontent-%COMP%]{margin:8px 16px;line-height:1.45}
.plugin-note[_ngcontent-%COMP%]:empty{display:none}
.plugin-list[_ngcontent-%COMP%] .nv-url-icon mat-icon{transition:transform 150ms cubic-bezier(.2,0,0,1)}
.plugin-list[_ngcontent-%COMP%] .plugin-row:is(:hover,:focus-within) .nv-url-icon mat-icon{transform:translateX(3px)}
.plugin-installed[_ngcontent-%COMP%],.plugin-list[_ngcontent-%COMP%] [urlicon="open_in_new"] .nv-url-icon mat-icon{color:var(--accent-500)}
.plugin-detected[_ngcontent-%COMP%] .nv-url-icon::before,.plugin-installed[_ngcontent-%COMP%]::before{content:"";display:inline-block;width:17px;height:17px;vertical-align:middle;margin-inline-end:10px;background:var(--accent-500);clip-path:polygon(0 46%,12% 34%,37% 59%,86% 10%,98% 22%,37% 83%);animation:nextPluginMark 190ms ease-out}
.plugin-detected[_ngcontent-%COMP%] .nv-url-icon{width:auto;min-width:54px}
.plugin-checking[_ngcontent-%COMP%] .nv-item-icon mat-icon{animation:nextPluginSync 900ms linear infinite}
@keyframes nextPluginSync{to{transform:rotate(360deg)}}
@keyframes nextPluginMark{from{opacity:0;transform:scale(.64)}to{opacity:1;transform:scale(1)}}
@media(prefers-reduced-motion:reduce){
 [_nghost-%COMP%] .plugin-list .plugin-row .nv-url-icon mat-icon{transition:none;transform:none}
 [_nghost-%COMP%] .plugin-list .plugin-checking .nv-item-icon mat-icon,[_nghost-%COMP%] .plugin-detected .nv-url-icon::before,[_nghost-%COMP%] .plugin-installed::before{animation:none}
}
`;

module.exports=(add)=>{
    add('Settings Plugins parent row count','selectors:[["igo-settings"]],features:[i.Vt3],decls:15,vars:18',
        'selectors:[["igo-settings"]],features:[i.Vt3],decls:19,vars:21');
    const current='["svgIcon","desktop","titleString","Overlay Settings",3,"chevron","tvRightIconExtraPadding","clicked"]],template:function(Jt,Rt){1&Jt&&(i.j41(0,"div",0),i.DNE(1,M,1,2,"nv-item-button",1)';
    add('Settings Plugins native constant',current,current.replace(']],template:','],["svgIcon","devices","titleString","Plugins","subTitle","Manage plugins",3,"chevron","subtitleVisible","clicked"],["fxLayout","column","fxFlex","","style","min-height:0;overflow-x:hidden;overflow-y:auto;overscroll-behavior:contain",3,"fxLayoutGap"],["style","display:flex;flex-direction:column;flex:0 0 auto"]],template:').replace('i.j41(0,"div",0),i.DNE(1,M','i.j41(0,"div",0)(15,"div",24),i.DNE(1,M'));
    const tail='i.j41(14,"nv-item-button",22),i.bIt("clicked",function(){return Rt.onOverlaySettingsClicked()}),i.k0s(),i.k0s()),2&Jt&&(';
    add('Settings Plugins last native item',tail,tail.replace('i.k0s(),i.k0s()),2&Jt&&(', 'i.k0s(),i.k0s(),i.j41(16,"div",25),i.nrm(17,"nv-divider"),i.j41(18,"nv-item-button",23),i.bIt("clicked",function(){return Rt.onPluginsClicked()}),i.k0s(),i.k0s(),i.k0s()),2&Jt&&('));
    const update='i.R7$(),i.Y8G("ngIf",Rt.showDebug),i.R7$(),i.Y8G("chevron",!0)("tvRightIconExtraPadding",!1))}';
    add('Settings Plugins native chevron',update,update.replace('("tvRightIconExtraPadding",!1))}', '("tvRightIconExtraPadding",!1),i.R7$(),i.Y8G("fxLayoutGap",Rt.tvMode?"24px":"8px"),i.R7$(3),i.Y8G("chevron",!0)("subtitleVisible",!0))}'));
    const navigate='onOverlaySettingsClicked(){return this.navigationService.navigate(["../settings/overlay-settings"],{relativeTo:this.route.parent,skipLocationChange:!0},f.jby.settings)}';
    add('Settings Plugins open native child',navigate,navigate+'onPluginsClicked(){return this.navigationService.navigate(["../settings/plugins"],{relativeTo:this.route.parent,skipLocationChange:!0},f.jby.settings)}');
    // Angular caches template slots per component. Detail and list have separate views.
    const component='let [NextPluginsPage,NextPluginDetail]=[false,true].map(detail=>('+makePage.toString()+')(r,i,f,l,n,a,c,m,'+JSON.stringify(providers)+','+JSON.stringify(styles)+',detail));';
    const classAnchor='var X=s(65706),H=s(89284),J=s(78812),re=s(20924),ie=s(29370),ve=';
    add('Settings Plugins native child class',classAnchor,component+classAnchor);
    const route='{path:"overlay-settings",component:NextOverlaySettingsPage,data:{level:2}},{path:"game-profiles",';
    const details=providers.map(p=>'{path:"plugins-'+p.id+'",component:NextPluginDetail,data:{level:3,plugin:"'+p.id+'"}},').join('');
    add('Settings Plugins native child route',route,route.replace('{path:"game-profiles",','{path:"plugins",component:NextPluginsPage,data:{level:2}},'+details+'{path:"game-profiles",'));
};
