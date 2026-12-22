// a key on the clip's right edge is yellow like one on the left edge; one frame further out is red (Magnus 2026-12-22)
const {chromium}=require('playwright');const sl=ms=>new Promise(r=>setTimeout(r,ms));const addMedia=require('./_media.js');
(async()=>{const b=await chromium.launch({args:['--use-angle=swiftshader','--enable-unsafe-swiftshader']});const pg=await b.newPage({viewport:{width:1600,height:900}});const errs=[];pg.on('pageerror',e=>errs.push(e.message));
await pg.goto('http://localhost:8766/test.html',{waitUntil:'networkidle'});await pg.evaluate(()=>localStorage.clear());await pg.reload({waitUntil:'networkidle'});await sl(1500);
await addMedia(pg,'Test video');await sl(800);
const r=await pg.evaluate(()=>{const L=__d.layers[0];return [L.in,L.out]});
await pg.evaluate(([a,o])=>{const L=__d.layers[0];L.keys={opacity:[{f:a,v:1},{f:o,v:.5},{f:o+1,v:.2},{f:a-1,v:1}]};L.tlPin=true;__d.selSet&&0},r);
const bar=await pg.$$eval('.tl-bar',x=>{const q=x[0].getBoundingClientRect();return [q.left+40,q.top+q.height/2]});await pg.mouse.click(...bar);await sl(150);await pg.keyboard.press('u');await sl(700);
const ks=await pg.evaluate(()=>[...document.querySelectorAll('.tl-key:not(.sum)')].map(k=>[+k.dataset.f,k.classList.contains('out')]));
const m=new Map(ks);const ok=m.get(r[0])===false&&m.get(r[1])===false&&m.get(r[1]+1)===true&&m.get(r[0]-1)===true;
console.log(JSON.stringify({r,ks}));console.log(errs.length?'ERR '+errs:'no errors');console.log(ok?'PASS':'FAIL');await b.close()})();
