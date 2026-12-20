const p=require('puppeteer-core');const sl=ms=>new Promise(r=>setTimeout(r,ms));
(async()=>{const b=await p.launch({executablePath:'/usr/bin/google-chrome',args:['--no-sandbox','--use-angle=swiftshader','--enable-unsafe-swiftshader'],headless:'new'});
const pg=await b.newPage();await pg.setViewport({width:1600,height:900});const errs=[];pg.on('pageerror',e=>errs.push('ERR '+e.message));
await pg.goto('http://localhost:8766/index.html',{waitUntil:'networkidle0'});await sl(1500);
const ru=await pg.$eval('.tl-ruler',e=>{const r=e.getBoundingClientRect();return [r.left,r.top+r.height/2,r.width]});
for(const fr of [.3,.7]){await pg.mouse.click(ru[0]+ru[2]*fr,ru[1]);await sl(100);await pg.mouse.move(500,300);await pg.keyboard.press('KeyI');await sl(100);
  await pg.evaluate(()=>[...document.querySelectorAll('.menu .mi')].find(x=>x.textContent.includes('Rotation')).click());await sl(100)}
console.log(await pg.$$eval('.tl-row.sub .tl-key',x=>x.map(k=>k.dataset.f+':'+k.className)));
console.log(errs.join('\n')||'no errors');await b.close()})();
