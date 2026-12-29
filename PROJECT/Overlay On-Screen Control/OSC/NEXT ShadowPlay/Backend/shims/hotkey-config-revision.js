'use strict';
const crypto=require('crypto');
const epoch=crypto.randomBytes(8).toString('hex');
let sequence=0;
const waiters=new Set();
function current(){return epoch+'-'+sequence;}
function bump(){
 sequence++;
 const next=Array.from(waiters);
 for(const wake of next) wake();
}
module.exports={current,bump,waiters};

