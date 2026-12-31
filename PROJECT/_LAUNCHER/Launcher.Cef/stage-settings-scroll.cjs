const fs=require('fs'),s=fs.readFileSync(process.argv[2],'utf8'),live=process.argv[3],old=fs.readFileSync(live,'utf8');
const anchor="settings.className='nv-app-component-wrapper nested-tab-group-component';";
const begin=s.indexOf("settings.className='nv-app-component-wrapper nested-tab-group-component next-settings-scroll';");
const end=s.indexOf("document.head.append(settingsScrollStyle);",begin)+"document.head.append(settingsScrollStyle);".length;
if(begin<0||end<=begin)throw Error('Missing source settings patch');
const replacement=s.slice(begin,end);
if(old.includes(replacement)){console.log('LIVE_ALREADY_PATCHED');process.exit(0)}
if(old.split(anchor).length!==2)throw Error('Live source changed; refusing overwrite');
const next=old.replace(anchor,replacement);fs.writeFileSync(process.argv[4],next,'utf8');
console.log('LIVE_PATCH_ONLY',next.length-old.length);