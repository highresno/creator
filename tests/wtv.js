const p=require('puppeteer-core');const sl=ms=>new Promise(r=>setTimeout(r,ms));
(async()=>{const b=await p.launch({executablePath:'/usr/bin/google-chrome',args:['--no-sandbox','--use-angle=swiftshader','--enable-unsafe-swiftshader'],headless:'new'});
const pg=await b.newPage();await pg.setViewport({width:1600,height:900});const errs=[];pg.on('pageerror',e=>errs.push('ERR '+e.message));
await pg.goto('http://localhost:8766/test.html',{waitUntil:'networkidle0'});await pg.evaluate(()=>localStorage.clear());await pg.reload({waitUntil:'networkidle0'});await sl(1200);
await pg.evaluate(()=>{const L=__d.layers.find(x=>x.name==='Square');for(const f of [0,40])__d.setKey(L,'position',f);__d.setKey(L,'rotation',0);__d.setT(0)});
// colour track T2 via right-click menu
const nm=await pg.evaluate(()=>{const e=[...document.querySelectorAll('.tl-name:not(.sub) .tl-tn')].find(x=>x.textContent==='T2');const r=e.getBoundingClientRect();return [r.left+5,r.top+r.height/2]});
await pg.mouse.click(nm[0],nm[1],{button:'right'});await sl(200);
await pg.evaluate(()=>{const m=[...document.querySelectorAll('.menu .mi')];m[3].click()});await sl(200);
const r=await pg.evaluate(()=>{const e=[...document.querySelectorAll('.tl-bar')].find(b=>b.textContent.includes('Square'));const r=e.getBoundingClientRect();return [r.left+r.width/2,r.top+r.height/2]});
await pg.mouse.click(r[0]+200,r[1]);await sl(400);
const tt=await pg.evaluate(()=>{const r=document.querySelector('.tl-tracks').getBoundingClientRect();return {x:0,y:r.top,width:1000,height:r.height}});
await pg.screenshot({path:'tv.png',clip:tt});await pg.evaluate(()=>document.getElementById('timelineHost').style.setProperty('--tl-name-w','420px'));await sl(300);await pg.screenshot({path:'tv2.png',clip:tt});
// drag position_x field at T=0 (on a key)
const fx=await pg.evaluate(()=>{const e=document.querySelector('.tl-val');const r=e.getBoundingClientRect();return [r.left+r.width/2,r.top+r.height/2,e.textContent]});console.log('field',fx[2]);
await pg.mouse.move(fx[0],fx[1]);await pg.mouse.down();await pg.mouse.move(fx[0]+50,fx[1],{steps:5});await pg.mouse.up();await sl(300);
console.log('key0 after drag',await pg.evaluate(()=>JSON.stringify(__d.layers.find(x=>x.name==='Square').keys.position[0].v)),await pg.evaluate(()=>document.querySelector('.tl-val').textContent));
// type at frame 40
await pg.evaluate(()=>__d.setT(40));await sl(300);
const f2=await pg.evaluate(()=>{const e=document.querySelector('.tl-val');const r=e.getBoundingClientRect();return [r.left+r.width/2,r.top+r.height/2]});
await pg.mouse.click(f2[0],f2[1]);await sl(150);await pg.keyboard.type('123');await pg.keyboard.press('Enter');await sl(300);
console.log('key40 after type',await pg.evaluate(()=>JSON.stringify(__d.layers.find(x=>x.name==='Square').keys.position[1].v)));
await pg.mouse.move(800,500);await pg.keyboard.down('Control');await pg.keyboard.press('KeyZ');await pg.keyboard.up('Control');await sl(300);
console.log('after undo',await pg.evaluate(()=>JSON.stringify(__d.layers.find(x=>x.name==='Square').keys.position[1].v)));
console.log(errs.join('\n')||'no errors');await b.close()})();
