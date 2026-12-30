'use strict';
// Preserve vendor bytes; adapt Gallery actions to the local authenticated IPC.
module.exports=function(add){
 // Both entry points must preserve the file name. The old directory-only
 // command closed the UI even when the host did not implement it.
 for (const [label,anchor,file,ns] of [
  ['selection','let ft=this.gallerySelection.fullFilename;const ht=ft.lastIndexOf(this.dirSeparator);','this.gallerySelection.fullFilename','I'],
  ['preview','let et=this.fullFilename;const St=this.osService.getDirSeparator(),Gt=et.lastIndexOf(St);','this.fullFilename','P']
 ]) {
  const reveal=`if(window.__CRIMSON_CONFIG__?.nativeStorageReal===true){
   const file=${file};
   if(!file||this.__nextRevealing)return;
   this.__nextRevealing=true;
   const failed=()=>{this.__nextRevealing=false;this.logger.error("Gallery file location unavailable")};
   const cmd={...${ns}.Ts.Common.Gallery.GetFileMetadata,method:"OpenFileLocation"};
   this.bridgeService.executeCommand(cmd,{file}).subscribe({
    next:r=>{if(!r?.opened)return failed();this.__nextRevealing=false;this.oscDisplayService.closeOSC();this.telemetryIgo.sendGalleryOpenedFileLocation()},
    error:failed,complete:()=>{this.__nextRevealing=false}
   });
   return;
  }`;
  add('native Gallery reveal '+label,anchor,reveal+anchor);
 }
 add('native Gallery nvfile compatibility resource bridge',
  'this.fileSrc=O.fg+et.fullFilename,this.fullFilename=et.fullFilename',
  'this.fileSrc=window.__CRIMSON_CONFIG__?.nativeStorageReal===!0?"/__crimson/gallery-media?file="+encodeURIComponent(et.fullFilename):O.fg+et.fullFilename,this.fullFilename=et.fullFilename');
 add('native Gallery honest video load failure',
  'loadFromDragNDrop(){if(this.logger.info("Loading via dragNdrop"),!this.galleryService.currentFileData)',
  'loadFromDragNDrop(){if(window.__CRIMSON_CONFIG__?.nativeStorageReal===!0){if(this.video?.__nvNativePlayback&&!this.video.__nvNativePlayback.failed&&!this.video.__nvNativePlayback.disposed)return;if(this.video?.__nvSegmentPlayback&&!this.video.__nvSegmentPlayback.failed&&!this.video.__nvSegmentPlayback.disposed)return;this.useDisplay=this.displayTypes.ERROR,this.isVideoPlayable=!1;return}if(this.logger.info("Loading via dragNdrop"),!this.galleryService.currentFileData)');

 // The original Preview polls the media time with no interval; native state is sampled.
 add("native Gallery playback clock avoids zero-delay polling",
  "this.trimmed&&this.video.currentTime>=et||!this.trimmed&&this.video.currentTime>=this.video.duration)&&this.pauseMedia()):this.pauseMedia()})}else this.pauseMedia()",
  "this.trimmed&&this.video.currentTime>=et||!this.trimmed&&this.video.currentTime>=this.video.duration)&&this.pauseMedia()):this.pauseMedia()},50)}else this.pauseMedia()");
  // Preserve the real native recent-view data across component destruction.
 // Only fetch thumbnail metadata for a changed file identity, never clear a
 // valid rendered list while the Windows inventory is still being refreshed.
 add('native Gallery recent identity from authentic inventory',
  'data:null,codecType:$.recents[Fe].codecType};ne.push(Qe)',
  'data:null,codecType:$.recents[Fe].codecType,__nextModifiedMs:$.recents[Fe].modifiedMs};ne.push(Qe)');
 add('native Gallery recent listing before thumbnail metadata',
  'this.logger.info("Viewing "+ne.length+" recent items");const Pe=[];',
  'this.logger.info("Viewing "+ne.length+" recent items");if(window.__CRIMSON_CONFIG__?.nativeStorageReal===!0)return(0,d.of)(!0);const Pe=[];');
 add('native Gallery RecentView retains authentic recent cache',
  'initializeRecent(Pt=0,jt=0){this.galleryService.getRecentData(Pt,this.recentItemsToDisplay)',
  'initializeRecent(Pt=0,jt=0){if(window.__CRIMSON_CONFIG__?.nativeStorageReal===!0){'+
  'const svc=this.galleryService,root=svc.galleryPath||"";let st=svc.__nextRecentState;if(!st||st.root!==root){st=svc.__nextRecentState={root,items:[],pending:new Map};this.recentList=[];this._selectedItem=void 0;this.selectedItemIndex=-1;this.chevronControl()}'+
  'const key=x=>JSON.stringify([x.fullFilename,x.__nextModifiedMs,x.fileSize]);const epoch=(this.__nextRecentEpoch||0)+1;this.__nextRecentEpoch=epoch;const active=()=>this.__nextRecentEpoch===epoch&&!this.destroy$.closed;'+
  'const render=items=>{if(!active())return;if(this.recentList.length===items.length&&this.recentList.every((x,n)=>x.item===items[n]))return;const previous=this._selectedItem?.fullFilename;let index=items.findIndex(x=>x.fullFilename===previous);if(index<0)index=items.length?Math.max(0,Math.min(jt,items.length-1)):-1;this._selectedItem=items[index];this.selectedItemIndex=index;this.recentList=items.map((item,n)=>({index:n,selected:n===index,element:void 0,item}));this.chevronControl()};'+
  'if(st.items.length)render(st.items);if(this.__nextRecentRequest)this.__nextRecentRequest.unsubscribe();'+
  'this.__nextRecentRequest=svc.getRecentData(0,this.recentItemsToDisplay).pipe((0,r.Q)(this.destroy$),(0,ve.o)(1)).subscribe({next:rows=>{if(!active())return;const old=new Map(st.items.map(x=>[key(x),x]));st.items=rows.map(x=>{const cached=x.__nextModifiedMs!=null&&old.get(key(x));if(cached){cached.index=x.index;return cached}return x});render(st.items);'+
  'const load=item=>{if(item.data||item.__nextMetaReady)return Promise.resolve();const k=key(item);let task=st.pending.get(k);if(!task){const result={...item,file:{...item.file}},size=item.codecType===M.m_A.H265?0:this.requestThumbnailSize;task=new Promise(resolve=>{svc.getRecentMetaData(result,size).pipe((0,ve.o)(1)).subscribe({next:ok=>resolve(ok?result:null),error:()=>resolve(null),complete:()=>resolve(null)})});st.pending.set(k,task);task.then(()=>{if(st.pending.get(k)===task)st.pending.delete(k)})}return task.then(result=>{if(result){const current=st.items.find(x=>key(x)===k);if(current){Object.assign(current,{data:result.data,duration:result.duration,date:result.date,fileSize:result.fileSize,audiotype:result.audiotype,__nextMetaReady:!!result.data||current.codecType===M.m_A.H265});if(active())this.recentList=this.recentList.slice()}}})};'+
  'const first=st.items.slice(0,this.recentItemsVisible),rest=st.items.slice(this.recentItemsVisible);Promise.all(first.map(load)).then(()=>{if(active())rest.forEach(load)})},error:err=>this.logger.info("Recent refresh unavailable; preserving last confirmed items",err)});return}this.galleryService.getRecentData(Pt,this.recentItemsToDisplay)');
 add('native Gallery cancels obsolete RecentView refresh on destroy',
  'ngOnDestroy(){this.dialogHelper.closeSnackBar(),this.destroy$.next(!0),this.destroy$.unsubscribe(),this.centerPaneCallback$&&this.centerPaneCallback$.unsubscribe()}initializeRecent',
  'ngOnDestroy(){this.__nextRecentEpoch=(this.__nextRecentEpoch||0)+1;this.__nextRecentRequest?.unsubscribe();this.dialogHelper.closeSnackBar(),this.destroy$.next(!0),this.destroy$.unsubscribe(),this.centerPaneCallback$&&this.centerPaneCallback$.unsubscribe()}initializeRecent');


 // Preserve native Gallery grid and its authentic item metadata across refresh.
 add("native Gallery tracks confirmed grid inventory",
  "getUsableData(A){this.logger.info(\"GetUsableData Dir: \",A);const me=this.buildPath(A);if(this.cacheService.useCacheData(me,!0))return this.logger.info(\"GetUsableData - Using cached data\")",
  "getUsableData(A){this.logger.info(\"GetUsableData Dir: \",A);const me=this.buildPath(A),__nextGridAttempt=window.__CRIMSON_CONFIG__?.nativeStorageReal===!0?(this.__nextGalleryGridResult={root:this.videoPath,folder:A,ok:!1}):null;if(this.cacheService.useCacheData(me,!0))return __nextGridAttempt&&(__nextGridAttempt.ok=!0),this.logger.info(\"GetUsableData - Using cached data\")");
 add("native Gallery validates inventory before replacing cached folder",
  "(0,r.T)(G=>{this.cacheService.resetCurrentPopFolder();const W=[],$=this.cacheService.getCurrentPopFolder();let le=0,Pe=0,Fe=0,At=0;",
  "(0,r.T)(G=>{if(__nextGridAttempt&&!Array.isArray(G?.ugc))throw Error(\"Invalid Gallery inventory\");const __nextPrior=__nextGridAttempt?new Map((this.cacheService.getCurrentPopFolder()||[]).filter(x=>x.folder===A&&x.__nextModifiedMs!=null).map(x=>[JSON.stringify([x.fullFilename,x.__nextModifiedMs,x.fileSize]),x])):null;this.cacheService.resetCurrentPopFolder();const W=[],$=this.cacheService.getCurrentPopFolder();let le=0,Pe=0,Fe=0,At=0;");
 add("native Gallery retains unchanged authentic grid thumbnails",
  "codecType:Le.codecType};$.push(Ve)",
  "codecType:Le.codecType,__nextModifiedMs:Le.modifiedMs};if(__nextPrior&&Le.modifiedMs!=null){const hit=__nextPrior.get(JSON.stringify([Ve.fullFilename,Ve.__nextModifiedMs,Ve.fileSize]));if(hit?.data){Object.assign(Ve,{data:hit.data,duration:hit.duration,audiotype:hit.audiotype,memeTop:hit.memeTop,memeBottom:hit.memeBottom});Ve.file.subtype=hit.file.subtype}}$.push(Ve)");
 add("native Gallery marks successful inventory after cache population",
  "this.cacheService.setFileCounts(this.fileCounts,me),!0}),(0,m.W)(G=>(this.logger.error(\"GetAppUGC failed with error: \",G)",
  "this.cacheService.setFileCounts(this.fileCounts,me),__nextGridAttempt&&(__nextGridAttempt.ok=!0),!0}),(0,m.W)(G=>(this.logger.error(\"GetAppUGC failed with error: \",G)");
 add("native Gallery hydrates current folder from original cache",
  "reloadItems(){this.logger.info(\"Event Capture: \"+this.currentDropdownSelection+\" Thumbnails IN\")",
  "__nextHydrateGalleryGrid(){if(window.__CRIMSON_CONFIG__?.nativeStorageReal!==!0||this.openFromSdk||this.highlightSummaryIsOpen)return!1;const svc=this.galleryService,cache=this.cacheService,folder=this.currentDropdownSelection;if(!folder||!cache?.folderCache)return!1;const path=svc.buildPath(folder),i=cache.folderCache.findIndex(x=>x.path===path),rows=cache.populatedFolder?.[i],counts=cache.folderData?.[i]?.counts;if(!rows?.length||!counts||counts.total!==rows.length||!rows.every(x=>x.folder===folder))return!1;svc.fileCounts=counts;this.processGalleryContent(rows);return!0}reloadItems(){this.logger.info(\"Event Capture: \"+this.currentDropdownSelection+\" Thumbnails IN\")");
 add("native Gallery hydrate grid when entering selected folder",
  "this.logger.info(\"Event Capture: \"+this.currentDropdownSelection+\" Thumbnails IN\"),this.galleryService.showFolderContents(this.currentDropdownSelection))}",
  "this.logger.info(\"Event Capture: \"+this.currentDropdownSelection+\" Thumbnails IN\"),this.__nextHydrateGalleryGrid(),this.galleryService.showFolderContents(this.currentDropdownSelection))}");
 add("native Gallery preserve visible same-folder grid during refresh",
  "this.update$&&this.update$.unsubscribe(),this.gallerySelection=void 0,this.originalItems=[],this.useItems=[],this.galleryItems=[],this.update$=this.galleryService.showFolderContents(this.currentDropdownSelection)",
  "this.update$&&this.update$.unsubscribe(),(window.__CRIMSON_CONFIG__?.nativeStorageReal===!0&&!this.openFromSdk&&!this.highlightSummaryIsOpen&&this.originalItems.length&&this.originalItems.every(x=>x.folder===this.currentDropdownSelection))||(this.gallerySelection=void 0,this.originalItems=[],this.useItems=[],this.galleryItems=[],this.__nextHydrateGalleryGrid()),this.update$=this.galleryService.showFolderContents(this.currentDropdownSelection)");
 add("native Gallery clear grid only when empty inventory is confirmed",
  "processGalleryContent(ft){this.hlPending=this.isHighlightInUGCPending(ft)",
  "processGalleryContent(ft){if(window.__CRIMSON_CONFIG__?.nativeStorageReal===!0&&!this.openFromSdk&&!this.highlightSummaryIsOpen){if(!Array.isArray(ft)||ft.some(x=>x.folder!==this.currentDropdownSelection))return;if(!ft.length){const result=this.galleryService.__nextGalleryGridResult;if(!result?.ok||result.folder!==this.currentDropdownSelection||result.root!==this.galleryService.videoPath)return;this.gallerySelection=void 0,this.originalItems=[],this.useItems=[],this.galleryItems=[]}}this.hlPending=this.isHighlightInUGCPending(ft)");

 // Native virtual grid: defer zero geometry until the actual view is visible.
 add("native virtual grid skips zero-sized initial layout","refresh(){if(!this.initialized)return;const E=this.element.nativeElement.offsetWidth;this.itemsPerRow=Math.floor(E/this.itemWidth),this.itemsPerRow*this.itemWidth+(this.itemsPerRow-1)*this.marginRight>E&&(this.itemsPerRow-=1),this.maxRows=Math.floor(this.element.nativeElement.offsetHeight/(this.itemHeight+this.marginBottom)),setTimeout(()=>{if(this.chunkFileMetadata)this.chunkFiles();","refresh(){if(!this.initialized)return;const E=this.element.nativeElement.offsetWidth;if(window.__CRIMSON_CONFIG__?.nativeStorageReal===!0){const k=this.__nextGeometry();if(!k){this.__nextGridGeometry=null;return}if(k!==this.__nextGridGeometry){this.__nextGridGeometry=k;this.scroller.checkViewportSize()}}this.itemsPerRow=Math.floor(E/this.itemWidth),this.itemsPerRow*this.itemWidth+(this.itemsPerRow-1)*this.marginRight>E&&(this.itemsPerRow-=1),window.__CRIMSON_CONFIG__?.nativeStorageReal===!0&&(this.itemsPerRow=Math.max(1,this.itemsPerRow)),this.maxRows=Math.floor(this.element.nativeElement.offsetHeight/(this.itemHeight+this.marginBottom)),setTimeout(()=>{if(window.__CRIMSON_CONFIG__?.nativeStorageReal===!0&&!this.initialized)return;if(this.chunkFileMetadata)this.chunkFiles();");
 add("native virtual grid observes real geometry","ngAfterViewInit(){this.initialized=!0;const E=this.scroller.elementScrolled().pipe((0,y.B)(250),(0,f.u)(!1)),g=this.scroller.elementScrolled().pipe((0,f.u)(!0));this.scrollingSub$=(0,S.h)(g,E).subscribe(B=>this.scrolling$.next(B));const R=this.element?.nativeElement?.querySelector(\".cdk-virtual-scroll-spacer\");setTimeout(()=>{this.renderer.appendChild(R,this.labelElement.nativeElement),this.refresh()},0)}ngOnDestroy(){this.scrollingSub$&&this.scrollingSub$.unsubscribe()}","__nextGeometry(){const e=this.element.nativeElement,v=this.viewportElement?.nativeElement;if(!e.offsetWidth||!e.offsetHeight||!v?.clientWidth||!v?.clientHeight)return null;return [e.offsetWidth,e.offsetHeight,v.clientWidth,v.clientHeight].join(\":\")}__nextObserveGrid(){if(window.__CRIMSON_CONFIG__?.nativeStorageReal!==!0||typeof ResizeObserver!==\"function\")return;const observe=()=>{const k=this.__nextGeometry();if(!k){this.__nextGridGeometry=null;return}if(this.initialized&&k!==this.__nextGridGeometry&&this.__nextGridFrame==null)this.__nextGridFrame=requestAnimationFrame(()=>{this.__nextGridFrame=null;if(this.initialized&&this.__nextGeometry()!==this.__nextGridGeometry)this.refresh()})};this.__nextGridObserver=new ResizeObserver(observe);this.__nextGridObserver.observe(this.element.nativeElement);if(this.viewportElement?.nativeElement)this.__nextGridObserver.observe(this.viewportElement.nativeElement)}ngAfterViewInit(){this.initialized=!0;const E=this.scroller.elementScrolled().pipe((0,y.B)(250),(0,f.u)(!1)),g=this.scroller.elementScrolled().pipe((0,f.u)(!0));this.scrollingSub$=(0,S.h)(g,E).subscribe(B=>this.scrolling$.next(B));const R=this.element?.nativeElement?.querySelector(\".cdk-virtual-scroll-spacer\");setTimeout(()=>{if(window.__CRIMSON_CONFIG__?.nativeStorageReal===!0&&!this.initialized)return;this.renderer.appendChild(R,this.labelElement.nativeElement),this.refresh()},0);this.__nextObserveGrid()}ngOnDestroy(){if(window.__CRIMSON_CONFIG__?.nativeStorageReal===!0){this.initialized=!1;this.__nextGridObserver?.disconnect();if(this.__nextGridFrame!=null)cancelAnimationFrame(this.__nextGridFrame);this.__nextGridFrame=null}this.scrollingSub$&&this.scrollingSub$.unsubscribe()}");

 // Warm authenticated Gallery inventory, not media players. Never move the active cache cursor.
 add("warm Gallery at original service initialization",
 'this.getFolders().pipe((0,a.M)(()=>{this.logger.info("Initialize complete")}))',
 'this.getFolders().pipe((0,a.M)(()=>{this.logger.info("Initialize complete"),this.__nextPrepareGallery()}))');
 add("background Gallery inventory and bounded OSC thumbnails",
 'pathChanged(){return this.logger.info("Re-initializing Gallery Service")',
 '__nextQueueGalleryRefresh(){if(window.__CRIMSON_CONFIG__?.nativeStorageReal!==!0||!this.videoPath)return;if(this.__nextWarmPending){this.__nextWarmNeedsRefresh=!0;return}clearTimeout(this.__nextWarmTimer);this.__nextWarmTimer=setTimeout(()=>this.__nextPrepareGallery(),100)}__nextForgetWarmFile(path){if(this.__nextWarmRoot===this.videoPath&&this.__nextWarmRows)for(const [folder,snap] of this.__nextWarmRows){if(snap.rows.some(x=>x.fullFilename===path))this.__nextWarmRows.delete(folder)}this.__nextWarmCRC=null;this.__nextQueueGalleryRefresh()}__nextPrepareGallery(){if(window.__CRIMSON_CONFIG__?.nativeStorageReal!==!0||!this.videoPath)return;const root=this.videoPath;if(this.__nextWarmRoot!==root){this.__nextWarmRoot=root;this.__nextWarmCRC=null;this.__nextWarmNeedsRefresh=!1;this.__nextWarmRows=new Map;this.__nextWarmGeneration=(this.__nextWarmGeneration||0)+1;clearTimeout(this.__nextWarmTimer);this.__nextWarmPending=null}if(this.__nextWarmPending)return;const gen=this.__nextWarmGeneration,alive=()=>this.videoPath===root&&this.__nextWarmGeneration===gen,call=(cmd,args)=>new Promise((resolve,reject)=>{this.bridgeService.executeCommand(cmd,args).subscribe({next:resolve,error:reject,complete:()=>resolve(null)})});const old=this.__nextWarmRows,priority=this.getLastUserSelectedFolder()||this.getWorkingFolder();const job=(async()=>{const crc=await call(D.Ts.Common.Gallery.GetFolderCRC,{directory:root});if(!alive()||!Number.isFinite(crc?.crc)||crc.truncated||this.__nextWarmCRC===crc.crc)return;const listing=await call(D.Ts.Common.Gallery.GetFolderListing,{directory:root,shouldGetOnlyNv:!0});if(!alive()||!Array.isArray(listing?.directories)||listing.truncated)return;const dirs=listing.directories.slice();dirs.sort((x,y)=>Number(y===priority)-Number(x===priority));let budget=24,complete=true,thumbWork=[];for(const folder of dirs){if(!alive())return;try{const dir=folder==="."?root:root+this.dirSeparator+folder,folderCRC=folder==="."?crc:await call(D.Ts.Common.Gallery.GetFolderCRC,{directory:dir}),prev=old.get(folder);if(!alive())return;if(prev&&Number.isFinite(folderCRC?.crc)&&!folderCRC.truncated&&prev.crc===folderCRC.crc){thumbWork.push([folder,prev]);continue}const response=await call(D.Ts.Common.Gallery.GetAppUGC,{appName:folder});if(!alive())return;if(!Array.isArray(response?.ugc)||response.truncated){complete=false;continue;}const byKey=new Map((prev?.rows||[]).map(x=>[JSON.stringify([x.fullFilename,x.__nextModifiedMs,x.fileSize]),x]));const counts={total:response.ugc.length,highlights:0,videos:0,instantReplays:0,images:0,highlightBreakDown:[]};const rows=response.ugc.map((x,index)=>{const path=x.path,sz=String(x.fileSizeKB),prior=byKey.get(JSON.stringify([path,x.modifiedMs,sz])),sub=x.fileSubType,type=x.fileType;if(type==="image")counts.images++;else if(sub==="Highlight")counts.highlights++;else if(sub==="InstantReplay")counts.instantReplays++;else counts.videos++;return {fullFilename:path,file:{name:path.slice(path.lastIndexOf(this.dirSeparator)+1),type,subtype:sub,source:x.fileSource,thumbnail:""},folder,index,duration:prior?.duration||x.duration,date:x.date,fileSize:sz,audiotype:prior?.audiotype||x.audiotype,hlName:x.highlightName,hlId:x.id,hlGroup:x.highlightGroupId,cancel:!1,data:prior?.data||null,codecType:x.codecType,__nextModifiedMs:x.modifiedMs}});const snapshot={rows,counts,crc:folderCRC?.truncated?null:folderCRC?.crc};this.__nextWarmRows.set(folder,snapshot);thumbWork.push([folder,snapshot])}catch{complete=false}}if(alive()&&complete){this.__nextWarmCRC=crc.crc;this.__nextWarmDirs=listing.directories.slice();for(const f of Array.from(this.__nextWarmRows.keys()))if(!dirs.includes(f))this.__nextWarmRows.delete(f)}for(const [folder,snapshot] of thumbWork){const limit=Math.min(budget,folder===priority?16:4);for(const row of snapshot.rows.slice(limit))row.data=null;for(const row of snapshot.rows.slice(0,limit)){if(!alive()||this.__nextWarmRows.get(folder)!==snapshot)return;if(row.data)continue;try{const meta=await call(D.Ts.Common.Gallery.GetFileMetadata,{file:row.fullFilename,width:116,height:116});if(alive()&&this.__nextWarmRows.get(folder)===snapshot&&meta?.thumbnail){row.data=meta.thumbnail;row.duration=meta.duration||row.duration;row.audiotype=meta.audiotype||row.audiotype}}catch{}}budget-=limit}})();this.__nextWarmPending=job;job.finally(()=>{if(!alive()||this.__nextWarmPending!==job)return;this.__nextWarmPending=null;clearTimeout(this.__nextWarmTimer);const retry=this.__nextWarmNeedsRefresh;this.__nextWarmNeedsRefresh=!1;this.__nextWarmTimer=setTimeout(()=>{if(alive())this.__nextPrepareGallery()},retry?100:15000)}).catch(()=>{})}pathChanged(){this.__nextWarmGeneration=(this.__nextWarmGeneration||0)+1;this.__nextWarmRoot=null;this.__nextWarmDirs=null;this.__nextWarmCRC=null;this.__nextWarmRows=new Map;this.__nextWarmPending=null;clearTimeout(this.__nextWarmTimer);return this.logger.info("Re-initializing Gallery Service")');
 add("Gallery seed immediate view from prepared original inventory",
 'initializeView(){this.logger.info("Event Capture: Folders IN")',
 '__nextShowPreparedGallery(){if(window.__CRIMSON_CONFIG__?.nativeStorageReal!==!0||this.highlightSummaryIsOpen||this.route.snapshot.params.callbackData)return;const svc=this.galleryService;if(svc.__nextWarmRoot!==svc.videoPath||!svc.directories?.length)return;const dirs=(svc.__nextWarmDirs||svc.directories).slice(),x=this.gfnInfoService.currentGameProfileName,h=this.nvCameraService.currentGameInfo?.drsProfileName?.replace(/[\\\\/:*?"<>|]/g," "),last=svc.getLastUserSelectedFolder(),candidate=this.getGameToUse(x,h,last),folder=(x||h)&&dirs.includes(candidate)?candidate:svc.getWorkingFolder();if(!folder||!svc.__nextWarmRows?.has(folder))return;if(svc.__nextWarmDirs)svc.topLevelCounts=dirs.map(folder=>({folder,totalCount:svc.__nextWarmRows.get(folder)?.counts.total??svc.topLevelCounts.find(x=>x.folder===folder)?.totalCount??0}));this.initializeDropdown(dirs);this.currentDropdownSelection=folder;this.dropdownIndex=this.dropdownFolders.indexOf(folder);this.__nextHydrateGalleryGrid();}initializeView(){this.logger.info("Event Capture: Folders IN")');
 add("hydrate before original gallery request",
 'this.menuItems[this.galleryService.activeFilter].active=!0),this.galleryService.getFolders().pipe',
 'this.menuItems[this.galleryService.activeFilter].active=!0),this.__nextShowPreparedGallery(),this.galleryService.getFolders().pipe');
 add("prepared inventory fallback when native folder cache not populated",
 'if(!rows?.length||!counts||counts.total!==rows.length||!rows.every(x=>x.folder===folder))return!1;svc.fileCounts=counts;this.processGalleryContent(rows);return!0',
 'if(!rows?.length||!counts||counts.total!==rows.length||!rows.every(x=>x.folder===folder)){const warm=svc.__nextWarmRoot===svc.videoPath&&svc.__nextWarmRows?.get(folder);if(!warm?.rows?.length)return!1;svc.fileCounts=warm.counts;this.processGalleryContent(warm.rows.map(x=>({...x,file:{...x.file}})));return!0}svc.fileCounts=counts;this.processGalleryContent(rows);return!0');
 add("carry prepared OSC metadata into original cache",
 'const hit=__nextPrior.get(JSON.stringify([Ve.fullFilename,Ve.__nextModifiedMs,Ve.fileSize]));if(hit?.data)',
 'const key=JSON.stringify([Ve.fullFilename,Ve.__nextModifiedMs,Ve.fileSize]),prior=__nextPrior.get(key),warm=this.__nextWarmRoot===this.videoPath&&this.__nextWarmRows?.get(A)?.rows?.find(x=>JSON.stringify([x.fullFilename,x.__nextModifiedMs,x.fileSize])===key),hit=prior?.data?prior:warm;if(hit?.data)');
 add("invalidate removed item from prepared gallery immediately",
 'this.logger.info("File deleted: ",$),this.cleanupLocalHighlightsListAfterDelete(A)',
 'this.logger.info("File deleted: ",$),this.__nextForgetWarmFile(A),this.cleanupLocalHighlightsListAfterDelete(A)');

 // Only display a friendly name: "." remains the actual root folder key.
 // The virtual grid counts only the 44/55px date headers and itemHeight+marginBottom.
 // Keep its separators visible, but out of layout so sticky date groups cannot drift over thumbnails.
 add("Gallery virtual grid separators keep exact row height",
  '.folder-divider[_ngcontent-%COMP%]{margin:1px;background-color:var(--nv-divider-bg-color)}',
  '.folder-divider[_ngcontent-%COMP%]{margin:1px;background-color:var(--nv-divider-bg-color)}igo-gallery .divider-pad[_ngcontent-%COMP%],igo-gallery .divider-pad-chunk[_ngcontent-%COMP%],igo-gallery .divider-sticky[_ngcontent-%COMP%]{box-sizing:content-box}igo-gallery .folder-divider[_ngcontent-%COMP%]{position:relative;height:0!important;min-height:0!important;margin:0!important;border:0!important;background:none;overflow:visible}igo-gallery .folder-divider[_ngcontent-%COMP%]::after{content:\\"\\";position:absolute;top:0;left:0;right:0;border-top:1px solid var(--mat-divider-color,var(--nv-divider-bg-color));pointer-events:none}igo-gallery .divider-pad[_ngcontent-%COMP%]~.folder-divider[_ngcontent-%COMP%]::after,igo-gallery .divider-pad-chunk[_ngcontent-%COMP%]~.folder-divider[_ngcontent-%COMP%]::after{top:-1px}');
 add("Gallery ROOT folder display label",
  'this.dropdownInput.push(`${ht[Je]} (${rt})`),this.dropdownFolders.push(ht[Je])',
  'this.dropdownInput.push(`${window.__CRIMSON_CONFIG__?.nativeStorageReal===!0&&ht[Je]==="."?"ROOT":ht[Je]} (${rt})`),this.dropdownFolders.push(ht[Je])');
 // Preserve the same display alias on every count-update path, not only initial dropdown construction.
 add("Gallery ROOT dropdown label after folder switch",
  'this.dropdownInput[ht]=`${ft} (${Ht})`',
  'this.dropdownInput[ht]=`${window.__CRIMSON_CONFIG__?.nativeStorageReal===!0&&ft==="."?"ROOT":ft} (${Ht})`');
 add("Gallery ROOT dropdown label after optimistic deletion",
  'this.dropdownInput[Zt]=`${Lt.folder} (${fn})`',
  'this.dropdownInput[Zt]=`${window.__CRIMSON_CONFIG__?.nativeStorageReal===!0&&Lt.folder==="."?"ROOT":Lt.folder} (${fn})`');
 add("Gallery ROOT dropdown label after count refresh",
  'this.dropdownInput[Lt]=`${qe.folder} (${this.openFromSdk?this.galleryItems.length:qe.totalCount||0})`',
  'this.dropdownInput[Lt]=`${window.__CRIMSON_CONFIG__?.nativeStorageReal===!0&&qe.folder==="."?"ROOT":qe.folder} (${this.openFromSdk?this.galleryItems.length:qe.totalCount||0})`');
 add("Gallery Recent uses actual group identity",
  'folder:$e,index:Fe,duration:$.recents[Fe].duration',
  'folder:window.__CRIMSON_CONFIG__?.nativeStorageReal===!0?($.recents[Fe].DRSProfileName??$e):$e,index:Fe,duration:$.recents[Fe].duration');
 add("Gallery ROOT preview description",
  'else this.description=et.folder;this.fileSize=',
  'else this.description=window.__CRIMSON_CONFIG__?.nativeStorageReal===!0&&et.folder==="."?"ROOT":et.folder;this.fileSize=');
 add("Gallery background refresh on actual capture saved",
  'eventCaptureSaved(A){const me=A.captureSaved.ugc.fileSource',
  'eventCaptureSaved(A){this.__nextQueueGalleryRefresh();const me=A.captureSaved.ugc.fileSource');
 add("Gallery background refresh and root identity on actual deletion",
  'eventUGCDeleted(A){const me=A.ugcDeleted.ugc,ne=me.path;',
  'eventUGCDeleted(A){this.__nextForgetWarmFile(A.ugcDeleted.ugc.path);const me=A.ugcDeleted.ugc,ne=me.path;');
 add("Gallery deletion uses real folder identity",
  'const $=W.slice(G+1);this.getFolders().subscribe(()=>this.updateRecentList())',
  'const $=window.__CRIMSON_CONFIG__?.nativeStorageReal===!0?(me.DRSProfileName??W.slice(G+1)):W.slice(G+1);this.getFolders().subscribe(()=>this.updateRecentList())');
};