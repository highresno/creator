const p=require('puppeteer-core');const sl=ms=>new Promise(r=>setTimeout(r,ms));
(async()=>{const b=await p.launch({executablePath:'/usr/bin/google-chrome',args:['--no-sandbox'],headless:'new'});
const pg=await b.newPage();await pg.setViewport({width:1600,height:900});const errs=[];pg.on('pageerror',e=>errs.push('ERR '+e.message));
await pg.goto('http://localhost:8766/index.html',{waitUntil:'networkidle0'});await sl(1200);
const c=await pg.$$('.ahead .chip.cur');await c[2].click();await sl(200);
console.log(await pg.$$eval('.c-menu',m=>m.map(x=>x.innerText.replace(/\n+/g,' | '))));
await pg.screenshot({path:'m1.png'});
console.log('dots visible',await pg.$$eval('.ahead [data-act=menu]',x=>x.filter(e=>e.offsetParent).length));
console.log(errs.join('\n')||'no errors');await b.close()})();
