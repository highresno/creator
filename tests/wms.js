const p=require('puppeteer-core');const sl=ms=>new Promise(r=>setTimeout(r,ms));
(async()=>{const b=await p.launch({executablePath:'/usr/bin/google-chrome',args:['--no-sandbox','--use-angle=swiftshader','--enable-unsafe-swiftshader'],headless:'new'});
const pg=await b.newPage();pg.on('console',m=>{if(/BOX|CLICK/.test(m.text()))console.log('C',m.text())});await pg.setViewport({width:1600,height:900});const errs=[];pg.on('pageerror',e=>errs.push('ERR '+e.message));
await pg.goto('http://localhost:8766/index.html',{waitUntil:'networkidle0'});await pg.evaluate(()=>localStorage.clear());await pg.reload({waitUntil:'networkidle0'});await sl(1500);
const st=()=>pg.evaluate(()=>({on:[...document.querySelectorAll('.tl-bar.on')].map(b=>b.textContent+(b.classList.contains('act')?'*':'')).join(','),
  pos:[...document.querySelectorAll('.prow')].map(r=>r.textContent.replace(/\s+/g,' ').trim()).find(t=>/^Position/.test(t)),
  names:[...document.querySelectorAll('.tl-name')].map(e=>e.textContent).filter(t=>!/^[VA]\d+$/.test(t)).join('|'),
  bars:[...document.querySelectorAll('.tl-bar')].map(b=>b.textContent+'@'+Math.round(b.getBoundingClientRect().left)+','+Math.round(b.getBoundingClientRect().top)).join(' '),
  keys:[...document.querySelectorAll('.tl-key')].map(k=>k.dataset.f+(k.classList.contains('on')?'*':'')).join(',')}));
await pg.mouse.click(900,450);await sl(150);console.log('click portrait',await st());
await pg.keyboard.down('Control');await pg.mouse.click(430,350);await pg.keyboard.up('Control');await sl(150);console.log('ctrl square',await st());
await pg.mouse.move(600,500);await pg.keyboard.press('KeyG');await pg.mouse.move(700,520,{steps:5});await pg.mouse.click(700,520);await sl(200);console.log('G both',await st());
await pg.mouse.click(900,450);await sl(150);console.log('portrait pos now',(await st()).pos);
await pg.keyboard.down('Control');await pg.keyboard.press('KeyZ');await pg.keyboard.up('Control');await sl(150);
await pg.mouse.move(20,120);await pg.mouse.down();await pg.mouse.move(1100,560,{steps:6});await pg.mouse.up();await sl(200);console.log('box viewer',await st());
// keys on Star: select star via timeline
let bars=await pg.$$eval('.tl-bar',x=>x.map(b=>{const r=b.getBoundingClientRect();return [r.left+40,r.top+r.height/2,b.textContent]}));
const star=bars.find(x=>x[2]==='Star');await pg.mouse.click(star[0],star[1]);await sl(150);
const ru=await pg.$eval('.tl-ruler',e=>{const r=e.getBoundingClientRect();return [r.left,r.top+r.height/2,r.width]});
for(const fr of [.6,.85]){await pg.mouse.click(ru[0]+ru[2]*fr,ru[1]);await sl(100);await pg.mouse.move(500,300);await pg.keyboard.press('KeyI');await sl(100);
  await pg.evaluate(()=>[...document.querySelectorAll('.menu .mi')].find(x=>/Rotation/.test(x.textContent)).click());await sl(100)}
console.log('star keyed',await st());
bars=await pg.$$eval('.tl-bar',x=>x.map(b=>{const r=b.getBoundingClientRect();return [r.left+40,r.top+r.height/2,b.textContent]}));
const sq=bars.find(x=>x[2]==='Square');await pg.mouse.click(sq[0],sq[1]);await sl(150);console.log('square clicked',await st());
await pg.mouse.click(star[0],star[1]);await sl(150);console.log('star again',await st());
const ks=await pg.$$eval('.tl-row.sub .tl-key',x=>x.map(k=>{const r=k.getBoundingClientRect();return [r.left,r.top,r.right,r.bottom]}));
console.log('ks',JSON.stringify(ks));const bx=[Math.min(...ks.map(k=>k[0]))-10,Math.min(...ks.map(k=>k[1]))-4,Math.max(...ks.map(k=>k[2]))+10,Math.max(...ks.map(k=>k[3]))+4];
await pg.mouse.move(bx[0],bx[1]);await pg.mouse.down();await pg.mouse.move(bx[2],bx[3],{steps:6});await pg.mouse.up();await sl(150);console.log('box keys',await st());
await pg.mouse.move(bx[0],bx[3]);await pg.keyboard.press('KeyG');await pg.mouse.move(bx[0]-80,bx[3],{steps:5});await pg.mouse.click(bx[0]-80,bx[3]);await sl(200);console.log('G keys',await st());
await pg.mouse.click(sq[0],sq[1]);await sl(150);
await pg.mouse.move(sq[0],sq[1]);await pg.keyboard.press('KeyG');await pg.mouse.move(sq[0]+60,sq[1]-60,{steps:5});await pg.mouse.click(sq[0]+60,sq[1]-60);await sl(200);console.log('G clip',await st());
await pg.screenshot({path:'ms.png'});
console.log(errs.join('\n')||'no errors');await b.close()})();
