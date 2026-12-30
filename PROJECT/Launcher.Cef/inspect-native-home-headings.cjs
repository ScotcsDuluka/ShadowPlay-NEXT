const fs=require('fs'),p=process.argv[2],s=fs.readFileSync(p+'/www/588.30ba9be69043751f.js','utf8');
const loc=JSON.parse(fs.readFileSync(p+'/www/assets/i18n/en_US.json','utf8').replace(/^\uFEFF/,''));
console.log('layout',JSON.stringify(loc.layout,null,2).slice(0,13000));
for(const key of ['programsTitle','appsTitle','programsSectionTitle','sectionItems','layout.programs','layout.apps','layout.home']){let i=s.indexOf(key);if(i>=0)console.log(key,s.slice(Math.max(0,i-160),i+330))}