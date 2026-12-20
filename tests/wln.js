const p=require('puppeteer-core');const sl=ms=>new Promise(r=>setTimeout(r,ms));
(async()=>{const b=await p.launch({executablePath:'/usr/bin/google-chrome',args:['--no-sandbox','--use-angle=swiftshader','--enable-unsafe-swiftshader'],headless:'new'});
const pg=await b.newPage();await pg.setViewport({width:1600,height:900,deviceScaleFactor:2});const errs=[];pg.on('pageerror',e=>errs.push('ERR '+e.message));
await pg.goto('http://localhost:8766/test.html',{waitUntil:'networkidle0'});await pg.evaluate(()=>localStorage.clear());await pg.reload({waitUntil:'networkidle0'});await sl(1500);
await pg.mouse.click(900,450);await sl(300);
const r=await pg.$eval('.pair.linked',e=>{const r=e.closest('.prow').parentElement.getBoundingClientRect();return {x:r.left,y:r.top,width:r.width,height:r.height}});
await pg.screenshot({path:'ln.png',clip:r});
await pg.$eval('.slink',e=>e.click());await sl(100);console.log(await pg.$eval('.slink',e=>e.dataset.tip));
console.log(errs.join('\n')||'no errors');await b.close()})();
