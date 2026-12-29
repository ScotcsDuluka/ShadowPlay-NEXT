'use strict';
const {test}=require('node:test'),assert=require('node:assert/strict'),fs=require('node:fs'),path=require('node:path'),vm=require('node:vm');
const dir=path.join(__dirname,'../Module/NativeUI'),manifest=require(path.join(dir,'native-overlay-edits.json'));
const vendor=path.join(__dirname,'../../../Frontend/osc',manifest.vendorFile);
test('Plugins is the last native Settings menu row and opens an actual native child route',()=>{
 let bundle=fs.readFileSync(vendor,'utf8');for(const edit of manifest.edits)bundle=bundle.replace(edit.anchor,()=>edit.replacement);
 const start=bundle.indexOf('selectors:[["igo-settings"]]'),end=bundle.indexOf('dependencies:[',start),parent=bundle.slice(start,end);
 assert.match(parent,/decls:19,vars:21/);
 assert.match(parent,/"titleString","Plugins"/);
 assert.match(parent,/i\.j41\(14,"nv-item-button",22\).*Rt\.onOverlaySettingsClicked\(\).*i\.nrm\(17,"nv-divider"\).*i\.j41\(18,"nv-item-button",23\).*Rt\.onPluginsClicked\(\)/);
 assert.ok(parent.indexOf('Rt.onPluginsClicked()')>parent.indexOf('Rt.onOverlaySettingsClicked()'));
 assert.match(bundle,/\{path:"plugins",component:NextPluginsPage,data:\{level:2\}\}/);
 const p=bundle.indexOf('let NextPluginsPage='),q=bundle.indexOf('var X=s(65706),H=s(89284)',p),page=bundle.slice(p,q);
 class NativeSettingsBase{constructor(nav,route){this.navigationService=nav;this.route=route;}bar(t){this.title=t;}ngOnInit(){}}
 let checks=0,toggles=0;const navigations=[];
 const status={plugin:'Checking.',details:'',expanded:false,open(){checks++;this.plugin='Not installed';},togglePlugin(){toggles++;this.expanded=!this.expanded;this.details=this.expanded?'Driver installation is disabled.':'';}};
 const context={r:NativeSettingsBase,i:{rXU:v=>v,VBU:v=>v,Vt3:()=>{}},f:{jby:{settings:'Settings'}},l:{},n:{},a:{},c:{},m:{},window:{__nextStatsUi:status}};
 const Child=vm.runInNewContext(page+'NextPluginsPage',context);
 const child=new Child({navigate:(...args)=>navigations.push(args)},{parent:'settings'},{});child.ngOnInit();assert.equal(child.title,'Plugins');assert.equal(child.pluginStatus,'Not installed');assert.equal(checks,1);child.togglePlugin();assert.equal(toggles,1);assert.equal(child.pluginIcon,'keyboard_arrow_up');assert.match(child.pluginDetails,/installation is disabled/);
 child.onBackClicked();assert.equal(navigations[0][0][0],'../settings/settings');delete context.window.__nextStatsUi;assert.equal(child.pluginStatus,'Status unavailable');assert.doesNotThrow(()=>child.togglePlugin());
});
