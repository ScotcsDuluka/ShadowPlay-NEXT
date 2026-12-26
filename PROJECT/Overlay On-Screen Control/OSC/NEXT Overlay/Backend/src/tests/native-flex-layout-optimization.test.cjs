'use strict';
const test=require('node:test'),assert=require('node:assert/strict'),fs=require('node:fs'),path=require('node:path'),vm=require('node:vm');
const {anchor,replacement}=require('../Module/NativeUI/native-flex-layout-optimization.cjs');
function probe(layout,{direction,wrap,parent=true}={}){
  const counts={direction:0,wrap:0,lookup:0};
  const target={direction,wrap,parentElement:parent?{}:null,layoutConfig:{addFlexToParent:true},
    marshal:{getValue(_,key){assert.equal(key,'layout');counts.lookup++;return layout;}},
    getFlexFlowDirection(){counts.direction++;return 'column-reverse';},
    hasWrap(){counts.wrap++;return true;}
  };
  const context=vm.createContext({target});
  const fn=vm.runInContext('({'+replacement+'return {direction:Ae,wrap:Lt,rows:qe};}}).updateWithValue',context);
  const out=fn.call(target,'1 1 auto');
  return {out:JSON.parse(JSON.stringify(out)),counts};
}
test('explicit row/column layout avoids all computed flex-style reads',()=>{
  assert.deepEqual(probe('row wrap'),{out:{direction:'row',wrap:true,rows:true},counts:{direction:0,wrap:0,lookup:1}});
  assert.deepEqual(probe('column-reverse nowrap'),{out:{direction:'column-reverse',wrap:false,rows:false},counts:{direction:0,wrap:0,lookup:1}});
  assert.deepEqual(probe('row'),{out:{direction:'row',wrap:false,rows:true},counts:{direction:0,wrap:0,lookup:1}});
});
test('unknown, external CSS, and wrap-reverse retain original fallback',()=>{
  for(const value of [undefined,'','custom','row wrap-reverse','row invalid extra',{}]){
    assert.deepEqual(probe(value),{out:{direction:'column-reverse',wrap:true,rows:false},counts:{direction:1,wrap:1,lookup:1}});
  }
  assert.deepEqual(probe(undefined,{parent:false}),{out:{direction:'column-reverse',wrap:true,rows:false},counts:{direction:1,wrap:1,lookup:0}});
});
test('previously resolved state is not overwritten and responsive subscription remains native',()=>{
  assert.deepEqual(probe('row',{direction:'column',wrap:true}),{out:{direction:'column',wrap:true,rows:false},counts:{direction:0,wrap:0,lookup:0}});
  assert.deepEqual(probe('row wrap',{direction:'column'}),{out:{direction:'column',wrap:true,rows:false},counts:{direction:0,wrap:0,lookup:1}});
  const manifest=JSON.parse(fs.readFileSync(path.join(__dirname,'../Module/NativeUI/native-overlay-edits.json'),'utf8'));
  assert.ok(manifest.edits.some(e=>e.anchor===anchor&&e.replacement===replacement));
});
