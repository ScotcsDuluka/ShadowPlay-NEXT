'use strict';
// Reuse NEXT Overlay's existing Game Profile translations and native labels.
// Packaging serializes these strings into the Launcher translation namespace.
const path=require('path');
const base=path.join(__dirname,'../../_BUILD/Overlay On-Screen Control/OSC/NEXT Overlay');
const dictionary=require(path.join(base,'Backend/src/Base/Overlay-Base/Game Profiles/game-profile-locales.cjs'));
module.exports=Object.fromEntries(Object.entries(dictionary).map(([lang,words])=>{
  const native=require(path.join(base,'Frontend/osc/assets/i18n',lang+'.json'));
  const labels={back:native.commonLabels?.Back,save:native.confirmation?.save,details:native.nvcamera?.Details};
  for(const [key,value] of Object.entries(labels))if(typeof value!=='string'||!value)throw Error('Missing '+lang+' '+key);
  return [lang,{...words,...labels}];
}));
