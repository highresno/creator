const p=require('puppeteer-core');const sl=ms=>new Promise(r=>setTimeout(r,ms));
(async()=>{const b=await p.launch({executablePath:'/usr/bin/google-chrome',args:['--no-sandbox','--use-angle=swiftshader','--enable-unsafe-swiftshader'],headless:'new'});
const pg=await b.newPage();await pg.setViewport({width:1600,height:900});const errs=[];pg.on('pageerror',e=>errs.push('ERR '+e.message));
await pg.goto('http://localhost:8766/index.html',{waitUntil:'networkidle0'});await sl(1500);
await pg.click('.mb[data-m=edit]');await sl(300);await pg.screenshot({path:'/tmp/t/m1.png',clip:{x:0,y:0,width:500,height:220}});
await pg.keyboard.press('Escape');await pg.mouse.click(800,500);await sl(200);
await pg.click('.lchip');await sl(300);await pg.screenshot({path:'/tmp/t/m2.png',clip:{x:1100,y:0,width:500,height:400}});
console.log(errs.join('\n')||'no errors');await b.close()})();
