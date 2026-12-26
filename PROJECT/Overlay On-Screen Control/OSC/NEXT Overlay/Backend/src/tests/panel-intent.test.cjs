const test=require('node:test'),assert=require('node:assert/strict');
const {attachPanelIntent}=require('../Module/NativeUI/native-panel-intent.cjs');
function harness(delay=150){
 let clock=0,queue=[],calls=[];
 const env={Date:{now:()=>clock},setTimeout(fn,ms){let t={fn,at:clock+ms};queue.push(t);return t;},clearTimeout(t){queue=queue.filter(x=>x!==t);}};
 const tick=(ms)=>{const end=clock+ms;for(;;){queue.sort((a,b)=>a.at-b.at);if(!queue[0]||queue[0].at>end)break;const t=queue.shift();clock=t.at;t.fn();}clock=end;}
 const service={openWithInput:false,transitioning:false,router:{url:'/',getCurrentNavigation:()=>service.transitioning?{}:null},logger:{warn:()=>{}},pathSegments:[],startingStateName:'main',
  openOSC(target){calls.push('open:'+target);service.transitioning=true;env.setTimeout(()=>{service.openWithInput=true;service.router.url=target;service.transitioning=false},delay)},
  closeOSC(){calls.push('close');service.transitioning=true;env.setTimeout(()=>{service.openWithInput=false;service.router.url='/';service.transitioning=false},delay)},
  navigationService:{navigate(args){let route=args[0].outlets.igo.slice(0,-1).join('/');calls.push('switch:'+route);service.transitioning=true;return new Promise(resolve=>env.setTimeout(()=>{service.router.url=route;service.transitioning=false;resolve(true)},delay));}}
 };
 const controller=attachPanelIntent(service,env);
 return {controller,service,calls,tick};
}
test('F2 → F3 while opening F2 switches directly, remains visible',()=>{const h=harness();h.controller.toggle('photo');h.tick(25);h.controller.toggle('filter');h.tick(600);assert.deepEqual(h.calls,['open:sidebar/nvcamera/photo-mode','switch:sidebar/nvcamera/game-filters']);assert.equal(h.controller.snapshot().actual,'filter');assert.equal(h.service.openWithInput,true);});
test('F3 → F2 while opening F3 and same page toggle closes',()=>{const h=harness();h.controller.toggle('filter');h.tick(25);h.controller.toggle('photo');h.tick(600);assert.equal(h.controller.snapshot().actual,'photo');h.controller.toggle('photo');h.tick(400);assert.equal(h.controller.snapshot().actual,'closed');});
test('Alt+Z close supersedes pending specialist switch',()=>{const h=harness(450);h.controller.toggle('photo');h.tick(50);h.controller.toggle('filter');h.tick(50);h.controller.set('closed');h.tick(1800);assert.deepEqual(h.calls,['open:sidebar/nvcamera/photo-mode','close']);assert.equal(h.controller.snapshot().actual,'closed');});
test('rapid F2 F3 F2 preserves final target and never closes between panels',()=>{const h=harness();h.controller.toggle('photo');h.controller.toggle('filter');h.controller.toggle('photo');h.tick(900);assert.equal(h.controller.snapshot().actual,'photo');assert.deepEqual(h.calls,['open:sidebar/nvcamera/photo-mode']);});
test('close during route switch then reopen main, latest intent wins',()=>{const h=harness();h.controller.toggle('photo');h.tick(500);h.controller.toggle('filter');h.tick(25);h.controller.set('closed');h.controller.set('main');h.tick(900);assert.equal(h.controller.snapshot().actual,'main');assert.deepEqual(h.calls,['open:sidebar/nvcamera/photo-mode','switch:sidebar/nvcamera/game-filters','switch:sidebar/main-menu']);});
test('normal main menu to filter then photo uses direct route switches',()=>{const h=harness();h.controller.set('main');h.tick(400);h.controller.toggle('filter');h.tick(400);h.controller.toggle('photo');h.tick(400);assert.equal(h.controller.snapshot().actual,'photo');assert.equal(h.calls.filter(x=>x==='close').length,0);});

