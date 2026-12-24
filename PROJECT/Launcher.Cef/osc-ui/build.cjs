const fs=require('node:fs'),path=require('node:path'),crypto=require('node:crypto');
// node build.cjs <new Launcher Resources/launcher directory>
const from=path.resolve(__dirname,'../../Overlay On-Screen Control/OSC/NEXT Overlay/Frontend/osc');
const base=path.resolve(__dirname,'../ui');
if (!process.argv[2]) throw Error('Supply an unused output directory');
const output=path.resolve(process.argv[2]),to=path.join(output,'osc');
if(fs.existsSync(output)) throw Error('Output already exists');
for(const [name,hash] of Object.entries({
 'runtime.72bf320b7312b900.js':'67776604BEA441AAA72100EBD02BFA91636723DA0A4569A0D6E7FD937ED80FA1',
 'polyfills.73c526d93c1ea155.js':'02CBE2958C07F38F2F4F5E252FF291F64B46DB446062D03C38494AE294AF78F8',
 'styles.ce91e2858f72d1ca.css':'0CAFCAA989A8FE295F94813E940FEDB849E7E5225B124C2EFC532168062ECE03',
 'index.html':'A94B9D2D86BCB4EE44972D27029794A6B9291E520DBE86DAF7190EE10DC4A05D'
})) if(crypto.createHash('sha256').update(fs.readFileSync(path.join(from,name))).digest('hex').toUpperCase()!==hash) throw Error('Review updated OSC dependency '+name);

const read=f=>fs.readFileSync(path.join(from,f),'utf8');
const write=(f,t)=>fs.writeFileSync(path.join(to,f),t);
const main=read('main.497d57969ef1c036.js');
if(crypto.createHash('sha256').update(main).digest('hex')!=='45cd035a32677a23232e94a016101bab981bd39064c0e0998af82f59b99f0c7c')throw Error('OSC version changed');
const start=main.indexOf("addSvgIconSetLiteral(en.bypassSecurityTrustHtml('")+48;
const sprite=main.slice(main.indexOf('<svg width="0"',start-3),main.indexOf("</svg>')),Promise.resolve()",start)+6);
if(!sprite.startsWith('<svg')||!sprite.endsWith('</svg>'))throw Error('sprite');
if((sprite.match(/<symbol\b/g)||[]).length!==222)throw Error('Unexpected OSC sprite');
fs.cpSync(base,output,{recursive:true,filter:p=>!p.endsWith('.bak')});
fs.mkdirSync(to);
for(const f of ['native-osc.js','native-osc.css'])fs.copyFileSync(path.join(__dirname,f),path.join(output,f));
const html=read('index.html');
write('theme.css',html.match(/<style>(.*?)<\/style>/s)[1]);
for(const f of fs.readdirSync(from).filter(f=>/^(runtime\.|polyfills\.|styles\.|NVIDIASans|MaterialIcons|3rdpartylicenses)/.test(f))) fs.copyFileSync(path.join(from,f),path.join(to,f));
// Keep the OSC vendor files byte-identical. Register only the Launcher entry
// before Webpack executes the OSC module table. No OSC services are started.
const file='main.497d57969ef1c036.js';
fs.copyFileSync(path.join(from,file),path.join(to,file));
const animationStart=main.indexOf(',37045:(Bt,z,s)=>{')+',37045:(Bt,z,s)=>{'.length;
const animationEnd=main.indexOf('var Rn=s(94485),Xn=s(17617)',animationStart);
if(animationEnd<=animationStart||!main.slice(animationStart,animationEnd).includes('BrowserAnimations'))throw Error('Animation module not found');
const animations=main.slice(animationStart,animationEnd);
write('entry.js',`// Generated from the local OSC Angular runtime and SVG registry.
(function(queue){
 const push=queue.push;
 queue.push=function(chunk){
   if(!Object.hasOwn(chunk[1],37045))return push.call(queue,chunk);
   queue.push=push;
   const modules={...chunk[1],37045:function(Bt,z,s){
     ${animations}
     (0,l.SmG)();
     window.launcherNative(s,l,n,tn.withConfig({disableAnimations:matchMedia('(prefers-reduced-motion: reduce)').matches}),${JSON.stringify(sprite)});
   }};
   return push.call(queue,[chunk[0],modules,chunk[2]]);
 };
})(self.webpackChunkigo);`);

const index=path.join(output,'index.html');
function insertOnce(source,anchor,patch){
 if(source.split(anchor).length!==2)throw Error('Review launcher template anchor '+anchor);
 return source.replace(anchor,patch);
}
let page=fs.readFileSync(index,'utf8');
page=insertOnce(page,'<html lang="en"','<html dir="ltr" lang="en"');
page=insertOnce(page,'<link rel="stylesheet" href="main-menu-host.css">',`<link rel="stylesheet" href="osc/theme.css">
<link rel="stylesheet" href="osc/styles.ce91e2858f72d1ca.css">
<link rel="stylesheet" href="main-menu-host.css"><link rel="stylesheet" href="native-osc.css">`);
page=insertOnce(page,'</body>',`
<script src="osc/runtime.72bf320b7312b900.js"></script>
<script src="osc/polyfills.73c526d93c1ea155.js"></script>
<script src="native-osc.js"></script>
<script src="osc/entry.js"></script>
<script src="osc/main.497d57969ef1c036.js"></script>
</body>`);
fs.writeFileSync(index,page);

