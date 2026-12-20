const p=require('puppeteer-core');const sl=ms=>new Promise(r=>setTimeout(r,ms));
(async()=>{const b=await p.launch({executablePath:'/usr/bin/google-chrome',args:['--no-sandbox','--use-angle=swiftshader','--enable-unsafe-swiftshader'],headless:'new'});
const pg=await b.newPage();await pg.setViewport({width:1600,height:900});const errs=[];pg.on('pageerror',e=>errs.push('ERR '+e.message));
await pg.goto('http://localhost:8766/test.html',{waitUntil:'networkidle0'});await pg.evaluate(()=>localStorage.clear());await pg.reload({waitUntil:'networkidle0'});await sl(1200);
console.log('names',await pg.evaluate(()=>[...document.querySelectorAll('.tl-name:not(.sub) .tl-tn')].map(n=>n.textContent).join(' ')));
// audio + video with audio via search carry
const tl=await pg.evaluate(()=>{const r=document.querySelector('.tl-tracks').getBoundingClientRect();return [r.left,r.top,r.width,r.height]});
const open=async q=>{await pg.mouse.move(tl[0]+300,tl[1]+40);await pg.keyboard.down('Control');await pg.keyboard.press('Space');await pg.keyboard.up('Control');await sl(200);await pg.keyboard.type(q);await sl(300)};
const row=n=>pg.evaluate(n=>{const e=[...document.querySelectorAll('.tl-name:not(.sub)')].find(x=>x.textContent.trim().startsWith(n));const r=e.getBoundingClientRect();return r.top+r.height/2},n);
await open('music');console.log('top',await pg.evaluate(()=>[...document.querySelectorAll('.search .si')].slice(0,2).map(b=>b.textContent)));await pg.keyboard.press('Enter');await sl(100);
let y=await row('T3');let x=await pg.evaluate(()=>__d.f2x(20));await pg.mouse.move(x,y,{steps:3});await pg.mouse.click(x,y);await sl(800);
await open('interview');await pg.keyboard.press('Enter');await sl(100);y=await row('T4');x=await pg.evaluate(()=>__d.f2x(10));await pg.mouse.move(x,y,{steps:3});await pg.mouse.click(x,y);await sl(1200);
console.log(await pg.evaluate(()=>__d.layers.map(L=>L.name+'@'+L.track+(L.audioOnly?' AO':'')+(L.audio?' A':'')).join(' | ')));

let bb=await pg.evaluate(()=>{const e=[...document.querySelectorAll('.tl-bar')].find(b=>b.textContent.includes('Interview'));const r=e.getBoundingClientRect();return [r.left+40,r.top+r.height/2]});
await pg.mouse.click(bb[0],bb[1]);await sl(400);
console.log('names block',await pg.evaluate(()=>{return [...document.querySelectorAll('.lname span')].map(s=>s.textContent).join(' | ')}),'mid',await pg.evaluate(()=>__d.layers.find(L=>L.name.includes('Interview')).mid));
await pg.screenshot({path:'names.png',clip:{x:1210,y:40,width:390,height:300}});
// solo framing
const tlv=()=>pg.evaluate(()=>{const r=document.querySelector('.tl-bar.on').getBoundingClientRect();return Math.round(r.left)+'..'+Math.round(r.right)});
console.log('bar before',await tlv());
await pg.keyboard.press('NumpadDivide');await sl(400);console.log('bar solo',await tlv());
await pg.keyboard.press('NumpadDivide');await sl(400);console.log('bar after',await tlv());
console.log(errs.join('\n')||'no errors');await b.close()})();
