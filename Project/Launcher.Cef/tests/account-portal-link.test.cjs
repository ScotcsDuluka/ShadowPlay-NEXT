'use strict';
const test=require('node:test');
const assert=require('node:assert/strict');
const fs=require('node:fs');
const path=require('node:path');
const root=path.join(__dirname,'..');
const html=fs.readFileSync(path.join(root,'ui/index.html'),'utf8');
const app=fs.readFileSync(path.join(root,'ui/app.js'),'utf8');
const css=fs.readFileSync(path.join(root,'ui/quick-ui.css'),'utf8');
const handler=fs.readFileSync(path.join(root,'src/launcher_query_handler.cpp'),'utf8');
const i18n=fs.readFileSync(path.join(root,'ui/i18n.js'),'utf8');

test('account entry is present on the three-tab Launcher without new login fields',()=>{
  assert.match(html,/id="btnAccount"/);
  assert.match(html,/data-i18n="accountPortal"/);
  assert.match(css,/\.quick-account-button/);
  assert.doesNotMatch(html,/id="account-password"/);
});
test('account button opens only the fixed HTTPS external browser portal',()=>{
  assert.match(app,/rpc\('LAUNCHER_OPEN_ACCOUNT_PORTAL'\)/);
  assert.match(handler,/if \(cmd == "LAUNCHER_OPEN_ACCOUNT_PORTAL"\)/);
  assert.ok(handler.includes('L"https://duluka-community.pages.dev/account/?from=community"'));
  assert.match(handler,/ShellExecuteW\(NULL, L"open"/);
  assert.match(handler,/frame_url != launch->trusted_url/);
  assert.doesNotMatch(app,/localStorage\.(setItem|getItem)\([^\n]*password/);
});
test('English and Thai labels describe the external account entry',()=>{
  assert.match(i18n,/accountPortal: 'ACCOUNT/);
  assert.match(i18n,/accountPortal: 'บัญชีผู้ใช้/);
  assert.match(i18n,/accountPortalHint:/);
});

test('production native WWW uses original toolbar and Material selector',()=>{
 const native=fs.readFileSync(path.join(root,'package-desktop-native-review.cjs'),'utf8');
 assert.match(native,/adapt\(toolbar,Title,/);
 assert.doesNotMatch(native,/data\.toolbar\.login=data\.toolbar\.login/); const th=JSON.parse(fs.readFileSync(path.join(root,'www/assets/i18n/th_TH.json'),'utf8')),en=JSON.parse(fs.readFileSync(path.join(root,'www/assets/i18n/en_US.json'),'utf8')); assert.equal(th.toolbar.login,'\u0e40\u0e02\u0e49\u0e32\u0e2a\u0e39\u0e48\u0e23\u0e30\u0e1a\u0e1a');assert.equal(en.toolbar.login,'Log in');
 assert.match(native,/adapt\(nativeTheme\.ɵcmp,EnginePreference,\(\)=>true\)/);
 assert.match(native,/control\.disabled=!allowed/);
 assert.match(native,/control\.value=x\.selectedTheme/);
 assert.doesNotMatch(native,/engineChoice=node\(/);
 assert.match(native,/request\('LAUNCHER_OPEN_ACCOUNT_PORTAL'\)/);
 assert.match(native,/this\.user=\{isAuthenticated:false\}/);
});

test('native login modal uses original Angular Material components and never opens portal on entry',()=>{
 const native=fs.readFileSync(path.join(root,'package-desktop-native-review.cjs'),'utf8');
 assert.match(native,/dialogs\.open\(NextAccountModal/);assert.match(native,/hasBackdrop:true/);assert.match(native,/restoreFocus:true/);
 assert.match(native,/nativeDialog=req\(26537\), nativeButton=req\(47973\)\.iV,nativeInput=req\(50599\)\.fg/);
 assert.match(native,/accountInputStyles=JSON\.parse/);
 assert.match(native,/'next-login-user','type','text','matInput','','autocomplete','off'/);
 assert.match(native,/'next-login-password','type','password','matInput','','autocomplete','new-password'/);
 assert.match(native,/ng\.EFF\(27,'GitHub'\)/);assert.match(native,/ng\.EFF\(30,'Google'\)/);assert.match(native,/ng\.EFF\(33,'Discord'\)/);
 assert.match(native,/preview\(\)\{this\.clearPreview\(\);this\.message/);assert.match(native,/async portal\(\).*request\('LAUNCHER_OPEN_ACCOUNT_PORTAL'\)/);assert.doesNotMatch(native,/accountStyle=document\.createElement/);
});
test('account input contrast uses original Launcher tokens and branded native provider icons',()=>{
 const native=fs.readFileSync(path.join(root,'package-desktop-native-review.cjs'),'utf8');
 assert.match(native,/background-color:var\(--primary-800\)/);assert.match(native,/border-bottom:var\(--input-border-bottom-width\) solid var\(--input-border-bottom-color\)/);
 for(const provider of ['github','google','discord'])assert.match(native,new RegExp('next_provider_'+provider));
 assert.match(native,/nativeButton,nativeInput,icons\.An/);
});
test('localized placeholders, native eye toggles and bounded provider SVGs',()=>{
 const native=fs.readFileSync(path.join(root,'package-desktop-native-review.cjs'),'utf8');
 assert.match(native,/Y8G\('placeholder',t\('nextLauncher.accountLoginId'\)\)/);
 assert.match(native,/Y8G\('placeholder',t\('nextLauncher.accountPassword'\)\)/);
 assert.match(native,/togglePassword\(\)\{this.showPassword=!this.showPassword/);
 assert.match(native,/c.showPassword\?'eye_off':'eye'/);
 assert.match(native,/next-provider-icon svg\{width:16px!important;height:16px!important/);
 assert.doesNotMatch(native,/Sample only/);
});