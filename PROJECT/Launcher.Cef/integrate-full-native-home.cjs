const fs=require('fs'),p=process.argv[2];let s=fs.readFileSync(p,'utf8');
function once(a,b){if(s.split(a).length!==2)throw Error('Unexpected package anchor: '+a.slice(0,90));s=s.replace(a,b)}
once('r.d(R,{HomeModule:()=>Ye,NativeProgramTile:()=>Pe})','r.d(R,{HomeModule:()=>Ye,NativeProgramTile:()=>Pe,NativeHomeLayout:()=>De[0].component})');
const marker='const i=raw.indexOf(\'function Se(n,o)\')';const a=s.indexOf(marker),b=s.indexOf('raw.slice(j);}',a);
if(a<0||b<a)throw Error('Prior ProgramTile adapter missing');
s=s.slice(0,a)+'raw=raw.replace(\'t.bMT(7,11,"common.library")\',\'t.bMT(7,11,"nextLauncher.gameProfile")\');}'+s.slice(b+'raw.slice(j);}'.length);
const start=s.indexOf("panel.replaceChildren(settings,profile,home,build);const homeHero="),end=s.indexOf("\n",start);
if(start<0||end<0)throw Error('Prior home mount anchor missing');
s=s.slice(0,start)+"panel.replaceChildren(settings,profile,home,build);const homeView=mountLauncherHome({home,app,ng,req,NativeHomeLayout:req(26588).NativeHomeLayout,onSettings:game=>{desktop.instance.routeToPage({itemType:4});gameProfiles.openProfile?.(game)},onSeeAll:()=>desktop.instance.routeToPage({itemType:4})});function paintWelcome(){homeView.paint()}"+s.slice(end);
fs.writeFileSync(p,s,'utf8');