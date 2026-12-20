const p=require('puppeteer-core');const sl=ms=>new Promise(r=>setTimeout(r,ms));
(async()=>{const b=await p.launch({executablePath:'/usr/bin/google-chrome',args:['--no-sandbox','--use-angle=swiftshader','--enable-unsafe-swiftshader'],headless:'new'});
const pg=await b.newPage();pg.on('pageerror',e=>console.log('ERR '+e.message));pg.on('console',m=>{if(m.type()==='error')console.log(m.text())});
await pg.goto('http://localhost:8766/index.html',{waitUntil:'networkidle0'});await sl(1500);await b.close()})();
