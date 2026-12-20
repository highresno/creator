const p=require('puppeteer-core');const sl=ms=>new Promise(r=>setTimeout(r,ms));
(async()=>{const b=await p.launch({executablePath:'/usr/bin/google-chrome',args:['--no-sandbox','--use-angle=swiftshader','--enable-unsafe-swiftshader'],headless:'new'});
const pg=await b.newPage();await pg.setViewport({width:1600,height:900});const errs=[];pg.on('pageerror',e=>errs.push('ERR '+e.message));
await pg.goto('http://localhost:8766/index.html',{waitUntil:'networkidle0'});await pg.evaluate(()=>localStorage.clear());await pg.reload({waitUntil:'networkidle0'});await sl(1500);
const R=s=>pg.$eval(s,e=>{const r=e.getBoundingClientRect();return [r.left+r.width/2,r.top+r.height/2]});
const st=await R('.tl-rf[data-k=rs]');await pg.mouse.move(...st);await pg.mouse.down();await pg.mouse.move(st[0]+200,st[1],{steps:5});await pg.mouse.up();
const en=await R('.tl-rf[data-k=re]');await pg.mouse.click(...en);await sl(100);await pg.keyboard.type('200');await pg.keyboard.press('Enter');await sl(200);
console.log(await pg.$$eval('.tl-rf b',x=>x.map(e=>e.textContent)));
await pg.click('.tl-ak');await sl(100);
// select portrait via timeline bar, then drag value Scale in properties? use G move in viewer
const ru=await pg.$eval('.tl-ruler',e=>{const r=e.getBoundingClientRect();return [r.left,r.top+r.height/2,r.width]});
await pg.mouse.click(ru[0]+ru[2]*.3,ru[1]);await sl(100);
await pg.mouse.move(600,300);await pg.keyboard.press('KeyG');await pg.mouse.move(700,320,{steps:4});await pg.mouse.click(700,320);await sl(300);
console.log('keys',await pg.$$eval('.tl-key',x=>x.map(k=>k.dataset.f).join()));
await pg.screenshot({path:'a1.png'});
console.log(errs.join('\n')||'no errors');await b.close()})();
