const p=require('puppeteer-core');const sl=ms=>new Promise(r=>setTimeout(r,ms));
(async()=>{const b=await p.launch({executablePath:'/usr/bin/google-chrome',args:['--no-sandbox','--use-angle=swiftshader','--enable-unsafe-swiftshader'],headless:'new'});
const pg=await b.newPage();await pg.setViewport({width:1600,height:900});pg.on('pageerror',e=>console.log('ERR '+e.message));
await pg.goto('http://localhost:8766/index.html',{waitUntil:'networkidle0'});await pg.evaluate(()=>localStorage.clear());await pg.reload({waitUntil:'networkidle0'});await sl(1500);
const ru=await pg.$eval('.tl-ruler',e=>{const r=e.getBoundingClientRect();return [r.left,r.top+r.height/2,r.width]});
console.log(await pg.evaluate(()=>[document.querySelectorAll('.tl-page').length,document.querySelectorAll('.tl-view').length,getComputedStyle(document.querySelector('.tl-ruler')).pointerEvents]),ru, await pg.evaluate((x,y)=>document.elementFromPoint(x,y).className,ru[0]+ru[2]*.6,ru[1]));
pg.on('console',m=>console.log('C',m.text()));await pg.evaluate(()=>{for(const t of ['pointerdown','pointerup','click'])document.addEventListener(t,e=>console.log(t,e.target.className,e.button),true)});await pg.mouse.click(ru[0]+ru[2]*.6,ru[1]);await sl(200);console.log(await pg.$eval('.tl-tc',e=>e.textContent));
await b.close()})();
