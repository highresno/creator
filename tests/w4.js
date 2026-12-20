const p=require('puppeteer-core');const sl=ms=>new Promise(r=>setTimeout(r,ms));
(async()=>{const b=await p.launch({executablePath:'/usr/bin/google-chrome',args:['--no-sandbox','--use-angle=swiftshader','--enable-unsafe-swiftshader'],headless:'new'});
const pg=await b.newPage();await pg.setViewport({width:1600,height:900});const errs=[];pg.on('pageerror',e=>errs.push('ERR '+e.message));
await pg.goto('http://localhost:8766/index.html',{waitUntil:'networkidle0'});await sl(2000);
const c=await pg.evaluate(()=>{const r=document.querySelector('.corner.tr').getBoundingClientRect();return [r.left+r.width/2,r.top+r.height/2]});
await pg.keyboard.down('Control');await pg.mouse.move(...c);await pg.mouse.down();for(let i=1;i<=15;i++){await pg.mouse.move(c[0]+i*20,c[1]+i*10);await sl(16)}
await pg.screenshot({path:'/tmp/t/swap.png'});await pg.keyboard.press('Escape');await pg.mouse.up();await pg.keyboard.up('Control');await sl(300);
await pg.mouse.move(...c);await pg.mouse.down();for(let i=1;i<=15;i++){await pg.mouse.move(c[0]+i*20,c[1]+i*10);await sl(16)}
await pg.screenshot({path:'/tmp/t/join.png'});await pg.keyboard.press('Escape');await pg.mouse.up();
console.log(errs.join('\n')||'no errors');await b.close()})();
