const fs=require('fs'),path=require('path');const launcher=process.argv[2],root=process.argv[3];const assets=path.join(root,'assets'),out=path.join(assets,'launcher');
const m=fs.readFileSync(path.join(launcher,'www','main.ea260a7731f60683.js'),'utf8');
const coupon=fs.readFileSync(path.join(launcher,'www','586.dc0f79e8ca7f3272.js'),'utf8'),selector=coupon.indexOf('selectors:[["nv-coupon-input"]]'),start=coupon.indexOf('styles:[',selector)+7;const inputStyles=JSON.parse(coupon.slice(start,coupon.indexOf('"]',start)+2)).filter(s=>s.includes('couponcode-input'));if(inputStyles.length!==1)throw Error('original input style unavailable');
function setupControls(req,ng,browser,animations,inputStyles){
 const nativeButton=req(47973).iV,nativeInput=req(50599).fg,progress=req(20288).HM;
 const refs=new Map();
 function wrap(app,old){
  const isPrimary=old.classList.contains('primary'),id=old.id,oldLabel=old.textContent,oldClick=old.onclick,disabled=old.disabled,hidden=old.classList.contains('hide');const host=document.createElement('span');host.className='native-control-host';old.replaceWith(host);
  class Button{constructor(){this.label=oldLabel}}
  Button.ɵfac=()=>new Button();Button.ɵcmp=ng.VBU({type:Button,selectors:[['next-setup-native-button']],dependencies:[nativeButton],decls:2,vars:1,consts:[[isPrimary?'mat-raised-button':'mat-button','',...(isPrimary?['color','accent']:[]),1,'font-button2',...(isPrimary?[]:['hig-button'])]],template(f,c){if(f&1){ng.j41(0,'button',0);ng.EFF(1);ng.k0s()}if(f&2){ng.R7$();ng.JRh(c.label)}}});
  const ref=app.bootstrap(Button,host);const el=host.querySelector('button');el.id=id;el.disabled=disabled;el.onclick=oldClick;if(hidden)el.classList.add('hide');refs.set(id,ref);
 }
 function input(app,old){
  const id=old.id,value=old.value,placeholder=old.placeholder,max=old.maxLength,fn=old.oninput;const host=document.createElement('span');host.className='native-input-host';old.replaceWith(host);
  class Field{}
  Field.ɵfac=()=>new Field();Field.ɵcmp=ng.VBU({type:Field,selectors:[['next-setup-native-input']],dependencies:[nativeInput],decls:1,vars:0,consts:[['matInput','','type','text',1,'couponcode-input','font-body2','geometry-rounded-md']],styles:inputStyles,template(f){if(f&1)ng.nrm(0,'input',0)}});
  app.bootstrap(Field,host);const el=host.querySelector('input');el.id=id;el.value=value;el.placeholder=placeholder;el.oninput=fn;el.autocomplete='off';if(max>=0)el.maxLength=max;
 }
 function bar(app,old){const host=document.createElement('div');host.className='native-progress-host';old.replaceWith(host);class Progress{}Progress.ɵfac=()=>new Progress();Progress.ɵcmp=ng.VBU({type:Progress,selectors:[['next-setup-native-progress']],dependencies:[progress],decls:1,vars:0,consts:[['mode','indeterminate','color','accent']],template(f){if(f&1)ng.nrm(0,'mat-progress-bar',0)}});app.bootstrap(Progress,host)}
 class Host{ngDoBootstrap(app){
   for(const el of [...document.querySelectorAll('button.btn')])wrap(app,el);for(const el of [...document.querySelectorAll('#options input')])input(app,el);for(const el of [...document.querySelectorAll('.progress')])bar(app,el);
   window.__setupSetLabel=(id,label)=>{const ref=refs.get(id);if(ref){ref.instance.label=label;ref.changeDetectorRef.detectChanges();return true}return false};
   document.documentElement.dataset.launcherUi='material';window.ipc?.postMessage(JSON.stringify({action:'ui-native-ready'}));
 }}
 Host.ɵfac=()=>new Host();Host.ɵmod=ng.$C({type:Host});Host.ɵinj=ng.G2t({imports:[req(94485).q1,browser.Bb,animations,req(47973).wG,req(50599).fS,req(20288).PO]});browser.sG().bootstrapModule(Host).catch(e=>{console.error('Launcher native controls',e);document.documentElement.dataset.launcherUi='error'});
}
const anchor='i.sG().bootstrapModule(Au).catch(De=>console.error(De))';if(!m.includes(anchor))throw Error('native bootstrap anchor absent');let bundle=m.replace(anchor,()=> '('+setupControls.toString()+')(s,n,i,Dn,'+JSON.stringify(inputStyles)+')');bundle=bundle.split('// SIG // Begin signature block')[0];fs.writeFileSync(path.join(out,'setup-controls.js'),bundle);
const f=path.join(assets,'setup.html');let h=fs.readFileSync(f,'utf8');h=h.replace("script-src 'unsafe-inline';style-src 'unsafe-inline';img-src data:;","script-src 'self' 'unsafe-inline';style-src 'self' 'unsafe-inline';img-src data: 'self';font-src 'self' data:;");h=h.replace('<style>','<link rel="stylesheet" href="/launcher/styles.53400d8fd87f41bd.css"><style>');
h=h.replace('</style>','html,body{font-family:NVIDIA,"Segoe UI",Arial,sans-serif!important}.titlebar .drag{font-family:"Segoe UI",sans-serif!important}.native-control-host{display:inline-flex;align-items:center;vertical-align:middle}.native-control-host:has(button.hide){display:none}.native-input-host{display:block;min-width:0;width:100%}.row>.native-input-host{flex:1}.native-input-host input{width:100%!important;height:34px!important;box-sizing:border-box!important}.native-progress-host{display:block;margin:24px 0 10px}.actions .native-control-host button{min-width:88px}.actions .native-control-host:last-child button{min-width:125px}.native-control-host button{white-space:nowrap}.rail{color:#b7bdb4}.footer{box-sizing:border-box}</style>');
h=h.replace("$('next').textContent=p==='welcome'?'Continue':p==='done'?'Finish':p==='working'?'Working…':verified?'Install / Update':'Verify package';", "{const label=p==='welcome'?'Continue':p==='done'?'Finish':p==='working'?'Working…':verified?'Install / Update':'Verify package';if(!window.__setupSetLabel?.('next',label))$('next').textContent=label;}");
h=h.replace('</body>', '<script src="/launcher/runtime.79df94449326db8a.js" type="module"></script><script src="/launcher/polyfills.3471bac094a698ec.js" type="module"></script><script src="/launcher/setup-controls.js" type="module"></script></body>');
if(!h.includes('__setupSetLabel'))throw Error('wizard label bridge missing');fs.writeFileSync(f,h);

