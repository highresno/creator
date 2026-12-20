const p=require('puppeteer-core');const sl=ms=>new Promise(r=>setTimeout(r,ms));
(async()=>{const b=await p.launch({executablePath:'/usr/bin/google-chrome',args:['--no-sandbox','--use-angle=swiftshader','--enable-unsafe-swiftshader'],headless:'new'});
const pg=await b.newPage();await pg.setViewport({width:1600,height:900,deviceScaleFactor:2});
await pg.goto('http://localhost:8766/test.html',{waitUntil:'networkidle0'});await sl(1500);
console.log(await pg.$eval('.tl-toolbtn',e=>JSON.stringify(e.getBoundingClientRect())));
await pg.screenshot({path:'tbtn.png',clip:{x:1300,y:628,width:300,height:26}});await b.close()})();
