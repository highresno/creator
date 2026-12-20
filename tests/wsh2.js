const p=require('puppeteer-core');const sl=ms=>new Promise(r=>setTimeout(r,ms));
(async()=>{const b=await p.launch({executablePath:'/usr/bin/google-chrome',args:['--no-sandbox','--use-angle=swiftshader','--enable-unsafe-swiftshader'],headless:'new'});
const pg=await b.newPage();await pg.setViewport({width:1600,height:900});
await pg.goto('http://localhost:8766/index.html',{waitUntil:'networkidle0'});await pg.evaluate(()=>localStorage.clear());await pg.reload({waitUntil:'networkidle0'});await sl(1500);
await pg.mouse.click(900,450);await sl(200);await pg.mouse.move(800,800);await pg.keyboard.press('KeyS');await sl(300);await pg.screenshot({path:'sh_s.png',clip:{x:0,y:620,width:1600,height:280}});await b.close()})();
