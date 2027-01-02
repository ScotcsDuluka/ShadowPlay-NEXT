const fs=require('fs'),vm=require('vm'),assert=require('node:assert/strict');
const html=fs.readFileSync('assets/setup.html','utf8'), script=html.split('<script>')[1].split('</script>')[0];
new vm.Script(script);
const logic=script.slice(0,script.indexOf('// Exact CBT'))+script.slice(script.indexOf("$('dragRegion')"));
function setup(init){
 let nodes={},calls=[];
 const get=id=>nodes[id]??={classList:{toggle(){},add(){},remove(){}},addEventListener(){},items:[],replaceChildren(){this.items=[]},get length(){return this.items.length},add(o){this.items.push(o);if(this.items.length===1)this.value=o.value}};
 const window={ipc:{postMessage(x){calls.push(JSON.parse(x))}}};
 vm.runInNewContext(logic,{window,document:{getElementById:get},Option:function(text,value){this.value=value;this.text=text}});
 assert.equal(calls[0].action,'ready');assert.ok(get('next').disabled);
 get('next').onclick();assert.equal(calls.length,1);
 const receive=window.receiveSetup;
 receive({kind:'loading',message:'Checking'});assert.equal(get('loading').textContent,'Checking');
 receive({kind:'init',...init});
 return {receive,get,calls,next:()=>get('next').onclick()};
}
for(let installed of [false,true]){
 let p=setup({direct:true,installed,build:false});
 assert.equal(p.get('mode').value,'global');assert.equal(p.get('mode').length,installed?2:1);
 p.receive({kind:'availability',stable:true,installed});
 assert.ok(p.get('mode').items.every(item=>item.value!=='stable'));
 assert.ok(p.get('loading').textContent.includes('without signing in'));
 p.next();assert.deepEqual(p.calls.at(-1),{action:'connect-package'});
 p.receive({kind:'package-status',ready:true});p.next();assert.equal(p.calls.at(-1).action,'install-pinned');
 p.get('cancel').onclick();assert.equal(p.calls.at(-1).action,'cancel-install');
 p.receive({kind:'cancel-result',accepted:true});p.receive({kind:'install-result',cancelled:true});
 assert.equal(p.get('packageState').textContent,'Cancelled');assert.notEqual(p.calls.at(-1).action,'close');
 console.log('PASS Welcome, Global only, Install, Cancel installed='+installed);
}
for(let state of [{direct:true,installed:true,build:true},{maintenance:true}]){
 let p=setup(state); assert.equal(p.calls.length,1);p.next();assert.equal(p.calls.at(-1).action,'uninstall');
 p.receive({kind:'stop',message:'Maintenance closed'});assert.ok(p.get('next').disabled);
 console.log('PASS confirmed maintenance route '+JSON.stringify(state));
}
let p=setup({advanced:true});assert.equal(p.calls.at(-1).action,'connect-package');assert.equal(p.get('packageState').textContent,'Connecting...');
p.receive({kind:'package-status',ready:true});p.next();p.receive({kind:'cancel-result',accepted:false});assert.match(p.get('workingText').textContent,/verification/);console.log('PASS Advanced status and sealed Cancel');
p=setup({direct:false});assert.equal(p.get('mode').length,1);p.next();assert.deepEqual(p.calls.at(-1),{action:'connect-package'});console.log('PASS Launcher ticket');
p=setup({direct:true,installed:true});p.next();p.receive({kind:'package-status',ready:true,resume:true});
assert.equal(p.get('next').textContent,'Repair');p.next();
assert.equal(p.get('workingTitle').textContent,'Review repair');
p.receive({kind:'install-result',cancelled:true});
assert.match(p.get('packageMessage').textContent,/No service was started/);
console.log('PASS stopped service review and repair cancel');
p=setup({direct:false,installed:true});
p.next();
p.receive({kind:'package-status',ready:false,state:'Unavailable',message:'Build unavailable'});
assert.equal(p.get('packageState').textContent,'Unavailable');
assert.equal(p.get('next').textContent,'Retry');
p.next();assert.equal(p.calls.at(-1).action,'connect-package');
assert.ok(!p.calls.some(x=>x.action==='install-pinned'));
console.log('PASS unavailable remains Retry, no install');

