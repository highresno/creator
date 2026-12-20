const p=require('puppeteer-core');const sl=ms=>new Promise(r=>setTimeout(r,ms));
(async()=>{const b=await p.launch({executablePath:'/usr/bin/google-chrome',args:['--no-sandbox','--use-angle=swiftshader','--enable-unsafe-swiftshader'],headless:'new'});
const pg=await b.newPage();await pg.setViewport({width:1600,height:900});const errs=[];pg.on('pageerror',e=>errs.push('ERR '+e.message));
await pg.goto('http://localhost:8766/index.html',{waitUntil:'networkidle0'});await sl(2000);
console.log('tabs',await pg.$$eval('.ltab',t=>t.map(x=>x.textContent.trim())));
const d=await pg.evaluate(()=>{const r=document.querySelector('.dv').getBoundingClientRect();return [r.left+r.width/2,r.top+r.height*0.7]});
await pg.mouse.move(...d);await pg.mouse.down();for(let i=0;i<20;i++){await pg.mouse.move(d[0]-i*15,d[1]);await sl(16)}
await pg.screenshot({path:'/tmp/t/drag.png'});await pg.mouse.up();await sl(300);
await pg.screenshot({path:'/tmp/t/after.png'});
console.log(errs.join('\n')||'no errors');await b.close()})();
