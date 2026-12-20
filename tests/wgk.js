const p=require('puppeteer-core');const sl=ms=>new Promise(r=>setTimeout(r,ms));
(async()=>{const b=await p.launch({executablePath:'/usr/bin/google-chrome',args:['--no-sandbox','--use-angle=swiftshader','--enable-unsafe-swiftshader'],headless:'new'});
const pg=await b.newPage();await pg.setViewport({width:1600,height:900});const errs=[];pg.on('pageerror',e=>errs.push('ERR '+e.message));
await pg.goto('http://localhost:8766/test.html',{waitUntil:'networkidle0'});await pg.evaluate(()=>localStorage.clear());await pg.reload({waitUntil:'networkidle0'});await sl(1500);
const st=()=>pg.evaluate(()=>__d.layers.map(L=>L.name+':'+L.in+'-'+L.out+(L.keys?JSON.stringify(Object.values(L.keys).map(a=>a.map(k=>k.f))):'')+(L.color?' '+L.color:'')).join(' | '));
await pg.evaluate(()=>{const L=__d.layers[2];__d.setKey(L,'opacity',130);__d.setKey(L,'opacity',200)});
const bar=n=>pg.evaluate(n=>{const b=[...document.querySelectorAll('.tl-bar')].find(x=>x.textContent==n).getBoundingClientRect();return [b.left,b.top+b.height/2]},n);
let s=await bar('Star');await pg.mouse.click(s[0]+30,s[1]);await sl(200);
await pg.mouse.move(s[0]+30,s[1]);await pg.keyboard.press('KeyG');await sl(100);console.log('dragging',await pg.evaluate(()=>document.body.classList.contains('tl-drag')));await pg.mouse.move(s[0]+30+ (await pg.evaluate(()=>__d.f2x(20)-__d.f2x(0))),s[1],{steps:4});await pg.mouse.click(s[0]+30+(await pg.evaluate(()=>__d.f2x(20)-__d.f2x(0))),s[1]);await sl(300);
console.log('after G',await st());
// multi select + colour
s=await bar('Square');let t=await bar('Portrait');await pg.mouse.click(s[0]+30,s[1]);await pg.keyboard.down('Control');await pg.mouse.click(t[0]+300,t[1]);await pg.keyboard.up('Control');await sl(200);
await pg.mouse.click(t[0]+300,t[1],{button:'right'});await sl(200);
const lc=await pg.evaluate(()=>{const m=[...document.querySelectorAll('.menu .mi')].find(x=>x.textContent.includes('Label colour'));const r=m.getBoundingClientRect();return [r.left+10,r.top+r.height/2]});
await pg.mouse.click(lc[0],lc[1]);await sl(200);
const bl=await pg.evaluate(()=>{const m=[...document.querySelectorAll('.menu .mi')].find(x=>x.textContent.trim()==='Blue');const r=m.getBoundingClientRect();return [r.left+10,r.top+r.height/2]});
await pg.mouse.click(bl[0],bl[1]);await sl(200);console.log('colour',await st());
console.log(errs.join('\n')||'no errors');await b.close()})();
