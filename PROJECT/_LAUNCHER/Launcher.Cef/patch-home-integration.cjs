const fs=require('fs'),p=process.argv[2];let s=fs.readFileSync(p,'utf8');
function once(a,b){if(s.split(a).length!==2)throw Error('Unexpected shared source anchor: '+a.slice(0,90));s=s.replace(a,b)}
once("gameProfileLocales=require('./launcher-game-profile-locales.cjs');","gameProfileLocales=require('./launcher-game-profile-locales.cjs'),mountLauncherHome=require('./launcher-home.cjs'),homeCatalog=JSON.parse(fs.readFileSync(path.join(__dirname,'launcher-home-catalog.json'),'utf8').replace(/^\uFEFF/,''));");
once("('+createGameProfileClient.toString()+'))'","('+createGameProfileClient.toString()+'),('+mountLauncherHome.toString()+'),'+JSON.stringify(homeCatalog)+')'");
once("],mountGameProfiles,createGameProfileClient){", "],mountGameProfiles,createGameProfileClient,mountLauncherHome,homeCatalog){");
once("panel.replaceChildren(settings,profile,home,build);const marqueeRef=app.bootstrap(req(77970).w,home);","panel.replaceChildren(settings,profile,home,build);const homeHero=document.createElement('div');home.append(homeHero);const marqueeRef=app.bootstrap(req(77970).w,homeHero);");
once("marqueeRef.changeDetectorRef.detectChanges();}","marqueeRef.changeDetectorRef.detectChanges();homeView.paint();}const homeView=mountLauncherHome({home,hero:homeHero,initialCatalog:homeCatalog,client:createGameProfileClient(window.fetch.bind(window))});");
fs.writeFileSync(p,s,'utf8');