const {chromium}=require('playwright');const sl=ms=>new Promise(r=>setTimeout(r,ms));const addMedia=require('./_media.js');
(async()=>{const b=await chromium.launch({args:['--use-angle=swiftshader','--enable-unsafe-swiftshader']});const pg=await b.newPage({viewport:{width:1600,height:900}});const errs=[];pg.on('pageerror',e=>errs.push(e.message));
await pg.goto('http://localhost:8766/test.html',{waitUntil:'networkidle'});await pg.evaluate(()=>localStorage.clear());await pg.reload({waitUntil:'networkidle'});await sl(1500);await addMedia(pg,'Overlay');await sl(500);
await pg.mouse.click(800,860);await sl(200);
const q=await pg.evaluate(()=>{const r=document.querySelector('.tl-q input').getBoundingClientRect();return [r.left+20,r.top+r.height/2]});await pg.mouse.click(q[0],q[1]);await pg.keyboard.type('rotation');await sl(300);
const rows=()=>pg.evaluate(()=>[...document.querySelectorAll('.tl-name.sub')].map(n=>n.dataset.g));console.log('typing',await rows());
await pg.keyboard.press('Enter');await sl(900);console.log('after enter',await rows(),'field',await pg.evaluate(()=>document.querySelector('.tl-q input').value),'sel',await pg.evaluate(()=>__d.selSet.size));
console.log(errs.length?errs:'no errors');await b.close()})();
