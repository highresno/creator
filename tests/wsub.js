const p=require('puppeteer-core');const sl=ms=>new Promise(r=>setTimeout(r,ms));
(async()=>{const b=await p.launch({executablePath:'/usr/bin/google-chrome',args:['--no-sandbox','--use-angle=swiftshader','--enable-unsafe-swiftshader'],headless:'new'});
const pg=await b.newPage();await pg.setViewport({width:1600,height:900});const errs=[];pg.on('pageerror',e=>errs.push('ERR '+e.message));
await pg.goto('http://localhost:8766/index.html',{waitUntil:'networkidle0'});await pg.evaluate(()=>localStorage.clear());await pg.reload({waitUntil:'networkidle0'});await sl(1500);
const ru=await pg.$eval('.tl-ruler',e=>{const r=e.getBoundingClientRect();return [r.left,r.top+r.height/2,r.width]});
for(const [fr,g] of [[.6,'Rotation'],[.9,'Rotation'],[.7,'Position']]){await pg.mouse.click(ru[0]+ru[2]*fr,ru[1]);await sl(100);await pg.mouse.move(500,300);await pg.keyboard.press('KeyI');await sl(100);
  await pg.evaluate(g=>[...document.querySelectorAll('.menu .mi')].find(x=>x.textContent.includes(g)).click(),g);await sl(100)}
console.log(await pg.$$eval('.tl-name',x=>x.map(e=>e.textContent)));
// drag a sub-row key
const k=await pg.$$eval('.tl-row.sub .tl-key',x=>x.map(k=>{const r=k.getBoundingClientRect();return [r.left+r.width/2,r.top+r.height/2,k.dataset.f]}));console.log(k.map(x=>x[2]));
await pg.mouse.move(k[0][0],k[0][1]);await pg.mouse.down();await pg.mouse.move(k[0][0]-60,k[0][1],{steps:4});await pg.mouse.up();await sl(150);
console.log(await pg.$$eval('.tl-row.sub',x=>x.map(r=>r.dataset.g+':'+[...r.querySelectorAll('.tl-key')].map(k=>k.dataset.f+(k.classList.contains('on')?'*':'')).join(','))));
// reorder tracks: drag Portrait header above
let hs=await pg.$$eval('.tl-name:not(.sub)',x=>x.map(e=>{const r=e.getBoundingClientRect();return [r.left+80,r.top+r.height/2,e.textContent]}));console.log(hs.map(h=>h[2]));
const last=hs[hs.length-1];await pg.mouse.move(last[0],last[1]);await pg.mouse.down();await pg.mouse.move(last[0],hs[0][1]-8,{steps:5});await pg.mouse.up();await sl(150);
console.log(await pg.$$eval('.tl-name',x=>x.map(e=>e.textContent)));
await pg.screenshot({path:'s1.png'});
await pg.click('.tl-ca');await sl(150);console.log('after collapse all',await pg.$$eval('.tl-name',x=>x.map(e=>e.textContent)));
await pg.click('.tl-ca');await sl(150);
const cv=await pg.$$('.tl-cv:not(.none)');await cv[0].click();await sl(150);console.log('after chevron',await pg.$$eval('.tl-name',x=>x.map(e=>e.textContent)));
console.log(errs.join('\n')||'no errors');await b.close()})();
