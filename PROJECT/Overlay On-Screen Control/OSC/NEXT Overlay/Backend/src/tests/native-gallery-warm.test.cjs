
'use strict';
const assert=require('node:assert/strict'),path=require('node:path');
const r=process.argv[2], edits=[];
require(path.join(r,'Backend/src/Module/NativeUI/native-gallery-contract.cjs'))((n,f,t)=>edits.push({n,f,t}));
const warm=edits.find(x=>x.n==='background Gallery inventory and bounded OSC thumbnails').t.split('pathChanged(){')[0];
const C=new Function('D','return class { '+warm+' }')({Ts:{Common:{Gallery:{GetFolderCRC:'crc',GetFolderListing:'folders',GetAppUGC:'ugc',GetFileMetadata:'meta'}}}});
global.window={__CRIMSON_CONFIG__:{nativeStorageReal:true}};
let crc=1,files=[{path:'C:/Gallery/A/one.mp4',fileSizeKB:12,modifiedMs:1,fileType:'video',fileSubType:'Normal'},{path:'C:/Gallery/A/two.png',fileSizeKB:9,modifiedMs:2,fileType:'image',fileSubType:'Normal'}],calls=[];
const svc=new C;
Object.assign(svc,{videoPath:'C:/Gallery',directories:['A'],dirSeparator:'/',getLastUserSelectedFolder:()=>'',getWorkingFolder:()=> 'A',bridgeService:{executeCommand(cmd,args){calls.push([cmd,args]);return{subscribe(o){queueMicrotask(()=>{o.next(cmd==='crc'?{crc}:cmd==='folders'?{directories:['A']}:cmd==='ugc'?{ugc:files}:{thumbnail:'osc:'+args.file,duration:8});o.complete()})}}}}});
const run=async()=>{svc.__nextPrepareGallery();await svc.__nextWarmPending;await Promise.resolve();clearTimeout(svc.__nextWarmTimer)};
(async()=>{
await run();assert.equal(svc.__nextWarmRows.get('A').rows.length,2);assert.equal(svc.__nextWarmRows.get('A').rows[0].data,'osc:'+files[0].path);assert.equal(svc.__nextWarmRows.get('A').counts.videos,1);assert.equal(svc.__nextWarmRows.get('A').counts.images,1);assert.equal(calls.filter(x=>x[0]==='meta').length,2);
calls=[];await run();assert.deepEqual(calls.map(x=>x[0]),['crc'],'no recreation when inventory unchanged');
files=[{...files[0]},{...files[1],modifiedMs:3}];crc++;calls=[];await run();assert.equal(calls.filter(x=>x[0]==='meta').length,1,'only changed identity fetches thumbnail');
const show=edits.find(x=>x.n==='Gallery seed immediate view from prepared original inventory').t.split('initializeView(){')[0], V=new Function('return class { '+show+' }')();const v=new V;let hydrated=0;
Object.assign(v,{galleryService:svc,route:{snapshot:{params:{}}},gfnInfoService:{currentGameProfileName:''},nvCameraService:{},getGameToUse:(x,h,last)=>last||h||x,initializeDropdown(dirs){this.dropdownFolders=dirs},__nextHydrateGalleryGrid(){hydrated++}});
v.__nextShowPreparedGallery();assert.equal(hydrated,1);assert.equal(v.currentDropdownSelection,'A');
console.log('PASS: startup warm, original thumbnail provider, unchanged CRC no work, modified-only metadata, immediate prepared view');
})().catch(e=>{console.error(e);process.exitCode=1});
