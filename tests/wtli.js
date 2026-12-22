const {chromium}=require('playwright');const sl=ms=>new Promise(r=>setTimeout(r,ms));const addMedia=require('./_media.js');
(async()=>{const b=await chromium.launch({args:['--use-angle=swiftshader','--enable-unsafe-swiftshader']});const pg=await b.newPage({viewport:{width:1600,height:900}});const errs=[];pg.on('pageerror',e=>errs.push(e.message));
await pg.goto('http://localhost:8766/test.html',{waitUntil:'networkidle'});await pg.evaluate(()=>localStorage.clear());await pg.reload({waitUntil:'networkidle'});await sl(1500);await addMedia(pg,'Overlay');await sl(500);
await pg.evaluate(()=>{const L=__d.layers[0];__d.setT(L.in);__d.setKey(L,'opacity',L.in)});await sl(200);
const p=await pg.$$eval('.tl-bar',x=>{const r=x[0].getBoundingClientRect();return [r.left+30,r.top+r.height/2]});await pg.mouse.click(p[0],p[1]);await sl(150);await pg.keyboard.press('u');await sl(600);
await pg.evaluate(()=>__d.setT(__d.layers[0].in+20));await sl(300);
const row=await pg.evaluate(()=>{const n=document.querySelector('.tl-name.sub[data-g=opacity]');if(!n)return null;const r=n.getBoundingClientRect();return [r.left+40,r.top+r.height/2]});console.log('row',row);
await pg.mouse.move(row[0],row[1]);await sl(100);await pg.keyboard.press('i');await sl(300);
console.log('keys',await pg.evaluate(()=>__d.layers[0].keys.opacity.map(k=>k.f)));console.log(errs.length?errs:'no errors');await b.close()})();
