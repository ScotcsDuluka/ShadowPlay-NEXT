'use strict';
const {test}=require('node:test'),assert=require('node:assert/strict'),fs=require('node:fs'),path=require('node:path'),vm=require('node:vm');
const dir=path.join(__dirname,'../Module/NativeUI'),manifest=require(path.join(dir,'native-overlay-edits.json'));
const vendor=path.join(__dirname,'../../../Frontend/osc',manifest.vendorFile);
test('Plugins is the last native Settings menu row and opens an actual native child route',()=>{
 let bundle=fs.readFileSync(vendor,'utf8');for(const edit of manifest.edits)bundle=bundle.replace(edit.anchor,()=>edit.replacement);
 const start=bundle.indexOf('selectors:[["igo-settings"]]'),end=bundle.indexOf('dependencies:[',start),parent=bundle.slice(start,end);
 assert.match(parent,/decls:20,vars:22/);
 assert.match(parent,/"titleString","Plugins"/);
 assert.match(parent,/i\.j41\(14,"nv-item-button",22\).*Rt\.onOverlaySettingsClicked\(\).*i\.nrm\(17,"nv-divider"\).*i\.j41\(18,"nv-item-button",23\).*Rt\.onPluginsClicked\(\)/);
 assert.ok(parent.indexOf('Rt.onPluginsClicked()')>parent.indexOf('Rt.onOverlaySettingsClicked()'));
 assert.match(bundle,/\{path:"plugins",component:NextPluginsPage,data:\{level:2\}\}/);
 assert.match(bundle,/path:"plugins-pawnio",component:NextPluginDetail,data:\{level:3,plugin:"pawnio"\}/);
 assert.match(bundle,/path:"plugins-obs",component:NextPluginDetail,data:\{level:3,plugin:"obs"\}/);
});

const pageSource=manifest.edits.find(e=>e.label==='Settings Plugins native child class').replacement.split('var X=s(65706)')[0];
const flush=()=>new Promise(resolve=>setImmediate(resolve));
function mount(plugin,reply=async(url,body)=>body?{opened:true}:{obs:'installed',pawnio:'absent',versions:{obs:'32.2.2'}},preview=false){
 const events=new Map(),calls=[],navigations=[],buttons=[],texts=[],links=[];
 const window={AbortController,setTimeout,clearTimeout,
    __CRIMSON_CONFIG__:{nativeUiPlayground:true,nativeSdkStatistics:!preview},
    open(...args){links.push(args);},
    addEventListener:(name,fn)=>events.set(name,fn),
    removeEventListener:(name,fn)=>{if(events.get(name)===fn)events.delete(name);},
    async fetch(url,options){calls.push({url,...options});return {ok:true,json:()=>reply(url,options.body)};}
 };
 if(preview)window.setTimeout=fn=>setImmediate(fn);
 window.document={...window,hidden:false};
 let slot=0;
 const element=(at,tag)=>{slot=at;if(tag==='nv-item-button')buttons[at]={};return element;};
 const close=()=>close;
 const bind=(name,value)=>{if(buttons[slot])buttons[slot][name]=value;return bind;};
 const i={rXU:v=>v,VBU:v=>v,Vt3:()=>{},j41:element,nrm:element,EFF(at,text){texts[at]=text},k0s:close,
     bIt:bind,AVh:bind,Y8G:bind,JRh:v=>texts[slot]=v,R7$:(delta=1)=>slot+=delta};
 const Child=vm.runInNewContext(pageSource+(plugin?'NextPluginDetail':'NextPluginsPage'),{r:class{
    constructor(nav,route){this.navigationService=nav;this.route=route;}
    bar(t){this.title=t;}ngOnInit(){}ngOnDestroy(){}
 },i,f:{jby:{settings:'Settings'}},l:{},n:{},a:{},c:{},m:{},window});
 const child=new Child({navigate:([path])=>navigations.push(path)},{parent:'settings',snapshot:{data:{plugin}}},{});
 const def=Child.ɵcmp;
 def.template(1,child);
 const draw=()=>{slot=0;def.template(2,child);assert.equal(slot,def.decls-1);};
 child.ngOnInit();
 return {child,calls,navigations,events,buttons,draw,texts,def,links};
}
test('Catalog shows plugin versions, navigation is separate from provider actions',async()=>{
 const {child,calls,buttons,draw,texts,navigations,events,def}=mount();
 draw();assert.equal(child.title,'Plugins');assert.match(texts[4],/Checking/);
 await flush();draw();assert.equal(texts[4],'1 of 2 installed');
 assert.equal(buttons[5].titleString,'PawnIO');assert.match(buttons[5].subTitle,/Not detected.*N\/A/);
 assert.match(buttons[7].subTitle,/Installed.*32\.2\.2/);
 buttons[5].clicked();buttons[7].clicked();child.onBackClicked();
 assert.deepEqual(navigations,['../settings/plugins-pawnio','../settings/plugins-obs','../settings/settings']);
 assert.equal(calls.length,1);assert.match(def.styles[0],/prefers-reduced-motion/);
 child.ngOnDestroy();assert.equal(events.size,0);
});
test('Detail blocks removal for missing plugins and rechecks on return',async()=>{
 let present=false;
 const {child,calls,buttons,draw,texts,navigations,events}=mount('pawnio',async(url,id)=>id?{opened:true}:
 {pawnio:present?'running':'absent',versions:{pawnio:'2.1.0'}});
 await flush();draw();assert.equal(child.title,'PawnIO');assert.equal(texts[14],'N/A');
 assert.equal(buttons[17].disabled,true);await buttons[17].clicked();assert.equal(calls.length,1);
 await Promise.all([buttons[16].clicked(),buttons[16].clicked()]);assert.equal(calls.length,2);
 assert.equal(calls[1].url,'/__crimson/plugin-download');assert.equal(calls[1].body,'pawnio');
 assert.equal(child.installed(child.item),false);
 present=true;events.get('blur')();events.get('focus')();events.get('focus')();await flush();draw();
 assert.equal(calls.length,3);assert.equal(texts[14],'2.1.0');assert.match(texts[10],/Running/);
 assert.equal(buttons[17].disabled,false);await buttons[17].clicked();assert.equal(calls[3].url,'/__crimson/plugin-uninstall');
 assert.ok(calls.every(c=>c.method==='POST'&&c.mode==='same-origin'&&c.cache==='no-store'));
 child.onBackClicked();assert.deepEqual(navigations,['../settings/plugins']);child.ngOnDestroy();
});
test('Network and version failures never imply success',async()=>{
 const s=mount('obs',async()=>{throw Error('offline')});await flush();s.draw();
 assert.equal(s.texts[10],'Status unavailable');assert.equal(s.texts[14],'N/A');
 await s.buttons[16].clicked();s.draw();assert.match(s.texts[21],/Could not open/);s.child.ngOnDestroy();
 const t=mount('obs',async()=>({obs:'installed',versions:{obs:'wrong'}}));await flush();t.draw();
 assert.equal(t.texts[14],'N/A');t.child.ngOnDestroy();
 const removed=mount('pawnio');removed.child.ngOnDestroy();await flush();assert(removed.calls[0].signal.aborted);
});
test('Preview never calls real Helper, external links go only to the two providers',async()=>{
 for(const [id,url] of [['obs','https://obsproject.com/download'],['pawnio','https://pawnio.eu/']]){
  const t=mount(id,undefined,true);await flush();t.draw();assert.equal(t.texts[4],'Preview');
  await t.buttons[16].clicked();await t.buttons[17].clicked();
  assert.deepEqual(t.links,[[url,'_blank','noopener,noreferrer']]);assert.equal(t.calls.length,0);
  t.child.ngOnDestroy();
 }
});
