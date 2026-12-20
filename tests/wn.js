const p=require('puppeteer-core');const sl=ms=>new Promise(r=>setTimeout(r,ms));
(async()=>{const b=await p.launch({executablePath:'/usr/bin/google-chrome',args:['--no-sandbox','--use-angle=swiftshader','--enable-unsafe-swiftshader'],headless:'new'});
const pg=await b.newPage();await pg.setViewport({width:1600,height:900,deviceScaleFactor:2});const errs=[];pg.on('pageerror',e=>errs.push('ERR '+e.message));
await pg.goto('http://localhost:8766/index.html',{waitUntil:'networkidle0'});await sl(1500);
await pg.mouse.move(500,300);await pg.keyboard.press('Escape');await sl(300);
const r=await pg.$eval('#propsHost',e=>{const r=e.getBoundingClientRect();return {x:r.left,y:r.top,width:r.width,height:260}});
await pg.screenshot({path:'n1.png',clip:r});
console.log(await pg.$$eval('.nf .val,.dd span',x=>x.map(e=>{const c=getComputedStyle(e);return e.textContent+':'+c.fontSize+'/'+c.fontWeight+'/'+c.fontFamily.slice(0,12)}).join(' | ')));
console.log(errs.join('\n')||'no errors');await b.close()})();
