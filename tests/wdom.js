const p=require('puppeteer-core');const sl=ms=>new Promise(r=>setTimeout(r,ms));
(async()=>{const b=await p.launch({executablePath:'/usr/bin/google-chrome',args:['--no-sandbox','--use-angle=swiftshader','--enable-unsafe-swiftshader'],headless:'new'});
const pg=await b.newPage();await pg.setViewport({width:1600,height:900});
await pg.goto('http://localhost:8766/test.html',{waitUntil:'networkidle0'});await sl(1500);await pg.mouse.click(900,450);await sl(300);
console.log(await pg.$eval('.pair.linked',e=>e.outerHTML.replace(/<svg.*?<\/svg>/g,'').slice(0,1500)));await b.close()})();
