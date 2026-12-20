const p=require('puppeteer-core');const sl=ms=>new Promise(r=>setTimeout(r,ms));
(async()=>{const b=await p.launch({executablePath:'/usr/bin/google-chrome',args:['--no-sandbox','--use-angle=swiftshader','--enable-unsafe-swiftshader'],headless:'new'});
const pg=await b.newPage();await pg.setViewport({width:1600,height:900});const errs=[];pg.on('pageerror',e=>errs.push('ERR '+e.message));
await pg.goto('http://localhost:8766/index.html',{waitUntil:'networkidle0'});await pg.evaluate(()=>localStorage.clear());await pg.reload({waitUntil:'networkidle0'});await sl(1500);
console.log('keys0',(await pg.$$('.tl-key')).length);
const ru=await pg.$eval('.tl-ruler',e=>{const r=e.getBoundingClientRect();return [r.left,r.top+r.height/2,r.width]});
for(const fr of [.6,.9]){await pg.mouse.click(ru[0]+ru[2]*fr,ru[1]);await sl(100);await pg.mouse.move(500,300);await pg.keyboard.press('KeyI');await sl(100);
  await pg.evaluate(()=>[...document.querySelectorAll('.menu .mi')].find(x=>/Rotation/.test(x.textContent)).click());await sl(100)}
let ks=await pg.$$eval('.tl-key',x=>x.map(k=>{const r=k.getBoundingClientRect();return [r.left+r.width/2,r.top+r.height/2,k.dataset.f]}));console.log(ks.map(k=>k[2]));
await pg.mouse.move(ks[0][0],ks[0][1]);await pg.mouse.down();await pg.mouse.move(ks[0][0]-100,ks[0][1],{steps:5});await pg.mouse.up();await sl(200);
console.log(await pg.$$eval('.tl-key',x=>x.map(k=>k.dataset.f+(k.classList.contains('on')?'*':''))));
await pg.mouse.click(ks[1][0],ks[1][1]-120);await pg.mouse.click(ks[1][0]+60,ks[1][1]-300);await sl(200);await pg.screenshot({path:'k3.png'});
console.log(errs.join('\n')||'no errors');await b.close()})();
