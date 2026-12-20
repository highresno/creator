const p=require('puppeteer-core');const sl=ms=>new Promise(r=>setTimeout(r,ms));
(async()=>{const b=await p.launch({executablePath:'/usr/bin/google-chrome',args:['--no-sandbox','--use-angle=swiftshader','--enable-unsafe-swiftshader'],headless:'new'});
const pg=await b.newPage();await pg.setViewport({width:1600,height:900});const errs=[];pg.on('pageerror',e=>errs.push('ERR '+e.message));
await pg.goto('http://localhost:8766/index.html',{waitUntil:'networkidle0'});await pg.evaluate(()=>localStorage.clear());await pg.reload({waitUntil:'networkidle0'});await sl(1500);
const pos=()=>pg.evaluate(()=>[...document.querySelectorAll('.prow')].map(r=>r.textContent.replace(/\s+/g,' ').trim()).filter(t=>/^(Position|Anchor)/.test(t)).join(' / ')+' | '+(document.querySelector('.ph-name,.pname')?.textContent||''));
// click portrait area (no shape there), drag
await pg.mouse.click(900,450);await sl(200);console.log('sel',await pos());
await pg.mouse.move(900,450);await pg.mouse.down();await pg.mouse.move(1000,500,{steps:6});await pg.mouse.up();await sl(200);console.log('after drag',await pos());
await pg.mouse.move(900,450);await pg.keyboard.press('KeyG');await pg.mouse.move(950,450,{steps:4});await pg.mouse.click(950,450);await sl(200);console.log('after G',await pos());
// range handle drag
const h=await pg.$eval('.tl-rg[data-k=re]',e=>{const r=e.getBoundingClientRect();return [r.left+r.width/2-2,r.top+4]});
await pg.mouse.move(h[0],h[1]);await pg.mouse.down();await pg.mouse.move(h[0]-300,h[1],{steps:5});await pg.mouse.up();await sl(200);
console.log('end',await pg.$eval('.tl-rf[data-k=re] b',e=>e.textContent));await pg.screenshot({path:'g1.png'});
console.log(errs.join('\n')||'no errors');await b.close()})();
