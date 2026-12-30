'use strict';
// Candidate only: authentic OSC controls, authoritative provider contract.
// Never touch the vendor bundle or claim a screenshot succeeded from UI state.
const copy = {
 ar_SA:'تم النسخ إلى الحافظة. اضغط Ctrl+V للصق.',
 bg_BG:'Копирано в клипборда. Натиснете Ctrl+V за поставяне.',
 cs_CZ:'Zkopírováno do schránky. Vložte pomocí Ctrl+V.',
 da_DK:'Kopieret til udklipsholderen. Tryk på Ctrl+V for at indsætte.',
 de_DE:'In die Zwischenablage kopiert. Mit Strg+V einfügen.',
 el_GR:'Αντιγράφηκε στο πρόχειρο. Πατήστε Ctrl+V για επικόλληση.',
 en_GB:'Copied to clipboard. Press Ctrl+V to paste.',
 en_US:'Copied to clipboard. Press Ctrl+V to paste.',
 es_ES:'Copiado al portapapeles. Pulsa Ctrl+V para pegar.',
 es_MX:'Copiado al portapapeles. Presiona Ctrl+V para pegar.',
 fi_FI:'Kopioitu leikepöydälle. Liitä painamalla Ctrl+V.',
 fr_FR:'Copié dans le presse-papiers. Appuyez sur Ctrl+V pour coller.',
 hr_HR:'Kopirano u međuspremnik. Pritisnite Ctrl+V za lijepljenje.',
 hu_HU:'A vágólapra másolva. Beillesztés: Ctrl+V.',
 it_IT:'Copiato negli appunti. Premi Ctrl+V per incollare.',
 ja_JP:'クリップボードにコピーしました。Ctrl+V で貼り付けてください。',
 ko_KR:'클립보드에 복사했습니다. Ctrl+V를 눌러 붙여넣으세요.',
 nb_NO:'Kopiert til utklippstavlen. Trykk Ctrl+V for å lime inn.',
 nl_NL:'Gekopieerd naar klembord. Druk op Ctrl+V om te plakken.',
 pl_PL:'Skopiowano do schowka. Naciśnij Ctrl+V, aby wkleić.',
 pt_BR:'Copiado para a área de transferência. Pressione Ctrl+V para colar.',
 pt_PT:'Copiado para a área de transferência. Prima Ctrl+V para colar.',
 ro_RO:'Copiat în clipboard. Apăsați Ctrl+V pentru a lipi.',
 ru_RU:'Скопировано в буфер обмена. Нажмите Ctrl+V для вставки.',
 sk_SK:'Skopírované do schránky. Vložte stlačením Ctrl+V.',
 sl_SI:'Kopirano v odložišče. Za lepljenje pritisnite Ctrl+V.',
 sv_SE:'Kopierat till Urklipp. Tryck på Ctrl+V för att klistra in.',
 th_TH:'คัดลอกลงคลิปบอร์ดแล้ว กด Ctrl+V เพื่อวาง',
 tr_TR:'Panoya kopyalandı. Yapıştırmak için Ctrl+V tuşlarına basın.',
 uk_UA:'Скопійовано до буфера обміну. Натисніть Ctrl+V, щоб вставити.',
 zh_CN:'已复制到剪贴板。按 Ctrl+V 粘贴。',
 zh_TW:'已複製到剪貼簿。按 Ctrl+V 貼上。'
};
const failure = {"ar_SA":["\u0641\u0634\u0644 \u0627\u0644\u062a\u0642\u0627\u0637 \u0627\u0644\u0634\u0627\u0634\u0629","\u0627\u0646\u0642\u0637\u0639 \u0627\u0644\u0627\u062a\u0635\u0627\u0644 \u0628\u0627\u0644\u0634\u0627\u0634\u0629"],"bg_BG":["\u041d\u0435\u0443\u0441\u043f\u0435\u0448\u043d\u0430 \u0435\u043a\u0440\u0430\u043d\u043d\u0430 \u0441\u043d\u0438\u043c\u043a\u0430","\u0412\u0440\u044a\u0437\u043a\u0430\u0442\u0430 \u0441 \u043c\u043e\u043d\u0438\u0442\u043e\u0440\u0430 \u0435 \u043f\u0440\u0435\u043a\u044a\u0441\u043d\u0430\u0442\u0430"],"cs_CZ":["Sn\u00edmek obrazovky se nezda\u0159il","Spojen\u00ed s monitorem bylo p\u0159eru\u0161eno"],"da_DK":["Sk\u00e6rmbillede mislykkedes","Forbindelsen til sk\u00e6rmen blev afbrudt"],"de_DE":["Screenshot fehlgeschlagen","Monitorverbindung unterbrochen"],"el_GR":["\u0391\u03c0\u03bf\u03c4\u03c5\u03c7\u03af\u03b1 \u03c3\u03c4\u03b9\u03b3\u03bc\u03b9\u03cc\u03c4\u03c5\u03c0\u03bf\u03c5 \u03bf\u03b8\u03cc\u03bd\u03b7\u03c2","\u0397 \u03c3\u03cd\u03bd\u03b4\u03b5\u03c3\u03b7 \u03bc\u03b5 \u03c4\u03b7\u03bd \u03bf\u03b8\u03cc\u03bd\u03b7 \u03b4\u03b9\u03b1\u03ba\u03cc\u03c0\u03b7\u03ba\u03b5"],"en_GB":["Screenshot failed","Monitor connection lost"],"en_US":["Screenshot failed","Monitor connection lost"],"es_ES":["Error al capturar la pantalla","Se perdi\u00f3 la conexi\u00f3n con el monitor"],"es_MX":["Error al capturar la pantalla","Se perdi\u00f3 la conexi\u00f3n con el monitor"],"fi_FI":["Kuvakaappaus ep\u00e4onnistui","N\u00e4yt\u00f6n yhteys katkesi"],"fr_FR":["\u00c9chec de la capture d\u2019\u00e9cran","Connexion au moniteur perdue"],"hr_HR":["Snimka zaslona nije uspjela","Prekinuta je veza s monitorom"],"hu_HU":["A k\u00e9perny\u0151k\u00e9p k\u00e9sz\u00edt\u00e9se sikertelen","Megszakadt a kapcsolat a monitorral"],"it_IT":["Acquisizione schermata non riuscita","Connessione al monitor persa"],"ja_JP":["\u30b9\u30af\u30ea\u30fc\u30f3\u30b7\u30e7\u30c3\u30c8\u306b\u5931\u6557\u3057\u307e\u3057\u305f","\u30e2\u30cb\u30bf\u30fc\u3068\u306e\u63a5\u7d9a\u304c\u5207\u65ad\u3055\u308c\u307e\u3057\u305f"],"ko_KR":["\uc2a4\ud06c\ub9b0\uc0f7 \ucea1\ucc98 \uc2e4\ud328","\ubaa8\ub2c8\ud130 \uc5f0\uacb0\uc774 \ub04a\uc5b4\uc84c\uc2b5\ub2c8\ub2e4"],"nb_NO":["Skjermbildet mislyktes","Tilkoblingen til skjermen ble brutt"],"nl_NL":["Schermafbeelding mislukt","Verbinding met de monitor verbroken"],"pl_PL":["Nie uda\u0142o si\u0119 wykona\u0107 zrzutu ekranu","Utracono po\u0142\u0105czenie z monitorem"],"pt_BR":["Falha na captura de tela","Conex\u00e3o com o monitor perdida"],"pt_PT":["Falha na captura de ecr\u00e3","Liga\u00e7\u00e3o ao monitor perdida"],"ro_RO":["Captura de ecran a e\u0219uat","Conexiunea cu monitorul a fost pierdut\u0103"],"ru_RU":["\u041d\u0435 \u0443\u0434\u0430\u043b\u043e\u0441\u044c \u0441\u0434\u0435\u043b\u0430\u0442\u044c \u0441\u043d\u0438\u043c\u043e\u043a \u044d\u043a\u0440\u0430\u043d\u0430","\u0421\u043e\u0435\u0434\u0438\u043d\u0435\u043d\u0438\u0435 \u0441 \u043c\u043e\u043d\u0438\u0442\u043e\u0440\u043e\u043c \u043f\u043e\u0442\u0435\u0440\u044f\u043d\u043e"],"sk_SK":["Sn\u00edmka obrazovky zlyhala","Spojenie s monitorom bolo preru\u0161en\u00e9"],"sl_SI":["Zajem zaslona ni uspel","Povezava z monitorjem je bila prekinjena"],"sv_SE":["Sk\u00e4rmdump misslyckades","Anslutningen till bildsk\u00e4rmen br\u00f6ts"],"th_TH":["\u0e08\u0e31\u0e1a\u0e20\u0e32\u0e1e\u0e2b\u0e19\u0e49\u0e32\u0e08\u0e2d\u0e44\u0e21\u0e48\u0e2a\u0e33\u0e40\u0e23\u0e47\u0e08","\u0e02\u0e32\u0e14\u0e01\u0e32\u0e23\u0e40\u0e0a\u0e37\u0e48\u0e2d\u0e21\u0e15\u0e48\u0e2d\u0e01\u0e31\u0e1a\u0e08\u0e2d\u0e20\u0e32\u0e1e"],"tr_TR":["Ekran g\u00f6r\u00fcnt\u00fcs\u00fc al\u0131namad\u0131","Monit\u00f6r ba\u011flant\u0131s\u0131 kesildi"],"uk_UA":["\u041d\u0435 \u0432\u0434\u0430\u043b\u043e\u0441\u044f \u0437\u0440\u043e\u0431\u0438\u0442\u0438 \u0437\u043d\u0456\u043c\u043e\u043a \u0435\u043a\u0440\u0430\u043d\u0430","\u0417\u2019\u0454\u0434\u043d\u0430\u043d\u043d\u044f \u0437 \u043c\u043e\u043d\u0456\u0442\u043e\u0440\u043e\u043c \u0432\u0442\u0440\u0430\u0447\u0435\u043d\u043e"],"zh_CN":["\u5c4f\u5e55\u622a\u56fe\u5931\u8d25","\u663e\u793a\u5668\u8fde\u63a5\u5df2\u65ad\u5f00"],"zh_TW":["\u87a2\u5e55\u64f7\u53d6\u5931\u6557","\u986f\u793a\u5668\u9023\u7dda\u5df2\u4e2d\u65b7"]};
const localeKey = '(raw=>{const v=String(raw||"en_US").replace("-","_");const keys=Object.keys('+JSON.stringify(copy)+');return keys.find(k=>k.toLowerCase()===v.toLowerCase())||keys.find(k=>k.toLowerCase().startsWith(v.toLowerCase().split("_")[0]+"_"))||"en_US"})';
module.exports=function(add,source){
 const meta='selectors:[["igo-settings"]],features:[i.Vt3],decls:19,vars:21';
 add('Screenshot Settings parent count',meta,meta.replace('decls:19,vars:21','decls:20,vars:22'));
 const constants='["style","display:flex;flex-direction:column;flex:0 0 auto"]],template:function(Jt,Rt){1&Jt&&(i.j41(0,"div",0)(15,"div",24)';
 add('Screenshot Settings native row constants',constants,constants.replace(']],template:','],["svgIcon","photo_camera","titleString","Screenshot Mode",3,"chevron","clicked"]],template:'));
 const before='(11,E,1,1,"nv-item-button",11)(12,g,1,0,"nv-divider",7)(13,R,1,1,"nv-item-button",12)';
 add('Screenshot row bottom of second settings group',before,
  '(11,E,1,1,"nv-item-button",11),i.j41(19,"nv-item-button",26),i.bIt("clicked",function(){return Rt.onNextScreenshotModeClicked()}),i.k0s(),i.DNE(12,g,1,0,"nv-divider",7)(13,R,1,1,"nv-item-button",12)');
 const update='i.R7$(3),i.Y8G("chevron",!0)("subtitleVisible",!0))}';
 add('Screenshot native chevron',update,update.replace('("subtitleVisible",!0))}', '("subtitleVisible",!0),i.R7$(),i.Y8G("chevron",!0))}'));
 const nav='onPluginsClicked(){return this.navigationService.navigate(["../settings/plugins"],{relativeTo:this.route.parent,skipLocationChange:!0},f.jby.settings)}';
 add('Screenshot native child navigation',nav,nav+'onNextScreenshotModeClicked(){return this.navigationService.navigate(["../settings/screenshot-mode"],{relativeTo:this.route.parent,skipLocationChange:!0},f.jby.settings)}');
 const dbg=source.indexOf('selectors:[["igo-debug"]]');
 if(dbg<0)throw Error('native debug page not found');
 const styleStart=source.indexOf('styles:[',dbg), styleEnd=source.indexOf(']})}}return rn})()',styleStart);
 if(styleEnd<0)throw Error('native debug CSS not found');
 const styles=source.slice(styleStart,styleEnd+1);
 const route='{path:"debug",component:(()=>{class rn extends r{constructor(Te,Jt,Rt,ei,tr)';
 const page='{path:"screenshot-mode",component:(()=>{class rn extends r{'+
 'constructor(Jt,Rt,ei){super(Jt,Rt,ei),super.bar("Screenshot Mode"),this.modeLabels=["Native Screenshot","Windows Capture (Snipping Tool)"],this.modeIndex=0,this.modeKnown=!1,this.busy=!0,this.detail="Loading..."}'+
 'ngOnInit(){super.ngOnInit(),this.nextModeLoad()}'+
 'onBackClicked(){return this.navigationService.navigate(["../settings/settings"],{relativeTo:this.route.parent,skipLocationChange:!0},f.jby.settings)}'+
 'nextRequest(method,payload,done){try{window.cefQuery({request:JSON.stringify({command:"QUERY_IPC_EXTENSION_MESSAGE",system:"CrimsonNative",module:"Duluka",method,payload}),onSuccess:raw=>{let value=null;try{value=JSON.parse(raw)}catch(_){}done(value)},onFailure:()=>done(null)})}catch(_){done(null)}}'+
 'nextApply(d){this.busy=!1;this.modeKnown=!!(d&&d.configKnown===!0&&(d.mode==="native"||d.mode==="windows")&&Number.isSafeInteger(d.revision)&&d.revision>=0);if(this.modeKnown){this.modeIndex=d.mode==="windows"?1:0;this.modeRevision=d.revision;this.detail=""}else this.detail="Screenshot settings unavailable"}'+
 'nextModeLoad(){this.busy=!0;this.nextRequest("GetScreenshotSettings",{},d=>this.nextApply(d))}'+
 'nextModeChanged(v){if(this.busy||!this.modeKnown||!Number.isInteger(v)||v<0||v>1||v===this.modeIndex)return;this.busy=!0;this.nextRequest("SetScreenshotMode",{mode:v===1?"windows":"native",expectedRevision:this.modeRevision},d=>{if(d&&d.configKnown===!0){this.nextApply(d)}else this.nextModeLoad()})}'+
 'static{this.\u0275fac=function(Jt){return new(Jt||rn)(i.rXU(f.o_p),i.rXU(l.nX),i.rXU(f.gZv))}}'+
 'static{this.\u0275cmp=i.VBU({type:rn,selectors:[["igo-next-screenshot-mode"]],features:[i.Vt3],decls:7,vars:5,'+
 'consts:[["fxLayout","column","fxFlex","",1,"settings-debug"],[1,"settings-container"],[1,"font-body1","nv-label","label-color"],[3,"selectionChanged","maxHeight","selection","input","disabled"],[1,"font-body2","font-color-secondary"]],'+
 'template:function(Jt,Rt){1&Jt&&(i.j41(0,"div",0)(1,"div",1)(2,"div",2),i.EFF(3,"Screenshot Mode"),i.k0s(),i.j41(4,"nv-dropdown",3),i.bIt("selectionChanged",function(tr){return Rt.nextModeChanged(tr)}),i.k0s(),i.j41(5,"div",4),i.EFF(6),i.k0s()()()),2&Jt&&(i.R7$(4),i.Y8G("maxHeight",300)("selection",Rt.modeIndex)("input",Rt.modeLabels)("disabled",Rt.busy||!Rt.modeKnown),i.R7$(2),i.JRh(Rt.detail))},dependencies:[ra.T,m.DJ,m.UI,Be.D9],'+styles+'})}}return rn})(),data:{level:2}},';
 add('Screenshot native debug-derived dropdown child',route,page+route);
 const shot='this.notifierService.show(U.Ed.ScreenshotSaved,"","","",$)';
 add('Screenshot notification carries clipboard success only from saved receipt',shot,shot.replace('"","","",$','"",A.captureSaved.clipboardCopied===!0?"NEXT_SCREENSHOT_CLIPBOARD_COPIED":"","",$'));
 const title='const Gi=this.nextGameCard?';
 add('Native screenshot explicit failure warning title',title,'const Gi=this.nextManaged&&ae.selection===113&&["monitor_disconnected","no_frame","protected_content","unavailable","failed","busy"].includes(ae.nextScreenshotFailure)?('+JSON.stringify(failure)+')['+localeKey+'(this.translateService.currentLang)][ae.nextScreenshotFailure==="monitor_disconnected"?1:0]:this.nextGameCard?');
 const subtitle='this.nextGpuSubtext=this.nextGameCard?';
 add('Native screenshot clipboard subtitle locale',subtitle,
 'this.nextScreenshotCard=ae.selection===10&&ae.arg2==="NEXT_SCREENSHOT_CLIPBOARD_COPIED"&&!!ae.thumb;this.nextGpuSubtext=this.nextScreenshotCard?('+JSON.stringify(copy)+')['+localeKey+'(this.translateService.currentLang)]:this.nextGameCard?');
 add('Native screenshot subtitle visible only for copied image','c.Y8G("ngIf",Ct.nextGpuCard))}', 'c.Y8G("ngIf",Ct.nextGpuCard||Ct.nextScreenshotCard))}');
  add('Screenshot uses original large notifier card','this.changeClass(this.nextGpuCard?"small":Sr>','this.changeClass(this.nextScreenshotCard?"large":this.nextGpuCard?"small":Sr>');
const css='.next-notifier-gpu[_nghost-%COMP%] .next-gpu-subtext[_ngcontent-%COMP%]{display:block;font-size:14px;line-height:1.35;font-weight:400;margin-top:2px;opacity:.85;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}';
 add('Native screenshot subtitle keeps native image card style',css,
 css+'.next-gpu-subtext[_ngcontent-%COMP%]{display:block;font-size:12px;line-height:1.3;opacity:.85;margin-top:3px;white-space:normal;overflow-wrap:anywhere}');
};
module.exports.copy=copy;
module.exports.failure=failure;

