const fs=require('fs'),p=process.argv[2];
for(const f of ['desktop-home-preview.cjs','desktop-launcher-preview.cjs','launcher-game-profiles.cjs','package-desktop.cjs']){
 const s=fs.readFileSync(p+'/'+f,'utf8');console.log(f,'start=',JSON.stringify(s.slice(0,250)));
 for(const k of ['Grid','Card','Trail','recent','marqueeRef','nv-app-card']){const i=s.indexOf(k);if(i>=0)console.log(k,s.slice(Math.max(0,i-90),i+280).replace(/[\r\n]+/g,' '))}
}
const b=fs.readFileSync(p+'/www/588.30ba9be69043751f.js','utf8');for(const k of ['selectors:[["nv-app-card"]]','selectors:[["nv-app-program-tile"]]']){const i=b.indexOf(k);console.log(k,b.slice(i,i+1700))}