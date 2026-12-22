// the Audio row is always first under a clip with sound, however rows were opened (Magnus 2026-12-22)
const {chromium}=require('playwright');const sl=ms=>new Promise(r=>setTimeout(r,ms));const addMedia=require('./_media.js');
(async()=>{const b=await chromium.launch({args:['--use-angle=swiftshader','--enable-unsafe-swiftshader']});const pg=await b.newPage({viewport:{width:1600,height:900}});const errs=[];pg.on('pageerror',e=>errs.push(e.message));
let fails=0;const ok=(n,c,x)=>{console.log((c?'PASS ':'FAIL ')+n+(x!==undefined?' '+JSON.stringify(x):''));if(!c)fails++};
await pg.goto('http://localhost:8766/test.html',{waitUntil:'networkidle'});await pg.evaluate(()=>localStorage.clear());await pg.reload({waitUntil:'networkidle'});await sl(1500);
await addMedia(pg,'Test video');await sl(600);
await pg.evaluate(()=>{const L=__d.layers.find(L=>L.audio);L.keys={opacity:[{f:L.in+5,v:1}],position:[{f:L.in+5,v:[0,0]}]}});await sl(300);
const bb=await pg.evaluate(()=>{const q=document.querySelector('.tl-bar').getBoundingClientRect();return [q.x+q.width/2,q.y+q.height/2]});await pg.mouse.click(...bb);await sl(200);
const rows=()=>pg.evaluate(()=>[...document.querySelectorAll('.tl-name.sub')].map(n=>n.dataset.g));
await pg.keyboard.press('u');await sl(500);let r=await rows();ok('U: Audio first',r[0]==='volume'&&r.length===3,r);
await pg.keyboard.press('u');await sl(500);await pg.keyboard.press('u');await sl(60);await pg.keyboard.press('u');await sl(500);r=await rows();ok('U U: Audio group first',r[0]==='grp:au',r);
console.log(errs.length?errs:'no errors',fails+' failed');await b.close()})();
