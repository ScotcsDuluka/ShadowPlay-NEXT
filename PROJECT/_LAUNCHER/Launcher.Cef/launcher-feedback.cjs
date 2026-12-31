'use strict';
// Native Material controls from the actual Launcher bundle; no vendor survey URL or custom HTML iframe.
// The existing Duluka native feedback RPC and explicit consent are unchanged.
module.exports=function mountLocalFeedback({inj,req,ng,nativeTheme,accountInputStyles,request,t,app}){
 const dialog=req(26537),nativeButton=req(47973).iV,nativeInput=req(50599).fg;
 const find=(name,ids)=>nativeTheme.ɵcmp.directiveDefs().find(d=>d.selectors?.[0]?.[0]===name)?.type||ids.flatMap(i=>Object.values(req(i))).find(v=>v?.ɵcmp?.selectors?.[0]?.[0]===name);
 const select=find('mat-select',[12949]),option=find('mat-option',[51635,12949]),checkbox=find('mat-checkbox',[4418]);
 if(!select||!option||!checkbox)throw Error('Original Launcher Feedback controls unavailable');
 const messages={
 en:{online:'Send online to Duluka Studios using this signed-in account.',onlineThanks:'Feedback delivered online to Duluka Studios.',onlinePending:'Online delivery selected. Only the feedback above and your signed-in account are used.',title:'Send feedback',intro:'Share your thoughts with Duluka Studios.',category:'Category',general:'General feedback',bug:'Report an issue',feature:'Feature request',message:'Feedback',consent:'I agree to submit only the feedback above. No diagnostics are attached automatically.',checking:'Checking availability...',unavailable:'Feedback service is not configured. Nothing was sent.',error:'Unable to send feedback. Please try again.',thanks:'Feedback saved locally. Not sent online.',pending:'Feedback will be saved on this PC only; online delivery is not configured.',cancel:'Cancel',send:'Send',close:'Close'},
 th:{online:'ส่งออนไลน์ถึง Duluka Studios โดยใช้บัญชีที่เข้าสู่ระบบ',onlineThanks:'ส่งความคิดเห็นถึง Duluka Studios แล้ว',onlinePending:'เลือกส่งออนไลน์ โดยใช้เฉพาะความคิดเห็นที่กรอกและบัญชีของคุณ',title:'ส่งความคิดเห็น',intro:'แบ่งปันความคิดเห็นกับ Duluka Studios',category:'หมวดหมู่',general:'ความคิดเห็นทั่วไป',bug:'รายงานปัญหา',feature:'ขอฟีเจอร์ใหม่',message:'ความคิดเห็น',consent:'ยินยอมส่งเฉพาะความคิดเห็นข้างต้น โดยไม่แนบข้อมูลวินิจฉัยโดยอัตโนมัติ',checking:'กำลังตรวจสอบความพร้อม...',unavailable:'บริการความคิดเห็นยังไม่พร้อม ไม่มีข้อมูลถูกส่ง',error:'ส่งความคิดเห็นไม่สำเร็จ โปรดลองอีกครั้ง',thanks:'บันทึกความคิดเห็นในเครื่องแล้ว ยังไม่ได้ส่งออนไลน์',pending:'ความคิดเห็นจะถูกบันทึกไว้ในเครื่องเท่านั้น',cancel:'ยกเลิก',send:'ส่ง',close:'ปิด'}
 };
 const w=k=>(String(document.documentElement.lang||'').toLowerCase().startsWith('th')?messages.th:messages.en)[k]||k;
 let active=null;
 class FeedbackDialog{
  constructor(ref){this.ref=ref;this.nonce=Array.from(crypto.getRandomValues(new Uint8Array(16)),x=>x.toString(16).padStart(2,'0')).join('');this.category='general';this.message='';this.consent=false;this.online=false;this.configured=false;this.onlineConfigured=false;this.busy=false;this.success=false;this.status='checking'}
  async init(){try{const r=await request('LAUNCHER_GET_FEEDBACK_STATUS');this.configured=r.configured===true}catch(_){}try{const r=await request('LAUNCHER_GET_FEEDBACK_ONLINE_STATUS');this.onlineConfigured=r.ok===true&&r.body?.configured===true}catch(_){}this.update();app.tick()}
  update(){if(!this.busy&&!this.success){this.status=this.online?'onlinePending':this.configured?'pending':'unavailable'}}
  setCategory(e){if(['general','bug','feature'].includes(e?.value)){this.category=e.value;this.update()}}
  setMessage(e){this.message=String(e.target.value||'').slice(0,2000);this.update()}
  setOnline(e){this.online=this.onlineConfigured&&e.checked===true;this.update()}
  setConsent(e){this.consent=e.checked===true;this.update()}
  valid(){return !this.busy&&!this.success&&this.consent===true&&['general','bug','feature'].includes(this.category)&&(this.online?this.onlineConfigured:this.configured)&&this.message.trim().length>=3&&this.message.length<=2000&&!/[\u0000-\u0008\u000B\u000C\u000E-\u001F\u007F]/.test(this.message)}
  close(){if(!this.busy)this.ref.close()}
  async submit(){if(!this.valid())return;this.busy=true;app.tick();try{const result=await request(this.online?'LAUNCHER_SUBMIT_FEEDBACK_ONLINE':'LAUNCHER_SUBMIT_FEEDBACK',{category:this.category,message:this.message.trim(),consent:true,submissionId:this.nonce});const body=this.online?result.body:result;const expected=this.online?'online':'local_pending';if(result.ok!==true||body?.accepted!==true||body.delivery!==expected)throw Error('not accepted');this.success=true;this.message='';this.consent=false;this.status=this.online?'onlineThanks':'thanks'}catch(_){this.status='error'}finally{this.busy=false;app.tick()}}
 }
 const E=(tag,a=[],cls=[],b={},ev={},children=[])=>({tag,a,cls,b,ev,children}),T=text=>({text});
 const B=(label,fn,attrs=[],extra={})=>E('button',['type','button',...attrs],['font-button2'],{disabled:c=>c.busy,...extra},{click:fn},[T(label)]);
 const nodes=[
 E('h2',['mat-dialog-title',''],['font-header6'],{},{},[T(()=>w('title'))]),
 E('mat-dialog-content',[],['container','next-feedback-native-content'],{},{},[
 E('p',[],['font-body2','font-color-secondary'],{},{},[T(()=>w('intro'))]),
 E('div',[],['next-feedback-field'],{},{},[E('span',[],['font-body2'],{},{},[T(()=>w('category'))]),
 E('mat-select',['id','next-feedback-category'],['font-body2'],{value:c=>c.category,disabled:c=>c.busy||c.success,'@aria-label':()=>w('category')},{selectionChange:(c,e)=>c.setCategory(e)},['general','bug','feature'].map(k=>E('mat-option',['value',k],[],{},{},[T(()=>w(k))])))]),
 E('div',[],['couponcode-input-container','next-feedback-field'],{},{},[E('label',['for','next-feedback-message'],['font-body2'],{},{},[T(()=>w('message'))]),
 E('textarea',['id','next-feedback-message','matInput','','maxlength','2000','rows','5','spellcheck','true','autocomplete','off'],['couponcode-input','font-body2','geometry-rounded-md','next-feedback-textarea'],{value:c=>c.message,disabled:c=>c.busy||c.success,'@aria-label':()=>w('message')},{input:(c,e)=>c.setMessage(e)},[]),
 E('p',[],['font-body3','font-color-secondary','next-feedback-count'],{},{},[T(c=>c.message.length+' / 2000')])]),
 E('mat-checkbox',['id','next-feedback-online','color','accent'],['font-body2'],{hidden:c=>!c.onlineConfigured,checked:c=>c.online,disabled:c=>c.busy||c.success},{change:(c,e)=>c.setOnline(e)},[T(()=>w('online'))]),
 E('mat-checkbox',['id','next-feedback-consent','color','accent'],['font-body2'],{checked:c=>c.consent,disabled:c=>c.busy||c.success},{change:(c,e)=>c.setConsent(e)},[T(()=>w('consent'))]),
 E('p',['role','status','aria-live','polite'],['font-body2','font-color-secondary','next-feedback-status'],{},{},[T(c=>w(c.status))])
 ]),
 E('mat-dialog-actions',['align','end'],[],{},{},[
 B(c=>w(c.success?'close':'cancel'),c=>c.close(),['mat-button','']),
 B(()=>w('send'),c=>c.submit(),['mat-raised-button','','color','accent'],{disabled:c=>!c.valid()})
 ])
 ];
 let decls=0,vars=0;const consts=[],updates=[];
 function install(n){n.index=decls++;if('text'in n){if(typeof n.text==='function'){updates.push({index:n.index,text:n.text});vars++}return}const attrs=[...n.a];if(n.cls.length)attrs.push(1,...n.cls);const keys=Object.keys(n.b).concat(Object.keys(n.ev));if(keys.length)attrs.push(3,...keys.map(k=>k.replace(/^@/,'')));n.ci=consts.push(attrs)-1;if(Object.keys(n.b).length){updates.push({index:n.index,b:n.b});vars+=Object.keys(n.b).length}n.children.forEach(install)}
 nodes.forEach(install);
 function create(n,c){if('text'in n){ng.EFF(n.index,typeof n.text==='string'?n.text:undefined);return}ng.j41(n.index,n.tag,n.ci);for(const [name,fn] of Object.entries(n.ev))ng.bIt(name,e=>fn(c,e));n.children.forEach(x=>create(x,c));ng.k0s()}
 FeedbackDialog.ɵfac=()=>new FeedbackDialog(ng.rXU(dialog.CP));
 FeedbackDialog.ɵcmp=ng.VBU({type:FeedbackDialog,selectors:[['next-native-feedback-modal']],standalone:true,features:[ng.aNF],dependencies:[dialog.BI,dialog.Yi,dialog.E7,nativeButton,nativeInput,select,option,checkbox],decls,vars,consts,template(f,c){if(f&1)nodes.forEach(n=>create(n,c));if(f&2){let last=0;for(const n of updates){if(n.index!==last)ng.R7$(n.index-last);last=n.index;if(n.text)ng.JRh(n.text(c));else for(const [key,fn] of Object.entries(n.b)){if(key[0]==='@')ng.BMQ(key.slice(1),fn(c));else ng.Y8G(key,fn(c))}}}},styles:[...accountInputStyles,'.next-feedback-native-content{display:flex;flex-direction:column;gap:12px;max-height:calc(100vh - 150px)}.next-feedback-native-content p{margin:0}.next-feedback-field{display:flex;flex-direction:column;gap:8px}.next-feedback-field .couponcode-input.next-feedback-textarea{box-sizing:border-box;width:100%!important;min-height:120px;height:120px;padding:12px!important;resize:none;background:var(--primary-800)!important;border:var(--input-border)!important;border-bottom:var(--input-border-bottom-width) solid var(--input-border-bottom-color)!important}.next-feedback-count{text-align:end}.next-feedback-native-content mat-checkbox[hidden]{display:none!important}.next-feedback-native-content mat-checkbox{white-space:normal}.next-feedback-status{min-height:25px}']});
 function open(){if(active)return;const service=inj.get(dialog.bZ);const ref=service.open(FeedbackDialog,{width:'560px',maxWidth:'calc(100vw - 40px)',maxHeight:'calc(100vh - 32px)',autoFocus:'dialog',hasBackdrop:true,disableClose:true,restoreFocus:true,ariaLabel:w('title')});active=ref;ref.componentInstance.init();ref.afterClosed().subscribe(()=>{if(active===ref)active=null});app.tick()}
 return {open};
};
