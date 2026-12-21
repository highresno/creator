const {chromium}=require('playwright');const sl=ms=>new Promise(r=>setTimeout(r,ms));const addMedia=require('./_media.js');
(async()=>{const b=await chromium.launch({args:['--use-angle=swiftshader','--enable-unsafe-swiftshader']});const pg=await b.newPage({viewport:{width:1600,height:900}});const errs=[];pg.on('pageerror',e=>errs.push(e.message));
await pg.goto('http://localhost:8766/test.html',{waitUntil:'networkidle'});await pg.evaluate(()=>localStorage.clear());await pg.reload({waitUntil:'networkidle'});await sl(1500);
await addMedia(pg,'Test video');await addMedia(pg,'Overlay');await sl(500);
await pg.mouse.move(600,300);await pg.keyboard.press('Control+Space');await sl(200);await pg.keyboard.type('New solid');await sl(200);await pg.keyboard.press('Enter');await sl(1500);
console.log('before',await pg.evaluate(()=>__d.layers.length));await sl(1500);
const t0=Date.now();await pg.reload({waitUntil:'domcontentloaded',timeout:15000}).catch(e=>console.log('reload err',e.message));await sl(3000);
const r=await Promise.race([pg.evaluate(()=>typeof __d!=='undefined'?__d.layers.length:'no __d'),new Promise(r=>setTimeout(()=>r('HUNG'),8000))]);
console.log('after reload',r,Date.now()-t0,'ms');console.log(errs.length?errs:'no errors');await b.close()})();
