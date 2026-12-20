const p=require('puppeteer-core');const sl=ms=>new Promise(r=>setTimeout(r,ms));
(async()=>{const b=await p.launch({executablePath:'/usr/bin/google-chrome',args:['--no-sandbox','--use-angle=swiftshader','--enable-unsafe-swiftshader'],headless:'new'});
const pg=await b.newPage();await pg.setViewport({width:1600,height:900});const errs=[];pg.on('pageerror',e=>errs.push('ERR '+e.message));
await pg.goto('http://localhost:8766/index.html',{waitUntil:'networkidle0'});await sl(1500);
await pg.mouse.move(500,300);await pg.keyboard.press('Space');await sl(800);await pg.keyboard.press('Space');
console.log('tc',await pg.$eval('.tl-tc',e=>e.textContent));
// space+drag pan should not play
const t0=await pg.$eval('.tl-tc',e=>e.textContent);await pg.keyboard.down('Space');await pg.mouse.down();await pg.mouse.move(600,350,{steps:5});await pg.mouse.up();await pg.keyboard.up('Space');await sl(400);
console.log('after pan same?',t0===await pg.$eval('.tl-tc',e=>e.textContent));
await pg.mouse.move(800,780);await pg.keyboard.down('Alt');await pg.keyboard.press('Space');await pg.keyboard.up('Alt');await sl(300);
await pg.screenshot({path:'max.png'});
console.log('areas visible',await pg.$$eval('.area',a=>a.filter(x=>x.offsetParent).length));
console.log(errs.join('\n')||'no errors');await b.close()})();
