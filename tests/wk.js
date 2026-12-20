const p=require('puppeteer-core');const sl=ms=>new Promise(r=>setTimeout(r,ms));
(async()=>{const b=await p.launch({executablePath:'/usr/bin/google-chrome',args:['--no-sandbox','--use-angle=swiftshader','--enable-unsafe-swiftshader'],headless:'new'});
const pg=await b.newPage();await pg.setViewport({width:1600,height:900});const errs=[];pg.on('pageerror',e=>errs.push('ERR '+e.message));
await pg.goto('http://localhost:8766/index.html',{waitUntil:'networkidle0'});await pg.evaluate(()=>localStorage.clear());await pg.reload({waitUntil:'networkidle0'});await sl(1500);
await pg.screenshot({path:'k0.png'});
const R=sel=>pg.$$eval(sel,es=>es.map(e=>{const r=e.getBoundingClientRect();return [r.left+r.width/2,r.top+r.height/2]}));
const tc=()=>pg.$eval('.tl-tc',e=>e.textContent);
const keys=await R('.tl-key');console.log('keys',keys.length);
await pg.mouse.click(...keys[keys.length-2]);await sl(300);console.log('tc',await tc());
await pg.screenshot({path:'k1.png'});
// I over viewer
await pg.mouse.move(500,300);await pg.keyboard.press('KeyI');await sl(200);
console.log('menu',await pg.$$eval('.menu .mi',m=>m.map(x=>x.textContent)));
await pg.keyboard.press('Escape');
// hover scale row + I at another frame
const ru=await pg.$eval('.tl-ruler',e=>{const r=e.getBoundingClientRect();return [r.left,r.top+r.height/2,r.width]});
await pg.mouse.click(ru[0]+ru[2]*.7,ru[1]);await sl(200);
const rows=await pg.$$eval('.prow',rs=>rs.map(r=>{const b=r.getBoundingClientRect();return [r.textContent.trim().slice(0,12),b.left+60,b.top+b.height/2]}));
const scr=rows.find(r=>/Scale/.test(r[0]));await pg.mouse.move(scr[1],scr[2]);await pg.keyboard.press('KeyI');await sl(300);
console.log('tc',await tc(),'keys after',(await R('.tl-key')).length, await pg.$$eval('.kf.on',x=>x.map(k=>k.closest('.prow').textContent.trim().slice(0,10))), await pg.$$eval('.tl-key',x=>x.map(k=>k.dataset.f).join()));
await pg.screenshot({path:'k2.png'});
await pg.keyboard.down('Control');await pg.keyboard.press('KeyZ');await pg.keyboard.up('Control');await sl(200);
console.log('keys undo',(await R('.tl-key')).length);
console.log(errs.join('\n')||'no errors');await b.close()})();
