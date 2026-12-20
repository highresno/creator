const p=require('puppeteer-core');const sl=ms=>new Promise(r=>setTimeout(r,ms));
(async()=>{const b=await p.launch({executablePath:'/usr/bin/google-chrome',args:['--no-sandbox','--use-angle=swiftshader','--enable-unsafe-swiftshader'],headless:'new'});
const pg=await b.newPage();await pg.setViewport({width:1600,height:900});const errs=[];pg.on('pageerror',e=>errs.push('ERR '+e.message));
await pg.goto('http://localhost:8766/test.html',{waitUntil:'networkidle0'});await pg.evaluate(()=>localStorage.clear());await pg.reload({waitUntil:'networkidle0'});await sl(1500);
const fx=f=>pg.evaluate(f=>__d.f2x(f),f);
const st=()=>pg.evaluate(()=>__d.layers.map(L=>L.name+':'+L.in+'-'+L.out+(L.keys?JSON.stringify(Object.fromEntries(Object.entries(L.keys).map(([g,a])=>[g,a.map(k=>k.f)]))):'')).join(' '));
await pg.evaluate(()=>{const ls=__d.layers;__d.setKey(ls[1],'position',0);__d.setKey(ls[1],'position',50);__d.setKey(ls[0],'opacity',30);__d.setT(140)});
// select Square to open its rows
const bar=n=>pg.evaluate(n=>{const b=[...document.querySelectorAll('.tl-bar')].find(x=>x.textContent==n).getBoundingClientRect();return [b.left,b.top+b.height/2,b.right]},n);
let s=await bar('Square');await pg.mouse.click(s[0]+200,s[1]);await sl(300);
const keyPos=async f=>pg.evaluate(f=>{const k=[...document.querySelectorAll('.tl-row.sub .tl-key')].find(d=>+d.dataset.f===f).getBoundingClientRect();return [k.left+k.width/2,k.top+k.height/2]},f);
let k=await keyPos(50);await pg.mouse.move(k[0],k[1]);await pg.mouse.down();await pg.mouse.move(k[0]+6,k[1]);await pg.keyboard.down('Control');await pg.mouse.move(await fx(32),k[1],{steps:6});await sl(100);
console.log('guide',await pg.evaluate(()=>getComputedStyle(document.querySelector('.tl-snapline')).display));await pg.screenshot({path:'snap.png',clip:{x:0,y:620,width:900,height:200}});
await pg.mouse.up();await pg.keyboard.up('Control');await sl(300);console.log('key 50 -> near 30 (Portrait opacity key):',await st());
k=await keyPos(30).catch(()=>null)||await keyPos(32);await pg.mouse.move(k[0],k[1]);await pg.mouse.down();await pg.mouse.move(k[0]+6,k[1]);await pg.keyboard.down('Control');await pg.mouse.move(await fx(123),k[1],{steps:6});await pg.mouse.up();await pg.keyboard.up('Control');await sl(300);console.log('key -> near 125 (Star edge):',await st());
s=await bar('Square');await pg.mouse.move(s[0]+100,s[1]);await pg.mouse.down();await pg.mouse.move(s[0]+106,s[1]);await pg.keyboard.down('Control');await pg.mouse.move(s[0]+100+(await fx(13)-await fx(0)),s[1],{steps:6});await pg.mouse.up();await pg.keyboard.up('Control');await sl(300);
console.log('clip out 125 -> near T 140 (blocked by Star overlap?):',await st());
console.log('guide after',await pg.evaluate(()=>getComputedStyle(document.querySelector('.tl-snapline')).display));
console.log(errs.join('\n')||'no errors');await b.close()})();
