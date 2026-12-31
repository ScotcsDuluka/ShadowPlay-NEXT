
'use strict';
const assert=require('node:assert/strict'),path=require('node:path');
const edits=[];require(path.join(process.argv[2],'Backend/src/Module/NativeUI/native-gallery-contract.cjs'))((n,f,t)=>edits.push({n,f,t}));
global.window={__CRIMSON_CONFIG__:{nativeStorageReal:true}};
const find=n=>edits.find(x=>x.n===n).t;
const warm=find('background Gallery inventory and bounded OSC thumbnails').split('pathChanged(){')[0];
const D={Ts:{Common:{Gallery:{GetFolderCRC:'crc',GetFolderListing:'folders',GetAppUGC:'ugc',GetFileMetadata:'meta'}}}};
const C=new Function('D','return class { '+warm+' }')(D),svc=new C;
let crcs={root:1,A:2,B:3},calls=[];
let files={'.':[{path:'R:/root.mp4',fileSizeKB:10,modifiedMs:1,fileType:'video',fileSubType:'Normal'}],A:[{path:'R:/A/one.mp4',fileSizeKB:11,modifiedMs:1,fileType:'video',fileSubType:'Normal'}],B:[{path:'R:/B/two.png',fileSizeKB:12,modifiedMs:1,fileType:'image',fileSubType:'Normal'}]};
Object.assign(svc,{videoPath:'R:',directories:['.','A','B'],dirSeparator:'/',getLastUserSelectedFolder:()=>'.',getWorkingFolder:()=>'.',bridgeService:{executeCommand(cmd,args){calls.push([cmd,args]);return {subscribe(o){queueMicrotask(()=>{if(cmd==='crc')o.next({crc:crcs[args.directory==='R:'?'root':args.directory.slice(3)]});else if(cmd==='folders')o.next({directories:['.','A','B']});else if(cmd==='ugc')o.next({ugc:files[args.appName]});else o.next({thumbnail:'osc:'+args.file,duration:1});o.complete()})}}}}});
const run=async()=>{svc.__nextPrepareGallery();await svc.__nextWarmPending;await Promise.resolve();clearTimeout(svc.__nextWarmTimer)};
(async()=>{
await run();assert.equal(svc.__nextWarmRows.size,3);
assert(calls.findIndex(x=>x[0]==='meta')>calls.map(x=>x[0]).lastIndexOf('ugc'),'all groups inventoried before thumbnail work');
const stable=svc.__nextWarmRows.get('B');calls=[];crcs.root++;crcs.A++;files.A=[{...files.A[0],modifiedMs:2}];await run();
assert(!calls.some(x=>x[0]==='ugc'&&x[1].appName==='B'),'unchanged group never rebuilt');assert.strictEqual(svc.__nextWarmRows.get('B'),stable);assert.equal(calls.filter(x=>x[0]==='meta').length,1);
const fn=new Function('ht','Je','rt',find('Gallery ROOT folder display label'));
let state={dropdownInput:[],dropdownFolders:[]};fn.call(state,['.','A'],0,3);fn.call(state,['.','A'],1,5);assert.deepEqual(state.dropdownInput,['ROOT (3)','A (5)']);assert.deepEqual(state.dropdownFolders,['.','A']);
const labelCases=[
 ['Gallery ROOT dropdown label after folder switch',['ht','ft','Ht'],(key,count)=>[0,key,count]],
 ['Gallery ROOT dropdown label after optimistic deletion',['Zt','Lt','fn'],(key,count)=>[0,{folder:key},count]],
 ['Gallery ROOT dropdown label after count refresh',['Lt','qe'],(key,count)=>[0,{folder:key,totalCount:count}]]
];
for(const [name,args,values] of labelCases){
 const update=new Function(...args,find(name));
 for(const [key,label] of [['.','ROOT'],['A','A'],['NVIDIA\\Desktop','NVIDIA\\Desktop']]){
  state={dropdownInput:['old'],dropdownFolders:[key],openFromSdk:false};
  update.call(state,...values(key,24));assert.deepEqual(state.dropdownInput,[label+' (24)'],name);assert.deepEqual(state.dropdownFolders,[key],name+' must preserve path identity');
 }
}
window.__CRIMSON_CONFIG__.nativeStorageReal=false;
state={dropdownInput:['old'],dropdownFolders:['.']};new Function('ht','ft','Ht',find(labelCases[0][0])).call(state,0,'.',3);assert.deepEqual(state.dropdownInput,['. (3)'],'non-native mode unchanged');
window.__CRIMSON_CONFIG__.nativeStorageReal=true;
svc.__nextForgetWarmFile('R:/A/one.mp4');clearTimeout(svc.__nextWarmTimer);assert(!svc.__nextWarmRows.has('A'));assert(svc.__nextWarmRows.has('B'));
console.log('PASS: ROOT label preserves key, all folders list before thumbnails, only changed group/file refresh, delete invalidates one group');
})().catch(e=>{console.error(e);process.exitCode=1})
