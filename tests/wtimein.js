const {chromium}=require('playwright');const sl=ms=>new Promise(r=>setTimeout(r,ms));const addMedia=require('./_media.js');
(async()=>{const b=await chromium.launch({args:['--use-angle=swiftshader','--enable-unsafe-swiftshader']});const pg=await b.newPage({viewport:{width:1600,height:900}});const errs=[];pg.on('pageerror',e=>errs.push(e.message));
await pg.goto('http://localhost:8766/test.html',{waitUntil:'networkidle'});await pg.evaluate(()=>localStorage.clear());await pg.reload({waitUntil:'networkidle'});await sl(1500);
await addMedia(pg,'Test video');await sl(800);
const typeT=async s=>{const r=await pg.evaluate(()=>{const b=document.querySelector('.tl-tc i').getBoundingClientRect();return [b.x+b.width/2,b.y+b.height/2]});await pg.mouse.click(...r);await sl(150);await pg.keyboard.press('Control+a');await pg.keyboard.type(s);await pg.keyboard.press('Enter');await sl(200);return pg.evaluate(()=>document.querySelector('.tl-tc i').textContent)};
for(const s of ['2s','50','1:00','2s+10','+5','*2','1s-5f','abc'])console.log(s,'->',await typeT(s));
console.log(errs.length?errs:'no errors');await b.close()})();
