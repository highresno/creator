const p=require('puppeteer-core');const sl=ms=>new Promise(r=>setTimeout(r,ms));
(async()=>{const b=await p.launch({executablePath:'/usr/bin/google-chrome',args:['--no-sandbox','--use-angle=swiftshader','--enable-unsafe-swiftshader'],headless:'new'});
const pg=await b.newPage();await pg.setViewport({width:1600,height:900});const errs=[];pg.on('pageerror',e=>errs.push('ERR '+e.message));
await pg.goto('http://localhost:8766/index.html',{waitUntil:'networkidle0'});await sl(1500);
const vr=await pg.evaluate(()=>{const r=document.getElementById('view').getBoundingClientRect();return [r.left+r.width*.6,r.top+r.height*.3]});
await pg.mouse.click(...vr);await sl(300);
await pg.keyboard.down('Control');await pg.keyboard.press('KeyK');await pg.keyboard.up('Control');await sl(200);await pg.keyboard.type('blur');await sl(300);
await pg.screenshot({path:'/tmp/t/fx.png'});
console.log(errs.join('\n')||'no errors');await b.close()})();
