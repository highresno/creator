const p=require('puppeteer-core');const sl=ms=>new Promise(r=>setTimeout(r,ms));
(async()=>{const b=await p.launch({executablePath:'/usr/bin/google-chrome',args:['--no-sandbox','--use-angle=swiftshader','--enable-unsafe-swiftshader'],headless:'new'});
const pg=await b.newPage();await pg.setViewport({width:1600,height:900});const errs=[];pg.on('pageerror',e=>errs.push('ERR '+e.message));
await pg.goto('http://localhost:8766/test.html',{waitUntil:'networkidle0'});await sl(1200);
const nx=await pg.evaluate(()=>{const e=[...document.querySelectorAll('.tl-name:not(.sub) .tl-tn')].find(x=>x.textContent==='T1');const r=e.getBoundingClientRect();return [r.left+5,r.top+r.height/2]});
await pg.mouse.click(nx[0],nx[1],{clickCount:1});await sl(50);await pg.mouse.click(nx[0],nx[1],{clickCount:2});await sl(200);
console.log('input',await pg.evaluate(()=>!!document.querySelector('.tl-rn')),await pg.evaluate(()=>document.activeElement&&document.activeElement.className));
// right-click rename
await pg.mouse.click(nx[0],nx[1],{button:'right'});await sl(200);
const it=await pg.evaluate(()=>{const m=[...document.querySelectorAll('.menu .mi')].find(x=>x.textContent.includes('Rename'));if(!m)return null;const r=m.getBoundingClientRect();return [r.left+10,r.top+r.height/2]});
console.log('menu rename',it);if(it){await pg.mouse.click(it[0],it[1]);await sl(200);console.log('input2',await pg.evaluate(()=>!!document.querySelector('.tl-rn')))}
console.log(errs.join('\n')||'no errors');await b.close()})();
