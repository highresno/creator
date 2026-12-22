// Shift+D over the timeline: copies follow the pointer (G), click places, Esc cancels, one undo step
const {chromium}=require('playwright');const sl=ms=>new Promise(r=>setTimeout(r,ms));const addMedia=require('./_media.js');
(async()=>{const b=await chromium.launch({args:['--use-angle=swiftshader','--enable-unsafe-swiftshader']});const pg=await b.newPage({viewport:{width:1600,height:900}});const errs=[];pg.on('pageerror',e=>errs.push(e.message));
let fails=0;const ok=(n,c)=>{console.log((c?'PASS ':'FAIL ')+n);if(!c)fails++};
await pg.goto('http://localhost:8766/test.html',{waitUntil:'networkidle'});await pg.evaluate(()=>localStorage.clear());await pg.reload({waitUntil:'networkidle'});await sl(1500);await addMedia(pg,'Overlay');await sl(600);
const bar=async()=>pg.$$eval('.tl-bar',x=>{const r=x[0].getBoundingClientRect();return [r.left+40,r.top+r.height/2,r.height]});
let p=await bar();await pg.mouse.click(p[0],p[1]);await sl(300);
const L=()=>pg.evaluate(()=>__d.layers.map(l=>[l.name,l.track,l.in,l.out]));const n0=(await L()).length;
// Esc cancels
await pg.mouse.move(p[0],p[1]);await pg.keyboard.press('Shift+D');await sl(200);await pg.mouse.move(p[0],p[1]-p[2]*1.2,{steps:5});await sl(300);
ok('ghost while moving',await pg.evaluate(()=>document.querySelectorAll('.tl-ghost').length>0));
await pg.keyboard.press('Escape');await sl(300);ok('Esc = no copy',(await L()).length===n0);
// place one track up
await pg.mouse.move(p[0],p[1]);await pg.keyboard.press('Shift+D');await sl(200);await pg.mouse.move(p[0]+60,p[1]-p[2]*1.2,{steps:6});await sl(300);await pg.mouse.down();await pg.mouse.up();await sl(400);
const ls=await L();console.log(JSON.stringify(ls));ok('click places a copy on the track above, later in time',ls.length===n0+1&&ls.some(l=>l[1]===ls[0][1]+1||l[1]===ls[1][1]+1));
ok('copy is selected',await pg.evaluate(()=>__d.selSet.size===1&&__d.layers.indexOf([...__d.selSet][0])>=0));
await pg.mouse.move(p[0],p[1]+200);await pg.keyboard.press('Control+z');await sl(300);ok('one undo removes it',(await L()).length===n0);
// right-click cancels
await pg.mouse.move(p[0],p[1]);await pg.keyboard.press('Shift+D');await sl(200);await pg.mouse.move(p[0]+40,p[1]-p[2]*1.2,{steps:5});await pg.mouse.click(p[0]+40,p[1]-p[2]*1.2,{button:'right'});await sl(300);
ok('right-click = no copy, no menu',(await L()).length===n0&&!(await pg.evaluate(()=>!!document.querySelector('.menu'))));
await pg.mouse.move(p[0],p[1]);await pg.keyboard.press('Control+Space');await sl(250);await pg.keyboard.type('Duplicate and move');await sl(300);
const it=await pg.evaluate(()=>document.body.innerText.includes('Duplicate and move'));ok('in search',it);await pg.keyboard.press('Escape');
console.log(errs.length?errs:'no errors',fails+' failed');await b.close()})();
