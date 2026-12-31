
'use strict';
// New account flows use original Launcher Material shell. The local account owner is the only token/session authority.
module.exports=function mountLauncherAccount({req,ng,inj,app,t,rpc,request,accountInputStyles,icons,titleInstance,desktop,getCbtPublicStatus,openCbt,onOwnerChanged,onLogout,onMembershipEvidence}){
 const dialog=req(26537),nativeButton=req(47973).iV,nativeInput=req(50599).fg;
 let media={avatar:'',banner:''},mediaKey='',mediaGeneration=0,mediaInFlight=false,mediaLast=0;let motionUrl='',motionInFlight=false,motionLast=0,motionGeneration=0,motionKey='',motionFailed=false,motionTrimmed=false,motionVideo=null,mouseInput=true;document.addEventListener('pointerdown',()=>{mouseInput=true},true);document.addEventListener('keydown',e=>{if(e.key==='Tab'||e.key==='Enter'||e.key===' ')mouseInput=false},true);let active=null,statusTimer=null,toolbarBusy=false,owner={enabled:false,state:'unavailable',verified:false},lastVerifiedOwner=null,ownerRetryTimer=null,ownerRetryCount=0;
 const th=()=>String(document.documentElement.lang||'').toLowerCase().startsWith('th');
 const language=()=>{const x=String(document.documentElement.lang||'en').slice(0,2).toLowerCase();return ['th','en','ja','ru','uk'].includes(x)?x:'en'};
 const words={ reconnect:['Reconnect','\u0e40\u0e0a\u0e37\u0e48\u0e2d\u0e21\u0e15\u0e48\u0e2d\u0e43\u0e2b\u0e21\u0e48'],containerUnavailable:['NEXT Container is unavailable for this Launcher. Start or reconnect the correct Container, then try again. Sign-in is disabled until it is connected.','NEXT Container \u0e22\u0e31\u0e07\u0e44\u0e21\u0e48\u0e40\u0e0a\u0e37\u0e48\u0e2d\u0e21\u0e15\u0e48\u0e2d \u0e01\u0e23\u0e38\u0e13\u0e32\u0e40\u0e0a\u0e37\u0e48\u0e2d\u0e21\u0e15\u0e48\u0e2d\u0e43\u0e2b\u0e21\u0e48'] ,
  title:['Duluka Account','Duluka Account'], login:['Log in','เข้าสู่ระบบ'], forgot:['Forgot password','ลืมรหัสผ่าน'],register:['Create account','สร้างบัญชี'],profile:['Your account','บัญชีของคุณ'],waiting:['Waiting for sign-in','กำลังรอเข้าสู่ระบบ'],
  user:['Username or email','ชื่อผู้ใช้หรืออีเมล'],email:['Email','อีเมล'],password:['Password','รหัสผ่าน'],createUser:['Username','ชื่อผู้ใช้'],confirm:['Confirm password','ยืนยันรหัสผ่าน'],birth:['Date of birth','วันเกิด'],show:['Show password','แสดงรหัสผ่าน'],hide:['Hide password','ซ่อนรหัสผ่าน'],
  same:['Use the same account as Duluka Studio and Community.','ใช้บัญชีเดียวกับ Duluka Studio และ Community'], recovery:['Enter the username or email linked to your account.','กรอกชื่อผู้ใช้หรืออีเมลที่ผูกกับบัญชี'],notReady:['Account connection unavailable. Continue securely in your browser.','ระบบบัญชีใน Launcher ยังไม่พร้อม กรุณาดำเนินการผ่านเบราว์เซอร์'],
  error:['Could not complete the request. Try again.','ดำเนินการไม่สำเร็จ กรุณาลองใหม่'],sent:['If this account has an email, a reset link may be sent.','หากบัญชีนี้มีอีเมลที่ผูกไว้ ระบบจะส่งลิงก์กู้คืนให้'],browser:['Continue in browser','เข้าสู่ระบบผ่านเบราว์เซอร์'],browserRegister:['Continue registration in Studio','สร้างบัญชีต่อใน Studio'],browserRecovery:['Recover in browser','กู้บัญชีผ่านเบราว์เซอร์'],browserNoReturn:['Studio opened. Automatic return is not available yet.','เปิด Studio แล้ว แต่การกลับเข้า Launcher อัตโนมัติยังไม่พร้อม'],cancel:['Cancel','ยกเลิก'],retry:['Send link again','ส่งลิงก์อีกครั้ง'],back:['Back','ย้อนกลับ'],send:['Send reset link','ส่งลิงก์กู้รหัสผ่าน'],logout:['Log out','ออกจากระบบ'],
  accountSource:['Profile source','แหล่งข้อมูลโปรไฟล์'],communityProfile:['Community profile','โปรไฟล์ Community'],basicAccount:['Duluka Account','บัญชี Duluka'],memberSince:['Member since','สมาชิกตั้งแต่'],cbtStatus:['CBT1 status','สถานะ CBT1'],accessGranted:['Access granted','ได้รับสิทธิ์ทดสอบ'],pending:['Pending','รอพิจารณา'],approved:['Approved','อนุมัติแล้ว'],waitlist:['Waitlist','รายชื่อสำรอง'],rejected:['Not approved','ไม่ได้รับอนุมัติ'],not_applied:['Not applied','ยังไม่ได้สมัคร'],checking:['Checking…','กำลังตรวจสอบ…'],unavailable:['Not available','ไม่พร้อมใช้งาน'],applyCbt:['Apply for CBT1','สมัคร CBT1'],close:['Close','ปิด'],verifyCode:['Verification code','รหัสยืนยัน'],compareCode:['Only approve if this code matches Studio.','อนุมัติเฉพาะเมื่อรหัสนี้ตรงกับ Studio'],providers:['Or continue with','หรือเข้าสู่ระบบด้วย'],wait:['Complete the authorization in your browser.','ดำเนินการเข้าสู่ระบบในเบราว์เซอร์'],regNote:['Registration requires email verification, age eligibility and the current terms. Studio handles the verification securely.','การสมัครต้องยืนยันอีเมล อายุ และเงื่อนไขปัจจุบัน ดำเนินการอย่างปลอดภัยใน Studio'],notVerified:['Account not verified.','บัญชียังไม่ได้รับการยืนยัน'],setupRequired:['Complete the account setup using the official account portal.','ดำเนินการตั้งค่าบัญชีใน Duluka Account ให้เสร็จสมบูรณ์']
 };
 const codeOf=r=>typeof r?.body?.userCode==='string'&&/^[A-Z0-9]{8}$/.test(r.body.userCode)?r.body.userCode:'';
 const w=k=>(words[k]||[k,k])[th()?1:0];
 let rpcTail=Promise.resolve();const requestOwner=(action,payload={})=>{const result=rpcTail.then(()=>new Promise(resolve=>rpc('LAUNCHER_ACCOUNT_COMMAND',raw=>{try{const r=JSON.parse(raw);resolve(r&&typeof r==='object'?r:{ok:false})}catch(_){resolve({ok:false})}},()=>resolve({ok:false}),{action,payload})));rpcTail=result.catch(()=>{});return result};
 const presentation=()=>signed(owner)?owner.profile.profile||{}:{};
 function applyMedia(){
  const top=document.querySelector('.app-bar button.user-info'),avatar=top?.querySelector('.avatar-img');
  const set=(el,key,value)=>{if(!el)return;el.classList.toggle(key,!!value);if(value)el.style.setProperty('--next-account-image','url("'+value+'")');else el.style.removeProperty('--next-account-image')};
  if(top){set(top,'next-topbar-banner',lastVerifiedOwner?media.banner:'');set(avatar,'next-topbar-avatar',lastVerifiedOwner?media.avatar:'')}
  const card=document.querySelector('next-native-account-modal .next-profile-card');
  if(card){set(card.querySelector('.next-profile-avatar'),'next-profile-avatar-media',media.avatar);set(card.querySelector('.next-profile-banner'),'next-profile-banner-media',media.banner)}if(motionUrl)applyMotion()
 }
 function clearMotion(){motionGeneration++;motionInFlight=false;motionLast=0;motionKey='';motionFailed=false;motionTrimmed=false;if(motionVideo){motionVideo.pause();motionVideo.remove();motionVideo.removeAttribute('src');motionVideo.load();motionVideo=null}if(motionUrl){URL.revokeObjectURL(motionUrl);motionUrl=''}}
 function applyMotion(){
  let settings=signed(owner)?presentation().bannerMotion:null;if(settings&&motionTrimmed)settings={...settings,start:0,end:Math.max(0,Number(settings.end)-Number(settings.start))};
  const modal=document.querySelector('next-native-account-modal .next-profile-banner');const top=document.querySelector('.app-bar button.user-info');const target=modal&&modal.offsetWidth>0?modal:top;
  if(!target||motionFailed||!motionUrl||!settings?.enabled||!settings.autoplay||window.matchMedia('(prefers-reduced-motion: reduce)').matches){motionVideo?.pause();return}
  let v=motionVideo;if(!v){v=document.createElement('video');motionVideo=v;v.className='next-profile-motion';v.dataset.motionUrl=motionUrl;v.muted=true;v.defaultMuted=true;v.playsInline=true;v.preload='auto';v.loop=false;v.setAttribute('aria-hidden','true');v.setAttribute('tabindex','-1');v.disablePictureInPicture=true;v.style.objectPosition=(50+Number(settings.x||0)*50)+'% '+(50+Number(settings.y||0)*50)+'%';v.style.transform='scale('+Math.max(1,Math.min(3,Number(settings.zoom)||1))+')';
   const start=()=>Math.max(0,Math.min(Number(settings.start)||0,Number.isFinite(v.duration)?v.duration:120));const end=()=>Math.min(Number(settings.end)||v.duration,v.duration);
   const update=()=>{if(document.hidden||!v.isConnected){v.pause();return}if(v.currentTime>=end()&&settings.loop)v.currentTime=start();if(v.currentTime<end()||settings.loop)v.play().catch(()=>{})};
   v.addEventListener('loadedmetadata',()=>{v.playbackRate=Math.max(.5,Math.min(2,Number(settings.speed)||1));v.currentTime=start();update()},{once:true});
   v.addEventListener('playing',()=>v.classList.add('next-motion-playing'));v.addEventListener('timeupdate',()=>{if(v.currentTime>=end()){if(settings.loop){v.currentTime=start();update()}else v.pause()}});v.addEventListener('ended',()=>{if(settings.loop){v.currentTime=start();update()}});v.addEventListener('error',()=>{motionFailed=true;v.pause();v.remove();motionVideo=null},{once:true});v._updateMotion=update;v.src=motionUrl;
  }
  v.classList.toggle('next-top-motion',target===top);if(v.parentElement!==target){target.prepend(v);if(v.readyState>=2&&v.videoWidth)v.classList.add('next-motion-playing')}v._updateMotion?.()
 }
 document.addEventListener('visibilitychange',applyMotion);
 async function syncMotion(s){if(!signed(s)){clearMotion();return}const m=s.profile.profile||{},cfg=m.bannerMotion,d=m.bannerMotionMedia;const key=[s.profile.accountId||'',d?.hash||'',JSON.stringify(cfg||{})].join(':');if(key!==motionKey){clearMotion();motionKey=key}if(!cfg?.enabled||!cfg.autoplay||!d||window.matchMedia('(prefers-reduced-motion: reduce)').matches)return;if(motionUrl){applyMotion();return}if(motionFailed||motionInFlight||Date.now()-motionLast<30000)return;motionInFlight=true;motionLast=Date.now();const g=motionGeneration;
  try{let r=await requestOwner('profile_motion');if(g!==motionGeneration||!r.ok||!r.body?.motion)return;const webm=!document.createElement('video').canPlayType('video/mp4; codecs=avc1.42E01E');if(webm){r=await requestOwner('profile_motion',{format:'webm'})}const descriptor=r?.body?.motion;const mime=webm?'video/webm':'video/mp4',kind=webm?'motion_webm':'motion';if(!r.ok||!descriptor||descriptor.mime!==mime||descriptor.hash!==d.hash||!Number.isInteger(descriptor.length)||descriptor.length<20||descriptor.length>16777248||g!==motionGeneration)return;const parts=[];let offset=0;
   for(let i=0;i<684&&g===motionGeneration;i++){const q=await requestOwner('profile_media_chunk',{kind,hash:descriptor.hash,offset});const b=q?.body;if(!q.ok||!b||b.kind!==kind||b.hash!==descriptor.hash||b.offset!==offset||b.length!==descriptor.length||typeof b.chunk!=='string'||b.chunk.length<1||b.chunk.length>24576||b.nextOffset!==offset+b.chunk.length||b.nextOffset>descriptor.length)return;parts.push(b.chunk);offset=b.nextOffset;if(b.done===true){if(offset!==descriptor.length||g!==motionGeneration)return;const raw=parts.join('');const prefix='data:'+mime+';base64,';if(!raw.startsWith(prefix)||!/^[A-Za-z0-9+/=]+$/.test(raw.slice(prefix.length)))return;const text=atob(raw.slice(prefix.length)),binary=new Uint8Array(text.length);for(let j=0;j<text.length;j++)binary[j]=text.charCodeAt(j);motionUrl=URL.createObjectURL(new Blob([binary],{type:mime}));motionTrimmed=descriptor.trimmed===true;applyMotion();return}if(i%8===7)await new Promise(resolve=>setTimeout(resolve,8))}
  }catch(_){}finally{if(g===motionGeneration)motionInFlight=false}
 }
 const mediaCss=document.createElement('style');mediaCss.textContent='.app-bar button.user-info.next-topbar-banner{background-image:linear-gradient(90deg,rgba(20,20,20,.20),rgba(20,20,20,.48)),var(--next-account-image)!important;background-position:center;background-size:cover;text-shadow:0 1px 4px #000;animation:nextAccountMediaIn 180ms ease-out;position:relative;isolation:isolate;overflow:hidden}.next-profile-motion{position:absolute;inset:0;width:100%;height:100%;object-fit:cover;pointer-events:none;opacity:0;transition:opacity 180ms ease-out}.next-profile-motion.next-motion-playing{opacity:1}.next-top-motion{z-index:-1;filter:brightness(.70)}.app-bar .avatar-img.next-topbar-avatar{background-image:var(--next-account-image);background-position:center;background-size:cover;border-radius:50%;overflow:hidden}.app-bar .avatar-img.next-topbar-avatar svg{visibility:hidden}.next-profile-dialog .mat-mdc-dialog-content{max-height:none!important;overflow:hidden!important;overscroll-behavior:contain}.next-profile-dialog .mat-mdc-dialog-surface{overflow:hidden!important}.next-profile-dialog .next-account-fields{margin:0!important}@keyframes nextAccountMediaIn{from{opacity:.65}to{opacity:1}}@media(prefers-reduced-motion:reduce){.app-bar button.user-info.next-topbar-banner{animation:none!important}}';document.head.appendChild(mediaCss);
 const allowedMime=new Set(['image/png','image/jpeg','image/webp','image/gif']);
 const validDescriptor=d=>d&&typeof d.hash==='string'&&/^[0-9a-f]{64}$/.test(d.hash)&&allowedMime.has(d.mime)&&Number.isInteger(d.length)&&d.length>20&&d.length<=2796236;
 function validDataUrl(u,desc){return typeof u==='string'&&u.length===desc.length&&u.startsWith('data:'+desc.mime+';base64,')&&/^data:image\/(?:png|jpeg|webp|gif);base64,[A-Za-z0-9+/=]+$/.test(u)} 
 async function assembleMedia(kind,desc,generation,inline){
  if(!validDescriptor(desc))return '';if(typeof inline==='string'&&inline.length<=8192&&validDataUrl(inline,desc))return inline;const parts=[];let offset=0;
  for(let i=0;i<120&&generation===mediaGeneration;i++){
   const r=await requestOwner('profile_media_chunk',{kind,hash:desc.hash,offset});const b=r?.body;if(!r.ok||!b||b.kind!==kind||b.hash!==desc.hash||b.offset!==offset||b.length!==desc.length||typeof b.chunk!=='string'||b.chunk.length<1||b.chunk.length>24576||b.nextOffset!==offset+b.chunk.length||b.nextOffset>desc.length)return '';
   parts.push(b.chunk);offset=b.nextOffset;if(b.done===true){if(offset!==desc.length)return '';const u=parts.join('');return u.startsWith('data:'+desc.mime+';base64,')&&/^data:image\/(?:png|jpeg|webp|gif);base64,[A-Za-z0-9+/=]+$/.test(u)?u:''}
  }return ''
 }
 async function syncMedia(s){
  if(!signed(s)){mediaGeneration++;media={avatar:'',banner:''};mediaKey='';mediaInFlight=false;applyMedia();return}
  const p=s.profile.profile||{},key=[s.profile.accountId||'',p.avatarMedia?.hash||'',p.bannerMedia?.hash||''].join(':');if(key!==mediaKey){mediaGeneration++;mediaKey=key;media={avatar:'',banner:''};mediaInFlight=false;mediaLast=0}
  applyMedia();if(mediaInFlight||(!p.avatarMedia&&!p.bannerMedia)||Date.now()-mediaLast<30000)return;mediaLast=Date.now();mediaInFlight=true;const g=mediaGeneration;
  try{const r=await requestOwner('profile_media');if(!r.ok||!r.body||g!==mediaGeneration)return;for(const kind of ['avatar','banner']){const desc=r.body[kind];if(!desc)continue;const url=await assembleMedia(kind,desc,g,r.body[kind+'DataUrl']);if(g!==mediaGeneration)return;if(url){media[kind]=url;app.tick();applyMedia()}}}catch(_){}finally{if(g===mediaGeneration)mediaInFlight=false}
 }
 const profileName=()=>typeof presentation().displayName==='string'?presentation().displayName:'Duluka Account';
 const profileUser=()=>typeof presentation().username==='string'?presentation().username:'';
 const distinctUser=()=>profileUser().trim()&&profileUser().trim().toLocaleLowerCase()!==profileName().trim().toLocaleLowerCase();
 const memberSince=()=>{const x=presentation().memberSince;return typeof x==='string'&&x.length<=64?x.slice(0,10):''};
 function signed(s){return s?.state==='signed_in'&&s?.verified===true&&s?.profile&&typeof s.profile==='object'}
 let grantAccount='',grantEpoch=0,grantLastChecked=0,grantFlight=null,grantLiveId='',grantAcknowledged=new Set(),grantRememberedAccount='',grantDeferredId='',grantPending=null,grantRef=null,ownerRefreshPending=null,ownerEpoch=0,focusTimer=null,lastFocusCheck=0;
 const grantWords={
  title:['Congratulations!','ยินดีด้วย!'],
  body:['Your account has received access to CBTTEST.','บัญชีของคุณได้รับสิทธิ์เข้าร่วม CBTTEST แล้ว'],
  guide:['Open Build, select CBTTEST, and choose Update when you are ready.','ไปที่เมนู Build เลือก CBTTEST แล้วกดอัปเดตเมื่อคุณพร้อม'],
  later:['Later','ไว้ภายหลัง'],ok:['OK','ตกลง'],waiting:['Confirming...','กำลังยืนยัน...'],
  failed:['Could not confirm receipt. Please try again.','ยืนยันการรับทราบไม่สำเร็จ โปรดลองอีกครั้ง']
 };
 const gw=k=>grantWords[k][th()?1:0];
 const safeGrantId=v=>typeof v==='string'&&/^[A-Za-z0-9_-]{1,128}$/.test(v);
 const grantIdentity=s=>signed(s)&&safeGrantId(s.profile.accountId)?s.profile.accountId:'';
 function grantCurrent(context){return !!context&&context.account===grantAccount&&context.epoch===grantEpoch&&grantIdentity(owner)===grantAccount&&(!context.grantId||context.grantId===grantLiveId)}
 function closeGrant(){grantPending=null;const old=grantRef;grantRef=null;if(old)old.close();}
 function resetGrant(account,keepRemembered=false){grantAccount=account;grantEpoch++;grantLastChecked=0;grantFlight=null;grantLiveId='';if(!keepRemembered&&account!==grantRememberedAccount){grantRememberedAccount=account;grantAcknowledged.clear();grantDeferredId='';}closeGrant();}
 function invalidateGrant(){ownerEpoch++;ownerRefreshPending=null;lastVerifiedOwner=null;clearTimeout(ownerRetryTimer);ownerRetryTimer=null;ownerRetryCount=0;resetGrant('');updateOwner({enabled:true,state:'signing_out',verified:false});}
 function observeGrant(s,force=false){
  const account=grantIdentity(s);
  if(account!==grantAccount)resetGrant(account,transient(s));
  if(!grantAccount||document.hidden||toolbarBusy||grantFlight||(!force&&grantLastChecked&&Date.now()-grantLastChecked<18000))return;
  const context={account:grantAccount,epoch:grantEpoch};grantFlight=context;grantLastChecked=Date.now();
  void requestOwner('cbttest_status').then(async r=>{
   if(!grantCurrent(context))return;
   const b=r?.body;
   if(r?.ok!==true||b?.channel!=='CBTTEST'||b.accessGranted!==true||!safeGrantId(b.grantId)){
    onMembershipEvidence?.(context.account,'CBTTEST',false);grantLiveId='';grantDeferredId='';closeGrant();return;
   }
   onMembershipEvidence?.(context.account,'CBTTEST',true);if(grantLiveId!==b.grantId){grantLiveId=b.grantId;if(grantDeferredId!==b.grantId)grantDeferredId='';closeGrant();}
   if(b.notificationShown===true){grantAcknowledged.add(b.grantId);closeGrant();return;}
   if(b.notificationShown!==false||grantAcknowledged.has(b.grantId)||grantDeferredId===b.grantId||grantRef||grantPending)return;
   // Confirm the current account again before showing any delayed grant.
   const fresh=await refreshOwner();
   if(!grantCurrent(context)||grantIdentity(fresh)!==context.account||grantLiveId!==b.grantId)return;
   grantPending={...context,grantId:b.grantId};maybeGrant();
  }).catch(()=>{if(grantCurrent(context)){onMembershipEvidence?.(context.account,'CBTTEST',false);grantLiveId='';grantDeferredId='';closeGrant();}}).finally(()=>{if(grantFlight===context)grantFlight=null;});
 }
 function refreshMembershipOnFocus(){
  if(document.hidden||!document.hasFocus()||toolbarBusy||active?.componentInstance?.busy)return;
  if(Date.now()-lastFocusCheck<1500)return;lastFocusCheck=Date.now();
  void refreshOwner().then(s=>observeGrant(s,true)).catch(()=>{});
 }
 function scheduleMembership(){clearTimeout(focusTimer);focusTimer=setTimeout(refreshMembershipOnFocus,300);}

 function connectionReady(s){return s?.enabled===true&&!transient(s);}
 function transient(s){return s?.state==='unavailable'||(s?.state==='signed_in'&&!signed(s));}
 function scheduleOwnerRetry(){
  if(ownerRetryTimer||ownerRetryCount>=3||document.hidden||!document.hasFocus()||toolbarBusy)return;
  const epoch=ownerEpoch;const delay=[500,1200,2500][ownerRetryCount++];ownerRetryTimer=setTimeout(()=>{ownerRetryTimer=null;if(epoch===ownerEpoch&&!document.hidden)void refreshOwner();},delay);
 }
 function updateOwner(s){
  if(!s||typeof s!=='object')s={enabled:false,state:'unavailable',verified:false};
  const temporary=transient(s);
  if(signed(s)){lastVerifiedOwner=s;clearTimeout(ownerRetryTimer);ownerRetryTimer=null;ownerRetryCount=0;}
  else if(!temporary||s?.profile?.accountId&&lastVerifiedOwner?.profile?.accountId!==s.profile.accountId){lastVerifiedOwner=null;clearTimeout(ownerRetryTimer);ownerRetryTimer=null;ownerRetryCount=0;}
  owner=s;onOwnerChanged?.(s);
  // Last verified profile is presentation-only while disconnected. The
  // authoritative owner state remains unavailable and all grant/open paths lock.
  const p=lastVerifiedOwner?.profile?.profile;
  titleInstance.user=p?{isAuthenticated:true,displayName:typeof p.displayName==='string'?p.displayName:'Duluka Account',email:'',username:typeof p.username==='string'?p.username:'',avatarUrl:''}:{isAuthenticated:false};
  try{desktop.changeDetectorRef.detectChanges();app.tick();const top=document.querySelector('.app-bar button.user-info');
   if(top){top.toggleAttribute('data-next-account-reconnecting',temporary);if(temporary){const msg=th()?'กำลังเชื่อมต่อบัญชีใหม่':'Account connection unavailable. Reconnecting…';top.setAttribute('title',msg);top.setAttribute('aria-label',msg);}else if(lastVerifiedOwner){top.removeAttribute('title');top.removeAttribute('aria-label');}}
   if(temporary){applyMedia();motionVideo?.pause();scheduleOwnerRetry();}
   else void syncMedia(s).then(()=>syncMotion(s));
  }catch(_){}
  observeGrant(s);
 }
 function refreshOwner(){if(ownerRefreshPending)return ownerRefreshPending.promise;const token={epoch:ownerEpoch};ownerRefreshPending=token;token.promise=(async()=>{const r=await requestOwner('status');if(token.epoch!==ownerEpoch)return {enabled:false,state:'unavailable',verified:false};if(r?.ok&&r.body){updateOwner(r.body);return r.body}updateOwner({enabled:false,state:'unavailable',verified:false});return owner})().finally(()=>{if(ownerRefreshPending===token)ownerRefreshPending=null;});return token.promise;}
 function safeValue(id,max){const el=document.getElementById(id);return el?String(el.value||'').slice(0,max):''}
 function clearFields(){for(const id of ['next-login-user','next-login-password','next-reg-user','next-reg-password','next-reg-confirm','next-reg-email','next-reg-birth','next-forgot-id']){const el=document.getElementById(id);if(el)el.value=''}}
 class AccountModal{
  constructor(ref){this.ref=ref;this.mode=signed(owner)?'profile':connectionReady(owner)&&owner.state==='signed_out'?'login':'reconnect';this.showPassword=false;this.showRegPassword=false;this.busy=false;this.message='';this.pendingProvider='';this.browserCode='';this.cbt='';this.cbtAccess=false;this.cbtOpen=false;this.flow=0}
  ngOnDestroy(){this.flow++;this.browserCode='';if(active?.componentInstance===this){active=null;stopPolling();clearFields()}else if(!active){clearFields()}}
  dismiss(){if(active===this.ref){active=null;stopPolling()}this.ref.close()} 
  complete(){this.pendingProvider='';this.browserCode='';this.flow++;clearFields();this.dismiss()}
  async setBrowserCode(r){this.browserCode=codeOf(r);if(!this.browserCode){await requestOwner('browser_cancel');this.message='error';return false}return true}
  switchMode(mode){if(this.busy)return;clearFields();this.showPassword=false;this.showRegPassword=false;this.message=owner.enabled?'':'notReady';this.mode=mode;app.tick()}
  async loadProfile(){this.cbt='checking';this.cbtAccess=false;this.cbtOpen=false;app.tick();void getCbtPublicStatus?.().then(v=>{this.cbtOpen=v?.ok===true&&v.accepting===true;app.tick()}).catch(()=>{});try{const r=await requestOwner('cbt_status');const v=r?.body?.status;this.cbtAccess=r.ok&&r.body?.accessGranted===true;this.cbt=r.ok&&['pending','approved','waitlist','rejected','not_applied','unavailable'].includes(v)?v:'unavailable'}catch(_){this.cbt='unavailable'}finally{app.tick()}}
  applyCbt(){if(this.cbt==='not_applied'&&this.cbtOpen)void openCbt?.().catch(()=>{})}
  togglePassword(reg=false){if(reg)this.showRegPassword=!this.showRegPassword;else this.showPassword=!this.showPassword;app.tick()}
  async close(){
    if(this.mode==='waiting'&&this.pendingProvider){this.busy=true;await requestOwner(this.pendingProvider==='browser'?'browser_cancel':'provider_cancel');this.busy=false}
    this.flow++;clearFields();this.dismiss()
  }
  connectionLost(){clearFields();this.browserCode='';this.pendingProvider='';stopPolling();this.mode='reconnect';this.message='';app.tick()}
  async reconnect(){if(this.busy)return;this.busy=true;app.tick();try{const s=await refreshOwner();if(signed(s)){this.mode='profile';this.message='';void this.loadProfile();}else if(connectionReady(s)&&s.state==='signed_out'){this.mode='login';this.message='';}else this.connectionLost();}finally{this.busy=false;app.tick()}}
  async login(){
    if(this.busy)return;const username=safeValue('next-login-user',254).trim(),password=safeValue('next-login-password',512);
    if(!username||!password){this.message='error';app.tick();return}
    this.busy=true;app.tick();const o=await refreshOwner();if(!connectionReady(o)||o.state!=='signed_out'){this.busy=false;this.connectionLost();return}
    const ticket=++this.flow;clearFields();app.tick();
    try{const r=await requestOwner('login',{username,password});if(ticket!==this.flow)return;if(r.ok){const s=await refreshOwner();if(signed(s)){this.complete()}else this.message='notVerified'}else this.message='error'}finally{this.busy=false;app.tick()}
  }
  async forgot(){if(this.busy)return;const usernameOrEmail=safeValue('next-forgot-id',254).trim();if(!usernameOrEmail){this.message='error';app.tick();return}
    const o=await refreshOwner();if(!connectionReady(o)||o.state!=='signed_out'){this.connectionLost();return}
    this.busy=true;app.tick();try{const r=await requestOwner('forgot',{usernameOrEmail,language:language()});this.message=r.ok?'sent':'error';if(r.ok)clearFields()}finally{this.busy=false;app.tick()}}
  async provider(provider){if(this.busy)return;this.busy=true;app.tick();const o=await refreshOwner();if(!connectionReady(o)||o.state!=='signed_out'){this.busy=false;this.connectionLost();return}
    const ticket=++this.flow;clearFields();app.tick();try{const r=await requestOwner('provider_begin',{provider});if(ticket!==this.flow)return;if(r.ok){this.browserCode='';this.pendingProvider=provider;this.mode='waiting';this.message='';startPolling(this)}else this.message='error'}finally{this.busy=false;app.tick()}}
  async resend(){if(this.busy)return;this.busy=true;const o=await refreshOwner();if(!connectionReady(o)){this.busy=false;this.connectionLost();return;}if(this.pendingProvider==='browser')this.browserCode='';app.tick();try{const r=this.pendingProvider?await requestOwner(this.pendingProvider==='browser'?'browser_resend':'provider_resend'):await request('LAUNCHER_OPEN_ACCOUNT_PORTAL',{mode:'login'}).then(()=>({ok:true})).catch(()=>({ok:false}));if(this.pendingProvider==='browser'){this.message=r.ok&&await this.setBrowserCode(r)?'':'error'}else this.message=r.ok?(this.pendingProvider?'':'browserNoReturn'):'error'}finally{this.busy=false;app.tick()}}
  async browser(mode='login'){
   if(this.busy)return;clearFields();this.busy=true;app.tick();
   try{const o=await refreshOwner();if(!connectionReady(o)||o.state!=='signed_out'){this.connectionLost();return;}if(mode==='login'){const r=await requestOwner('browser_begin');if(r.ok){if(!await this.setBrowserCode(r))return;this.pendingProvider='browser';this.mode='waiting';this.message='';startPolling(this);return;}const fresh=await refreshOwner();if(!connectionReady(fresh)){this.connectionLost();return;}this.message='error';return;}await request('LAUNCHER_OPEN_ACCOUNT_PORTAL',{mode});this.message='browserNoReturn'}catch(_){this.message='error'}finally{this.busy=false;app.tick()}
  }
  async logout(){if(this.busy)return;invalidateGrant();onLogout?.();this.busy=true;app.tick();try{const r=await requestOwner('logout');const s=await refreshOwner();if(r.ok&&!signed(s)){this.mode='login';this.message=''}else this.message='error'}finally{this.busy=false;app.tick()}}
 }
 function startPolling(c){stopPolling();statusTimer=setInterval(async()=>{if(!active||active.componentInstance!==c||c.mode!=='waiting')return;if(c.polling)return;c.polling=true;try{const s=await refreshOwner();if(signed(s)){c.complete()}else if(s.state==='setup_required'||s.error==='provider_setup_required'){stopPolling();c.mode='register';c.message='setupRequired';app.tick()}else if(c.pendingProvider&&s.state==='signed_out'&&s.error){c.pendingProvider='';c.browserCode='';c.mode='login';c.message='error';stopPolling();app.tick()}}finally{c.polling=false}},1800)}
 function stopPolling(){if(statusTimer!==null){clearInterval(statusTimer);statusTimer=null}}
 // Native Angular Material components and original input styles. Declarative layout compiled to the same Angular instructions as the original WWW lane.
 const E=(tag,a=[],cls=[],b={},ev={},children=[])=>({tag,a,cls,b,ev,children});
 const T=(x)=>({text:x});
 const B=(label,fn,kind='mat-button',cls=[],a=[],extra={})=>E('button',[kind,'','type','button',...a],['font-button2',...cls],{disabled:c=>c.busy,...extra},{click:fn},[T(label)]);
 const Field=(id,label,type='text',extra={})=>E('div',[],['next-field'],{}, {},[E('label',['for',id],['font-body2'],{}, {},[T(()=>w(label))]),E('input',['id',id,'type',type,'matInput','','autocomplete',type==='password'?'new-password':'off'],['couponcode-input','font-body2','geometry-rounded-md'],{placeholder:()=>w(label),...extra},{},[])]);
 const Password=(reg=false)=>{
  const id=reg?'next-reg-password':'next-login-password';
  return E('div',[],['next-field'],{}, {},[
    E('label',['for',id],['font-body2'],{}, {},[T(()=>w('password'))]),
    E('div',[],['next-password-row'],{}, {},[
      E('input',['id',id,'type','password','matInput','','autocomplete','new-password'],['couponcode-input','font-body2','geometry-rounded-md'],{placeholder:()=>w('password'),type:c=>(reg?c.showRegPassword:c.showPassword)?'text':'password'}, {},[]),
      E('button',['mat-icon-button','','type','button'],['next-password-eye'],{title:c=>w((reg?c.showRegPassword:c.showPassword)?'hide':'show'),'@aria-label':c=>w((reg?c.showRegPassword:c.showPassword)?'hide':'show')},{click:c=>c.togglePassword(reg)},[E('mat-icon',[],['next-eye-icon'],{svgIcon:c=>(reg?c.showRegPassword:c.showPassword)?'eye_off':'eye'},{},[])])
    ])
  ])
 };
 const group=(mode,children)=>E('div',[],['couponcode-input-container','next-account-fields'],{hidden:c=>c.mode!==mode},{},children);
 const providerButtons=()=>E('div',[],['next-account-providers'],{}, {},[['github','GitHub'],['google','Google'],['discord','Discord']].map(([provider,name])=>E('button',['mat-stroked-button','','type','button'],['font-button2','next-provider-'+provider],{disabled:c=>c.busy},{click:c=>c.provider(provider)},[E('mat-icon',['svgIcon','next_provider_'+provider],['next-provider-icon'],{},{},[]),T(name)])));
 const titleFor=c=>w(c.mode==='profile'?'profile':c.mode==='register'?'register':c.mode==='forgot'?'forgot':c.mode==='waiting'?'waiting':'title');
 const nodes=[
  E('h2',['mat-dialog-title',''],['font-header6'],{},{},[T(titleFor)]),
  E('mat-dialog-content',[],['container'],{}, {},[
   group('reconnect',[E('p',[],['font-body2','font-color-secondary'],{},{},[T(()=>w('containerUnavailable'))]),B(()=>w('reconnect'),c=>c.reconnect(),'mat-raised-button',[],['color','accent'])]),
   group('login',[E('p',[],['font-body2','font-color-secondary'],{},{},[T(()=>w('same'))]),Field('next-login-user','user'),Password(),B(()=>w('login'),c=>c.login(),'mat-raised-button',[],['color','accent']),
    E('div',[],['next-account-links'],{}, {},[B(()=>w('forgot'),c=>c.switchMode('forgot')),B(()=>w('register'),c=>c.switchMode('register'))]),
    E('p',[],['font-body3','font-color-secondary','next-account-separator'],{}, {},[T(()=>w('providers'))]),providerButtons(),B(()=>w('browser'),c=>c.browser('login'),'mat-stroked-button')]),
   group('forgot',[E('p',[],['font-body2'],{}, {},[T(()=>w('recovery'))]),Field('next-forgot-id','user'),B(()=>w('send'),c=>c.forgot(),'mat-raised-button',[],['color','accent']),B(()=>w('browserRecovery'),c=>c.browser('forgot'),'mat-stroked-button'),B(()=>w('back'),c=>c.switchMode('login'))]),
   group('register',[E('p',[],['font-body2','font-color-secondary'],{}, {},[T(()=>w('regNote'))]),B(()=>w('browserRegister'),c=>c.browser('register'),'mat-raised-button',[],['color','accent']),E('p',[],['font-body3','font-color-secondary','next-account-separator'],{}, {},[T(()=>w('providers'))]),providerButtons(),B(()=>w('back'),c=>c.switchMode('login'))]),
   group('waiting',[E('p',[],['font-body2'],{}, {},[T(()=>w('wait'))]),E('div',[],['next-device-code'],{hidden:c=>c.pendingProvider!=='browser'||!c.browserCode},{},[E('p',[],['font-body2','font-color-secondary'],{}, {},[T(()=>w('verifyCode'))]),E('div',['id','next-browser-user-code','role','status','aria-live','polite'],['font-header6','next-device-code-value'],{}, {},[T(c=>c.browserCode)]),E('p',[],['font-body2','font-color-secondary'],{}, {},[T(()=>w('compareCode'))])])]),
   group('profile',[E('div',[],['next-profile-card'],{}, {},[E('div',[],['next-profile-banner'],{hidden:()=>!media.banner},{},[]),E('div',[],['next-profile-header'],{}, {},[E('div',[],['next-profile-avatar'],{}, {},[E('mat-icon',['svgIcon','icon_avatar'],[],{}, {},[])]),E('div',[],['next-profile-identity'],{}, {},[E('h3',[],['font-header6','next-profile-name'],{}, {},[T(profileName)]),E('p',[],['font-body2','font-color-secondary'],{hidden:()=>!distinctUser()},{},[T(()=>distinctUser()?profileUser():'')]),E('span',[],['font-body3','font-color-secondary'],{}, {},[T(()=>w(owner.profile?.source==='community'?'communityProfile':'basicAccount'))])])]),E('div',[],['next-profile-grid'],{}, {},[E('div',[],['next-profile-info'],{hidden:()=>!memberSince()},{},[E('p',[],['font-body3','font-color-secondary'],{}, {},[T(()=>w('memberSince'))]),E('p',[],['font-body2'],{}, {},[T(memberSince)])]),E('div',[],['next-profile-info'],{}, {},[E('p',[],['font-body3','font-color-secondary'],{}, {},[T(()=>w('cbtStatus'))]),E('p',['id','next-cbt-status'],['font-body2'],{}, {},[T(c=>w(c.cbt||'checking'))]),E('p',[],['font-body3','font-color-secondary'],{hidden:c=>!c.cbtAccess},{},[T(()=>w('accessGranted'))]),B(()=>w('applyCbt'),c=>c.applyCbt(),'mat-raised-button',['next-cbt-apply'],['color','accent'],{hidden:c=>c.cbt!=='not_applied'||!c.cbtOpen})])])])]),
   E('p',['role','status'],['font-body2','font-color-secondary'],{hidden:c=>!c.message},{},[T(c=>c.message?w(c.message):'')])
  ]),
  E('mat-dialog-actions',['align','end'],[],{}, {},[
    B(c=>w(c.mode==='profile'?'close':'cancel'),c=>c.close()),
    B(()=>w('retry'),c=>c.resend(),'mat-raised-button',[],['color','accent'],{hidden:c=>c.mode!=='waiting'})
  ])
 ];
 let decls=0,vars=0;const consts=[],updates=[];
 function install(n){n.index=decls++;if('text'in n){if(typeof n.text==='function'){updates.push({index:n.index,text:n.text});vars++}return}
   const attrs=[...n.a];if(n.cls.length)attrs.push(1,...n.cls);const ks=Object.keys(n.b).concat(Object.keys(n.ev));if(ks.length)attrs.push(3,...ks.map(k=>k.replace(/^@/,'')));n.ci=consts.push(attrs)-1;
   if(Object.keys(n.b).length){updates.push({index:n.index,b:n.b});vars+=Object.keys(n.b).length}
   n.children.forEach(install)
 }
 nodes.forEach(install);
 function create(n,c){if('text'in n){ng.EFF(n.index,typeof n.text==='string'?n.text:undefined);return}
   if(n.tag==='input'){ng.nrm(n.index,n.tag,n.ci);return}
   ng.j41(n.index,n.tag,n.ci);for(const [name,fn] of Object.entries(n.ev))ng.bIt(name,()=>fn(c));n.children.forEach(x=>create(x,c));ng.k0s()
 }
 AccountModal.ɵfac=()=>new AccountModal(ng.rXU(dialog.CP));
 AccountModal.ɵcmp=ng.VBU({type:AccountModal,selectors:[['next-native-account-modal']],standalone:true,features:[ng.aNF],dependencies:[dialog.BI,dialog.Yi,dialog.E7,nativeButton,nativeInput,icons.An],
   decls,vars,consts,template(f,c){if(f&1)nodes.forEach(n=>create(n,c));if(f&2){let last=0;for(const n of updates){if(n.index!==last)ng.R7$(n.index-last);last=n.index;if(n.text)ng.JRh(n.text(c));else for(const [key,fn] of Object.entries(n.b)){if(key[0]==='@')ng.BMQ(key.slice(1),fn(c));else ng.Y8G(key,fn(c))}}}},
   styles:[...accountInputStyles,'.next-account-fields[hidden],.next-device-code[hidden],.next-profile-info[hidden],button[hidden],p[hidden]{display:none!important}.next-profile-banner[hidden]{display:none!important}.next-profile-card{position:relative;isolation:isolate;aspect-ratio:16/9;min-height:250px;max-height:calc(100vh - 170px);display:flex;flex-direction:column;gap:12px;background:var(--primary-800);border:var(--input-border);border-radius:8px;padding:16px;box-sizing:border-box;overflow:hidden;overscroll-behavior:contain}.next-profile-banner{position:relative;flex:1 1 45%;min-height:48px;background-image:var(--next-account-image);background-size:cover;background-position:center;pointer-events:none;border-radius:6px;margin:-16px -16px 0;animation:nextAccountMediaIn 180ms ease-out}.next-profile-avatar.next-profile-avatar-media{background-image:var(--next-account-image);background-size:cover;background-position:center;overflow:hidden;animation:nextAccountMediaIn 180ms ease-out}.next-profile-avatar.next-profile-avatar-media mat-icon{visibility:hidden}.next-profile-header{position:relative;display:flex;align-items:center;gap:14px;flex:none;padding:0 0 10px;border-bottom:var(--input-border)}.next-profile-avatar{width:64px;height:64px;border-radius:50%;display:flex;align-items:center;justify-content:center;flex:none;background:var(--primary-800);border:var(--input-border)}.next-profile-avatar mat-icon{width:38px;height:38px}.next-profile-identity{min-width:0;text-align:start}.next-profile-name{margin:0;font-size:24px;line-height:30px;overflow:hidden;white-space:nowrap;text-overflow:ellipsis}.next-profile-identity p{margin:2px 0;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}.next-profile-grid{display:grid;grid-template-columns:repeat(2,minmax(0,1fr));gap:10px;flex:none}.next-profile-info{border:var(--input-border);border-radius:6px;padding:8px 12px;min-width:0}.next-profile-info p{margin:0 0 4px}.next-profile-info p:last-child{margin-bottom:0}.next-cbt-apply{margin-top:6px;max-width:100%}.next-profile-info p{overflow-wrap:anywhere}@media(max-height:600px){.next-profile-card{gap:8px;padding:12px}.next-profile-banner{margin:-12px -12px 0}.next-profile-avatar{width:48px;height:48px}.next-profile-header{padding-bottom:6px}.next-profile-name{font-size:20px;line-height:24px}.next-profile-info{padding:6px 8px}}@media(prefers-reduced-motion:reduce){.next-profile-avatar,.next-profile-banner{animation:none!important}}.next-device-code{border:var(--input-border);border-radius:6px;padding:12px 16px;text-align:center;background:var(--primary-800)}.next-device-code p{margin:8px 0}.next-device-code-value{font-size:28px;line-height:40px;font-weight:600;letter-spacing:.10em;user-select:text}.next-account-fields,.next-field{display:flex;flex-direction:column;gap:8px}.container .couponcode-input-container .couponcode-input{box-sizing:border-box;width:100%!important;margin:0 0 8px!important;padding-inline:12px;background-color:var(--primary-800)!important;border:var(--input-border)!important;border-bottom:var(--input-border-bottom-width) solid var(--input-border-bottom-color)!important}.next-password-row{position:relative;display:flex;align-items:center;margin-bottom:8px}.container .couponcode-input-container .next-password-row input{min-width:0;flex:1;padding-inline-end:44px!important;margin:0!important}.next-password-eye{position:absolute;inset-inline-end:4px;top:50%;transform:translateY(-50%);flex:none;margin:0!important}.next-eye-icon{width:16px;height:16px}.next-account-links{display:flex;justify-content:space-between}.next-account-separator{text-align:center;margin:8px 0}.next-account-providers{display:grid;grid-template-columns:repeat(3,minmax(0,1fr));gap:8px}.next-account-providers button{min-width:0;overflow:hidden;white-space:nowrap}.next-provider-github{background-color:#24292f!important;color:#fff!important;border-color:#24292f!important}.next-provider-google{background-color:#fff!important;color:#202124!important;border-color:#fff!important}.next-provider-discord{background-color:#5865f2!important;color:#fff!important;border-color:#5865f2!important}.next-provider-icon{width:16px!important;height:16px!important;min-width:16px;max-width:16px;max-height:16px;flex:none;overflow:hidden;margin-inline-end:6px;vertical-align:middle;line-height:16px;font-size:16px}:host ::ng-deep .next-provider-icon svg{width:16px!important;height:16px!important;max-width:16px!important;max-height:16px!important;display:block}.next-account-fields{margin-top:16px!important;margin-bottom:16px!important}']
 });
 // Separate native Material card. The grant id is opaque and never rendered.
 class GrantNotice{
  constructor(ref){this.ref=ref;this.context=null;this.busy=false;this.failed=false;this.destroyed=false}
  ngOnDestroy(){this.destroyed=true}
  later(){if(!this.busy){if(grantCurrent(this.context))grantDeferredId=this.context.grantId;this.ref.close();}}
  async acknowledge(){
   if(this.destroyed||this.busy||!grantCurrent(this.context)||grantRef!==this.ref)return;
   const context=this.context;this.busy=true;this.failed=false;app.tick();
   try{
    // Recheck the native account just before sending the explicit acknowledgement.
    const fresh=await refreshOwner();
    if(this.destroyed||!grantCurrent(context)||grantIdentity(fresh)!==context.account||grantRef!==this.ref)return;
    const r=await requestOwner('cbttest_notification_shown',{grantId:context.grantId});
    if(this.destroyed||!grantCurrent(context)||grantRef!==this.ref)return;
    const b=r?.body;
    if(r.ok===true&&b?.channel==='CBTTEST'&&b.grantId===context.grantId&&b.notificationShown===true){grantAcknowledged.add(context.grantId);this.ref.close();return}
    this.failed=true;
   }catch(_){if(!this.destroyed&&grantCurrent(context)&&grantRef===this.ref)this.failed=true}
   finally{if(!this.destroyed&&grantCurrent(context)&&grantRef===this.ref){this.busy=false;app.tick()}}
  }
 }
 const grantNodes=[
  E('h2',['mat-dialog-title',''],['font-header6'],{},{},[T(()=>gw('title'))]),
  E('mat-dialog-content',[],['container','next-cbttest-notice-content'],{},{},[
   E('div',[],['next-cbttest-notice-card'],{},{},[
    E('p',[],['font-body3','font-color-secondary'],{},{},[T('CBTTEST')]),
    E('p',[],['font-header6'],{},{},[T(()=>gw('body'))]),
    E('p',[],['font-body2','font-color-secondary'],{},{},[T(()=>gw('guide'))])
   ]),
   E('p',['role','status','aria-live','polite'],['font-body2','font-color-secondary','next-cbttest-status'],{hidden:c=>!c.failed},{},[T(()=>gw('failed'))])
  ]),
  E('mat-dialog-actions',['align','end'],[],{},{},[
   B(()=>gw('later'),c=>c.later()),
   B(c=>gw(c.busy?'waiting':'ok'),c=>c.acknowledge(),'mat-raised-button',['next-cbttest-confirm'],['color','accent'])
  ])
 ];
 // Use the same native Angular instruction helper as the account modal, but
 // allocate separate template indexes, consts and update bindings.
 let grantDecls=0,grantVars=0;const grantConsts=[],grantUpdates=[];
 function installGrant(n){
  n.index=grantDecls++;if('text'in n){if(typeof n.text==='function'){grantUpdates.push({index:n.index,text:n.text});grantVars++}return}
  const attrs=[...n.a];if(n.cls.length)attrs.push(1,...n.cls);const keys=Object.keys(n.b).concat(Object.keys(n.ev));
  if(keys.length)attrs.push(3,...keys.map(k=>k.replace(/^@/,'')));n.ci=grantConsts.push(attrs)-1;
  if(Object.keys(n.b).length){grantUpdates.push({index:n.index,b:n.b});grantVars+=Object.keys(n.b).length}
  n.children.forEach(installGrant);
 }
 grantNodes.forEach(installGrant);
 GrantNotice.ɵfac=()=>new GrantNotice(ng.rXU(dialog.CP));
 GrantNotice.ɵcmp=ng.VBU({type:GrantNotice,selectors:[['next-native-cbttest-notice']],standalone:true,features:[ng.aNF],dependencies:[dialog.BI,dialog.Yi,dialog.E7,nativeButton],
  decls:grantDecls,vars:grantVars,consts:grantConsts,template(f,c){if(f&1)grantNodes.forEach(n=>create(n,c));if(f&2){let last=0;for(const n of grantUpdates){if(n.index!==last)ng.R7$(n.index-last);last=n.index;if(n.text)ng.JRh(n.text(c));else for(const [key,fn] of Object.entries(n.b))ng.Y8G(key,fn(c))}}},
  styles:['.next-cbttest-notice-content{display:flex;flex-direction:column;gap:12px}.next-cbttest-notice-card{display:flex;flex-direction:column;gap:12px;padding:16px;background:var(--primary-800);border:var(--input-border);border-radius:6px}.next-cbttest-notice-card p,.next-cbttest-status{margin:0}.next-cbttest-status[hidden]{display:none!important}']});
 function maybeGrant(){
  if(grantRef||!grantPending||active||toolbarBusy||document.hidden)return;
  if(!grantCurrent(grantPending)){grantPending=null;return}
  const service=inj.get(dialog.bZ);if(service.openDialogs?.length)return;
  const context=grantPending;grantPending=null;
  try{
   const ref=service.open(GrantNotice,{width:'520px',maxWidth:'calc(100vw - 40px)',maxHeight:'calc(100vh - 32px)',autoFocus:'dialog',hasBackdrop:true,disableClose:false,restoreFocus:true,ariaLabel:gw('title')});
   grantRef=ref;ref.componentInstance.context=context;ref.afterClosed().subscribe(()=>{if(grantRef===ref){grantRef=null;if(grantCurrent(context)&&!grantAcknowledged.has(context.grantId))grantDeferredId=context.grantId;}maybeGrant()});app.tick();
  }catch(_){/* No acknowledgement: the server will offer it next launch. */}
 }
 const grantDialogs=inj.get(dialog.bZ);grantDialogs.afterAllClosed?.subscribe(()=>maybeGrant());
 document.addEventListener('visibilitychange',()=>{if(!document.hidden){scheduleMembership();maybeGrant();}});window.addEventListener('focus',scheduleMembership);setInterval(()=>{if(document.hasFocus()&&!document.hidden&&!toolbarBusy&&(grantIdentity(owner)||lastVerifiedOwner||transient(owner)))void refreshOwner().then(s=>observeGrant(s)).catch(()=>{});},20000);
 function openAccountModal(profile){if(active)return;const service=inj.get(dialog.bZ);const ref=service.open(AccountModal,{width:profile?'min(900px, calc((100vh - 160px) * 16 / 9))':'560px',maxWidth:'calc(100vw - 40px)',maxHeight:profile?'calc(100vh - 24px)':'calc(100vh - 32px)',panelClass:profile?'next-profile-dialog':undefined,enterAnimationDuration:180,exitAnimationDuration:120,hasBackdrop:true,disableClose:true,restoreFocus:!profile,autoFocus:profile?'dialog':'first-tabbable',ariaLabel:w(profile?'profile':'title')});active=ref;if(profile){ref.componentInstance.mode='profile';ref.componentInstance.loadProfile();applyMedia();applyMotion();setTimeout(()=>{applyMedia();applyMotion()},0)}ref.afterClosed().subscribe(()=>{if(active===ref){active=null;stopPolling()}if(profile){const top=document.querySelector('.app-bar button.user-info');if(mouseInput){if(document.activeElement===top)top.blur();top?.classList.remove('cdk-program-focused','cdk-mouse-focused','cdk-focused')}else top?.focus({preventScroll:true});applyMotion()}})}
 window.__nextAccountProfile=async()=>{if(active||toolbarBusy)return;const s=await refreshOwner();if(!active)openAccountModal(signed(s))};
 window.__nextAccount=async()=>{if(active)return;for(let i=0;toolbarBusy&&i<20;i++)await new Promise(resolve=>setTimeout(resolve,100));if(active||toolbarBusy)return;const s=await refreshOwner();if(active)return;openAccountModal(signed(s));};
 window.__nextAccountLogout=async()=>{if(toolbarBusy)return;invalidateGrant();onLogout?.();toolbarBusy=true;try{const r=await requestOwner('logout');if(r.ok)await refreshOwner()}finally{toolbarBusy=false}};
 document.addEventListener('click',e=>{const b=e.target?.closest?.('.app-bar button.user-info');if(!b||titleInstance.user?.isAuthenticated===true)return;e.preventDefault();e.stopImmediatePropagation();void window.__nextAccount?.()},true);
 refreshOwner();
 return {refresh:refreshOwner};
};

