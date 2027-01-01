'use strict';
// One renderer-side validation contract for native scoped announcement DTO.
function createAnnouncementPolicy(t){
 const buttonKeys={'bt.learnmore':'BT.LearnMore','bt.learn_more':'BT.LearnMore','bt.open':'BT.Open','bt.register':'BT.Register','bt.apply':'BT.Apply','bt.open_overlay':'BT.Open_Overlay','bt.openoverlay':'BT.Open_Overlay'};
 const buttonKey=value=>value===true?'BT.LearnMore':typeof value==='string'&&Object.prototype.hasOwnProperty.call(buttonKeys,value.toLowerCase())?buttonKeys[value.toLowerCase()]:'';
 const buttonLabel=key=>{const label=key&&t(key);return typeof label==='string'&&label!==key&&label.trim()?label:'';};
 const fnKey=s=>typeof s==='string'&&s.toLowerCase()==='fn.open_overlay'?'FN.Open_Overlay':'';
 const safeLink=s=>{if(typeof s!=='string'||!s||s.length>500||/[^\x21-\x7e]|["\\<>]|%(?:0[0-9a-f]|1[0-9a-f]|7f)/i.test(s)||!/^https?:\/\//i.test(s))return false;try{const u=new URL(s),h=u.hostname.toLowerCase(),labels=h.split('.'),tld=labels.at(-1);return !u.username&&!u.password&&!u.port&&labels.length>1&&h.length<=253&&/^[a-z]{2,}$/.test(tld)&&!['localhost','local','internal','lan','test','invalid','example','onion','home','corp'].includes(tld)&&labels.every(l=>/^[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?$/.test(l));}catch(_){return false;}};
 function safeImage(raw,allowInline=false){if(allowInline&&typeof raw==='string'&&raw.length<=175000&&/^data:image\/(?:png|jpeg|webp);base64,[A-Za-z0-9+/]+={0,2}$/.test(raw))return raw;if(typeof raw!=='string'||raw.length>500)return '';if(/^\/__next_announcement_image\/[0-9a-f]{32}$/.test(raw))return raw;if(raw.toLowerCase()==='fn.bg_registercbt1'||raw==='assets/img/next-cbt1.png')return 'assets/img/next-cbt1.png';try{
  const u=new URL(raw);if(u.protocol!=='https:'||u.username||u.password||u.port||u.hash)return '';
  if(u.hostname==='drive.google.com'){
   const id=u.pathname.match(/^\/file\/d\/([A-Za-z0-9_-]{10,150})\/view$/)?.[1]||u.searchParams.get('id');
   if(!/^[A-Za-z0-9_-]{10,150}$/.test(id||''))return '';
   if(/^\/file\/d\//.test(u.pathname)||['/thumbnail','/uc'].includes(u.pathname))return 'https://drive.google.com/thumbnail?id='+id+'&sz=w1600';
  }
  if(u.hostname==='lh3.googleusercontent.com'&&/^\/d\/[A-Za-z0-9_-]{10,150}$/.test(u.pathname)&&!u.search)return u.href;
  if(u.hostname==='shadowplay-next.pages.dev'&&/^\/assets\/(?:[A-Za-z0-9_-]+\/)*[A-Za-z0-9_-]+\.(?:png|jpg|jpeg|webp)$/i.test(u.pathname)&&!u.search)return u.href;
 }catch(_){}return '';}
 const textValue=(s,n)=>typeof s==='string'&&s.trim()&&s.length<=n?s.trim():'';
 const escapeText=s=>s.replace(/[&<>"']/g,c=>({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;'}[c]));

return {buttonKey,buttonLabel,fnKey,safeLink,safeImage,textValue,escapeText};
}
module.exports=createAnnouncementPolicy;
