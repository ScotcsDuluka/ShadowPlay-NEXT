const fs=require('fs'),path=require('path');const [launcher,root]=process.argv.slice(2);const assets=path.join(root,'assets'),out=path.join(assets,'launcher');
const m=fs.readFileSync(path.join(launcher,'www','main.ea260a7731f60683.js'),'utf8');
const f=path.join(assets,'setup.html');let h=fs.readFileSync(f,'utf8');const b=path.join(out,'setup-controls.js');let current=fs.readFileSync(b,'utf8');
function once(s,a,c){if(!s.includes(a))throw Error('missing: '+a.slice(0,120));return s.replace(a,()=>c)}
// Extend the existing launcher adapter without reimplementing Angular Material controls.
current=once(current,'progress=req(20288).HM;', 'progress=req(20288).HM,nativeIcon=req(29370).An,nativeDivider=req(44224).q;');
current=once(current,"for(const el of [...document.querySelectorAll('button.btn')])wrap(app,el);","for(const el of [...document.querySelectorAll('button.btn,button.link')])wrap(app,el);");
const icoFn=`function icon(app,old){const host=document.createElement('span');host.className='native-icon-host';const id=old.id,initial=old.dataset.icon;old.replaceWith(host);class Icon{constructor(){this.glyph=initial}}Icon.ɵfac=()=>new Icon();Icon.ɵcmp=ng.VBU({type:Icon,selectors:[['next-setup-native-icon']],dependencies:[nativeIcon],decls:2,vars:1,consts:[[1,'material-icons']],template(f,c){if(f&1){ng.j41(0,'mat-icon',0);ng.EFF(1);ng.k0s()}if(f&2){ng.R7$();ng.JRh(c.glyph)}}});const ref=app.bootstrap(Icon,host);host.id=id;refs.set(id,ref)}
function divider(app,old){const host=document.createElement('div');host.className='native-divider-host';old.replaceWith(host);class Divider{}Divider.ɵfac=()=>new Divider();Divider.ɵcmp=ng.VBU({type:Divider,selectors:[['next-setup-native-divider']],dependencies:[nativeDivider],decls:1,vars:0,template(f){if(f&1)ng.nrm(0,'mat-divider')}});app.bootstrap(Divider,host)}
`;
current=once(current,'class Host{ngDoBootstrap(app){',icoFn+'class Host{ngDoBootstrap(app){');
current=once(current,"window.__setupSetLabel=(id,label)=>","for(const el of [...document.querySelectorAll('[data-icon]')])icon(app,el);for(const el of [...document.querySelectorAll('[data-divider]')])divider(app,el);window.__setupSetIcon=(id,glyph)=>{const ref=refs.get(id);if(ref){ref.instance.glyph=glyph;ref.changeDetectorRef.detectChanges()}};window.__setupSetLabel=(id,label)=>");
current=once(current,'req(20288).PO]','req(20288).PO,req(29370).m_,req(44224).w]');
fs.writeFileSync(b,current);
// Actual icons / separators instead of hand-drawn step circles, status glyph and ornamental cards.
h=once(h,'<b>01</b>','<span id="stepIcon0" data-icon="radio_button_checked"></span>');
h=once(h,'<b>02</b>','<span id="stepIcon1" data-icon="radio_button_unchecked"></span>');
h=once(h,'<b>03</b>','<span id="stepIcon2" data-icon="radio_button_unchecked"></span>');
h=h.replace(/<div class="check">[^<]*<\/div>/,'<div class="check"><span data-icon="check_circle" id="doneIcon"></span></div>');
h=once(h,'<div class="card"><h3>One release.','<div class="card"><div data-divider></div><h3 class="font-sub1">One release.');
h=once(h,'<div class="card"><div class="row">','<div class="card"><div data-divider></div><div class="row">');
h=once(h,'<div class="card verified"><h3>','<div class="card verified"><div data-divider></div><h3 class="font-sub1">');
h=once(h,"$('s'+i).classList.toggle('done',i<active)","$('s'+i).classList.toggle('done',i<active);window.__setupSetIcon?.('stepIcon'+i,i<active?'check_circle':i===active?'radio_button_checked':'radio_button_unchecked')");
h=h.replace(/<h1(?![^>]*class=)/g,'<h1 class="font-header5"').replace(/<p(?![^>]*class=)/g,'<p class="font-body2"').replace(/<label(?![^>]*class=)/g,'<label class="font-body2"');
h=once(h,'</style>','/* Plain layout only; native Launcher controls supply their own visual styling. */.card,.card.verified{border:0;border-radius:0;background:none;padding:6px 0!important;margin:4px 0!important}.native-divider-host{margin:5px 0 7px}.native-icon-host{display:inline-flex;align-items:center;vertical-align:middle}.step .mat-icon{font-size:18px;width:18px;height:18px;line-height:18px}.step.active .mat-icon,.step.done .mat-icon,.check .mat-icon{color:var(--accent-500,#76b900)}.check .mat-icon{font-size:30px;width:30px;height:30px;line-height:30px}.step{font-weight:400}.step.active{font-weight:500}.native-control-host:has(#showAdvanced){margin-top:1px}.card:has(#advanced:not(.hide)) .native-control-host:has(#showAdvanced){display:none}.status{background:none;border:0}.tag{background:none;border:0;padding:0}.footer{background:transparent}.rail{background:transparent}.hero,.rail,.footer{border-color:transparent}.native-control-host button:disabled{opacity:1}.native-control-host button:focus-visible,.native-input-host input:focus-visible{outline:none}.font-header5{font-weight:500}.native-control-host button{font-family:NVIDIA,Arial,sans-serif}</style>');
fs.writeFileSync(f,h);