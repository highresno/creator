const p=require('puppeteer-core');const sl=ms=>new Promise(r=>setTimeout(r,ms));
(async()=>{const b=await p.launch({executablePath:'/usr/bin/google-chrome',args:['--no-sandbox','--use-angle=swiftshader','--enable-unsafe-swiftshader'],headless:'new'});
const pg=await b.newPage();await pg.setViewport({width:1600,height:900});const errs=[];pg.on('pageerror',e=>errs.push('ERR '+e.message));
await pg.goto('http://localhost:8766/test.html',{waitUntil:'networkidle0'});await pg.evaluate(()=>localStorage.clear());await pg.reload({waitUntil:'networkidle0'});await sl(1500);
const st=()=>pg.evaluate(()=>__d.layers.map(L=>L.name+'@'+L.track+':'+L.in+'-'+L.out+' x'+Math.round(L.px)+(L.keys?' K':'')).join(' | '));
await pg.evaluate(()=>{const L=__d.layers[1];L.px=1234;__d.setKey(L,'opacity',10);__d.setT(77)});
// carry a media clip in
const tl=await pg.evaluate(()=>{const r=document.querySelector('.tl-tracks').getBoundingClientRect();return [r.left,r.top,r.width,r.height]});
await pg.mouse.move(tl[0]+300,tl[1]+40);await pg.keyboard.down('Control');await pg.keyboard.press('Space');await pg.keyboard.up('Control');await sl(200);await pg.keyboard.type('drone');await sl(300);await pg.keyboard.press('Enter');await sl(100);
const y=await pg.evaluate(()=>{const e=[...document.querySelectorAll('.tl-name:not(.sub)')].find(x=>x.textContent.trim().startsWith('T3'));const r=e.getBoundingClientRect();return r.top+r.height/2});
const x=await pg.evaluate(()=>__d.f2x(30));await pg.mouse.move(x,y,{steps:3});await pg.mouse.click(x,y);await sl(1200);
const before=await st();console.log('before',before);
// delete key on selected clip over timeline
await sl(1500);await pg.reload({waitUntil:'networkidle0'});await sl(2500);
const after=await st();console.log('after ',after,before===after?'SAME':'DIFF');
console.log('T',await pg.evaluate(()=>__d.T));
await pg.screenshot({path:'persist.png'});
// Delete
const bar=await pg.evaluate(()=>{const b=[...document.querySelectorAll('.tl-bar')].find(x=>x.textContent.includes('Drone'));const r=b.getBoundingClientRect();return [r.left+40,r.top+r.height/2]});
await pg.mouse.click(bar[0],bar[1]);await sl(200);await pg.keyboard.press('Delete');await sl(300);console.log('after del',await st());
console.log(errs.join('\n')||'no errors');await b.close()})();
