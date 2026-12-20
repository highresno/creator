const p=require('puppeteer-core');const sl=ms=>new Promise(r=>setTimeout(r,ms));
(async()=>{const b=await p.launch({executablePath:'/usr/bin/google-chrome',args:['--no-sandbox','--use-angle=swiftshader','--enable-unsafe-swiftshader'],headless:'new'});
const pg=await b.newPage();await pg.setViewport({width:1600,height:900});const errs=[];pg.on('pageerror',e=>errs.push('ERR '+e.message));
await pg.goto('http://localhost:8766/index.html',{waitUntil:'networkidle0'});await pg.evaluate(()=>localStorage.clear());await pg.reload({waitUntil:'networkidle0'});await sl(1500);
await pg.mouse.click(1120,600);await sl(200);await pg.screenshot({path:'u0.png'});
await pg.click('.tl-unit');await sl(200);console.log(await pg.$eval('.tl-tc',e=>e.textContent),await pg.$eval('.tl-unit',e=>e.textContent));await pg.screenshot({path:'u1.png'});
console.log(errs.join('\n')||'no errors');await b.close()})();
