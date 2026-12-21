const {chromium}=require('playwright');const sl=ms=>new Promise(r=>setTimeout(r,ms));const addMedia=require('./_media.js');
(async()=>{const b=await chromium.launch({args:['--use-angle=swiftshader','--enable-unsafe-swiftshader']});const pg=await b.newPage({viewport:{width:1600,height:900}});const errs=[];pg.on('pageerror',e=>errs.push(e.message));
await pg.goto('http://localhost:8766/test.html',{waitUntil:'networkidle'});await pg.evaluate(()=>localStorage.clear());await pg.reload({waitUntil:'networkidle'});await sl(1500);await addMedia(pg,'Overlay');await addMedia(pg,'Test video');await sl(500);
for(const key of ['Delete','x']){const p=await pg.$$eval('.tl-bar',x=>{const r=x[0].getBoundingClientRect();return [r.left+30,r.top+r.height/2]});await pg.mouse.click(p[0],p[1]);await sl(300);
await pg.keyboard.press(key);await sl(400);console.log(key,'layers left',await pg.evaluate(()=>__d.layers.length))}
console.log(errs.length?errs:'no errors');await b.close()})();
