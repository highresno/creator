const {chromium}=require('playwright');const sl=ms=>new Promise(r=>setTimeout(r,ms));const addMedia=require('./_media.js');
(async()=>{const b=await chromium.launch({args:['--use-angle=swiftshader','--enable-unsafe-swiftshader']});const pg=await b.newPage({viewport:{width:1600,height:900}});const errs=[];pg.on('pageerror',e=>errs.push(e.message));
await pg.goto('http://localhost:8766/test.html',{waitUntil:'networkidle'});await pg.evaluate(()=>localStorage.clear());await pg.reload({waitUntil:'networkidle'});await sl(1500);await addMedia(pg,'Overlay');await sl(500);
const p=await pg.$$eval('.tl-bar',x=>{const r=x[0].getBoundingClientRect();return [r.left+30,r.top+r.height/2]});await pg.mouse.click(p[0],p[1]);await sl(300);
await pg.mouse.move(600,300);await pg.keyboard.press('Control+Space');await sl(300);await pg.keyboard.type('gaussian blur');await sl(300);await pg.keyboard.press('Enter');await sl(800);
console.log(await pg.evaluate(()=>({heads:document.querySelectorAll('#props .pldet .fxhead,#props .pldet .plhead').length,first:(document.querySelector('#props .pldet')||{}).innerText?.slice(0,40),list:[...document.querySelectorAll('#props .plrow')].map(r=>r.textContent)})));
await pg.screenshot({path:'/tmp/t/plh.png'});console.log(errs.length?errs:'no errors');await b.close()})();
