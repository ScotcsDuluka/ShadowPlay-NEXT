const fs=require('fs'),p=process.argv[2];let s=fs.readFileSync(p,'utf8');
function once(a,b){if(s.split(a).length!==2)throw Error('Unexpected package anchor: '+a.slice(0,90));s=s.replace(a,b)}
once("gameProfileLocales=require('./launcher-game-profile-locales.cjs');","gameProfileLocales=require('./launcher-game-profile-locales.cjs'),mountLauncherHome=require('./launcher-home.cjs');");
once("const f='main.ea260a7731f60683.js';","const f='main.ea260a7731f60683.js';const rawHome=fs.readFileSync('588.30ba9be69043751f.js','utf8'),homeSelector=rawHome.indexOf('selectors:[[\"nv-app-layout\"]]'),homeStyleStart=rawHome.indexOf('styles:[',homeSelector)+7,homeStyles=JSON.parse(rawHome.slice(homeStyleStart,rawHome.indexOf('\"]',homeStyleStart)+2));");
once("('+mountLauncherAccount.toString()+'))'","('+mountLauncherAccount.toString()+'),('+mountLauncherHome.toString()+'),'+JSON.stringify(homeStyles)+')'");
once("if(name.startsWith('909.'))","if(name.startsWith('588.'))raw=raw.replace('r.d(R,{HomeModule:()=>Ye})','r.d(R,{HomeModule:()=>Ye,NativeProgramTile:()=>Pe})');\n if(name.startsWith('909.'))");
once("],mountGameProfiles,createGameProfileClient,mountLauncherAccount){", "],mountGameProfiles,createGameProfileClient,mountLauncherAccount,mountLauncherHome,homeStyles){");
once("req.e(109),req.e(76),req.e(538),req.e(880),req.e(909)","req.e(109),req.e(76),req.e(538),req.e(880),req.e(909),req.e(588)");
once("panel.replaceChildren(settings,profile,home,build);const marqueeRef=app.bootstrap(req(77970).w,home);","panel.replaceChildren(settings,profile,home,build);const homeHero=document.createElement('nv-hig-marquee');home.append(homeHero);const marqueeRef=app.bootstrap(req(77970).w,homeHero);");
once("title:t('nextLauncher.welcome')","title:'Welcome to ShadowPlay NEXT'");
once("body:t('nextLauncher.tagline'),actions:[]","body:'',actions:[]");
once("marqueeRef.changeDetectorRef.detectChanges();}","marqueeRef.changeDetectorRef.detectChanges();homeView.paint();}const homeView=mountLauncherHome({home,hero:homeHero,app,NativeProgramTile:req(26588).NativeProgramTile,homeStyles,onSettings:game=>{desktop.instance.routeToPage({itemType:4});gameProfiles.openProfile?.(game.exePath)}});");
fs.writeFileSync(p,s,'utf8');