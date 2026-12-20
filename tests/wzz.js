const p=require('puppeteer-core');const sl=ms=>new Promise(r=>setTimeout(r,ms));
(async()=>{const b=await p.launch({executablePath:'/usr/bin/google-chrome',args:['--no-sandbox','--use-angle=swiftshader','--enable-unsafe-swiftshader'],headless:'new'});
const pg=await b.newPage();await pg.setViewport({width:1600,height:900});const errs=[];pg.on('pageerror',e=>errs.push('ERR '+e.message));
await pg.goto('http://localhost:8766/index.html',{waitUntil:'networkidle0'});await pg.evaluate(()=>localStorage.clear());await pg.reload({waitUntil:'networkidle0'});await sl(1500);
const t=await pg.$eval('.tl-bar',e=>{const r=e.getBoundingClientRect();return [r.left+20,r.top+r.height/2]});
await pg.mouse.move(t[0],t[1]);for(let i=0;i<30;i++){await pg.mouse.wheel({deltaY:-120});await sl(20)}await sl(300);
await pg.screenshot({path:'zz.png',clip:{x:0,y:640,width:900,height:260}});console.log(await pg.$eval('.tl-tc',e=>e.textContent));
console.log(errs.join('\n')||'no errors');await b.close()})();
