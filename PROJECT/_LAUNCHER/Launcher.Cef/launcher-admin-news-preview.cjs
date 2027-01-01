'use strict';
// Read-only presentation model. No account authority, catalog mutation,
// native bridge, or Overlay actions belong here. The trusted server bridge
// must authorize each list and preview operation independently.
function createAdminNewsPreview({loadChannels,loadNews,onChange=()=>{}}){
 let session=0,request=0,enabled=false,channels=[],selected='',news=null,pending=false,error='';
 const snapshot=()=>({enabled,channels:channels.map(x=>({...x})),selected,news,pending,error});
 const emit=()=>onChange(snapshot());
 function close(){session++;request++;enabled=false;channels=[];selected='';news=null;pending=false;error='';emit();}
 async function select(id){
  if(!enabled||!channels.some(x=>x.id===id))return false;
  const mine=++request,owner=session;selected=id;news=null;pending=true;error='';emit();
  try{
   const data=await loadNews(id);
   if(mine!==request||owner!==session)return false;
   if(data?.ok!==true||data?.authorized!==true||data?.role!=='owner'||data?.channel!==id||!Array.isArray(data.items)){close();return false;}
   // Render text only until the normal announcement sanitizer is connected.
   news=data.items.slice(0,8).filter(x=>x&&typeof x.title==='string').map(x=>({title:x.title.slice(0,160),body:typeof x.body==='string'?x.body.slice(0,500):''}));
   return true;
  }catch(_){if(mine===request&&owner===session){news=null;error='News unavailable';}return false;}
  finally{if(mine===request&&owner===session){pending=false;emit();}}
 }
 async function open(){
  close();const owner=session;
  try{
   const data=await loadChannels();
   if(owner!==session)return false;
   if(data?.ok!==true||data?.authorized!==true||data?.role!=='owner'||!Array.isArray(data.channels))return false;
   const seen=new Set();channels=data.channels.filter(x=>x&&typeof x.id==='string'&&/^[a-zA-Z0-9_-]{1,32}$/.test(x.id)&&typeof x.title==='string'&&!seen.has(x.id)&&seen.add(x.id)).map(x=>({id:x.id,title:x.title.slice(0,80)}));
   enabled=true;emit();return true;
  }catch(_){if(owner===session)close();return false;}
 }
 return {open,select,close,snapshot};
}
module.exports=createAdminNewsPreview;
// Mount only after a trusted native bridge has checked the account. Keep the
// separate preview outside the Build page; never reuse its install controls.
function mountAdminNewsPreview({host,loadChannels,loadNews}){
 const doc=host.ownerDocument;
 const section=doc.createElement('section');section.hidden=true;
 const heading=doc.createElement('h3');heading.className='font-sub2';heading.textContent='Dev Mode - News Preview';
 const picker=doc.createElement('select');picker.setAttribute('aria-label','Preview channel');
 const status=doc.createElement('p');status.className='font-body2';status.setAttribute('aria-live','polite');
 const list=doc.createElement('div');
 section.append(heading,picker,status,list);host.append(section);
 const model=createAdminNewsPreview({loadChannels,loadNews,onChange(s){
  section.hidden=!s.enabled;
  picker.replaceChildren(...[ {id:'',title:'Select Channel'},...s.channels ].map(x=>{const e=doc.createElement('option');e.value=x.id;e.textContent=x.title;return e;}));
  picker.value=s.selected;picker.disabled=s.pending;
  status.textContent=s.pending?'Loading announcements...':s.error||(!s.selected?'':!s.news?.length?'No announcements':'');
  list.replaceChildren(...(s.news||[]).map(x=>{const row=doc.createElement('article'),title=doc.createElement('h4'),body=doc.createElement('p');title.textContent=x.title;body.textContent=x.body;row.append(title,body);return row;}));
 }});
 picker.addEventListener('change',()=>{if(picker.value)void model.select(picker.value);});
 return {open:model.open,close:model.close,destroy(){model.close();section.remove();}};
}
module.exports.mountAdminNewsPreview=mountAdminNewsPreview;