const {chromium}=require('playwright');const sl=ms=>new Promise(r=>setTimeout(r,ms));const addMedia=require('./_media.js');
(async()=>{const b=await chromium.launch({args:['--use-angle=swiftshader','--enable-unsafe-swiftshader']});const pg=await b.newPage({viewport:{width:1600,height:900}});const errs=[];pg.on('pageerror',e=>errs.push(e.message));
await pg.goto('http://localhost:8766/test.html',{waitUntil:'networkidle'});await pg.evaluate(()=>localStorage.clear());await pg.reload({waitUntil:'networkidle'});await sl(1500);await addMedia(pg,'Test video');await addMedia(pg,'Overlay');await sl(800);
const p=await pg.$$eval('.tl-bar',x=>{const b=x.find(b=>/Overlay/.test(b.textContent));const r=b.getBoundingClientRect();return [r.left+30,r.top+r.height/2]});await pg.mouse.click(p[0],p[1]);await sl(500);
console.log(await pg.evaluate(()=>({bars:[...document.querySelectorAll('.tl-bar')].map(b=>b.textContent+':'+b.querySelector('.tl-th').classList.contains('al')),props:document.querySelector('.thumb')?.classList.contains('al')})));
const r=await pg.$$eval('.tl-bar',x=>{const b=x.find(b=>/Overlay/.test(b.textContent));const r=b.getBoundingClientRect();return [r.left,r.top-30,r.width,r.height+60]});
await pg.screenshot({path:'/tmp/t/al.png',clip:{x:r[0],y:r[1],width:300,height:r[3]}});
console.log(errs.length?errs:'no errors');await b.close()})();
