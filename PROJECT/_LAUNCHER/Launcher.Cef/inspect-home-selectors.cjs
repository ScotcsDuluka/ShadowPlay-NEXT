const fs=require('fs'),path=require('path'),dir=process.argv[2];
for(const n of fs.readdirSync(dir).filter(n=>n.endsWith('.js'))){
 const s=fs.readFileSync(path.join(dir,n),'utf8');
 const selectors=[...s.matchAll(/selectors:\s*\[\["([^"]+)"\]/g)].map(m=>m[1]).filter(x=>/home|recent|library|card|tile|marquee|app-grid/i.test(x));
 if(selectors.length)console.log(n,selectors.join(','));
}