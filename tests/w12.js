const p=require('puppeteer-core');const sl=ms=>new Promise(r=>setTimeout(r,ms));
(async()=>{const b=await p.launch({executablePath:'/usr/bin/google-chrome',args:['--no-sandbox','--use-angle=swiftshader','--enable-unsafe-swiftshader'],headless:'new'});
const pg=await b.newPage();await pg.setViewport({width:1600,height:900});const errs=[];pg.on('pageerror',e=>errs.push('ERR '+e.message));
await pg.goto('http://localhost:8766/index.html',{waitUntil:'networkidle0'});await sl(1500);
await pg.screenshot({path:'/tmp/t/tl1.png'});
// trim the title bar's in point to the right, then scrub before it
const bar=await pg.evaluate(()=>{const r=document.querySelector('.tl-bar').getBoundingClientRect();return [r.left,r.top+r.height/2,r.width]});
console.log('bar',bar);
await pg.mouse.move(bar[0]+2,bar[1]);await pg.mouse.down();await pg.mouse.move(bar[0]+300,bar[1],{steps:8});await pg.mouse.up();await sl(300);
const ru=await pg.evaluate(()=>{const r=document.querySelector('.tl-ruler').getBoundingClientRect();return [r.left,r.top+r.height/2]});
await pg.mouse.click(ru[0]+100,ru[1]);await sl(400);
await pg.screenshot({path:'/tmp/t/tl2.png'});
console.log('tc',await pg.$eval('.tl-tc',e=>e.textContent));
await pg.mouse.move(ru[0]+500,ru[1]+60);await pg.keyboard.press('Space');await sl(1000);await pg.keyboard.press('Space');
console.log('tc after play',await pg.$eval('.tl-tc',e=>e.textContent));
await pg.keyboard.down('Control');await pg.keyboard.press('KeyZ');await pg.keyboard.up('Control');await sl(300);
await pg.screenshot({path:'/tmp/t/tl3.png'});
console.log(errs.join('\n')||'no errors');await b.close()})();
