// Start/End/Length (Magnus 2026-12-22): End = last frame included, Length = End-Start+1; typed time in Length = duration, in End = position
const {chromium}=require('playwright');const sl=ms=>new Promise(r=>setTimeout(r,ms));const addMedia=require('./_media.js');
(async()=>{const b=await chromium.launch({args:['--use-angle=swiftshader','--enable-unsafe-swiftshader']});const pg=await b.newPage({viewport:{width:1600,height:900}});const errs=[];pg.on('pageerror',e=>errs.push(e.message));
let fails=0;const ok=(n,c,x)=>{console.log((c?'PASS ':'FAIL ')+n+(x!==undefined?' '+JSON.stringify(x):''));if(!c)fails++};
await pg.goto('http://localhost:8766/test.html',{waitUntil:'networkidle'});await pg.evaluate(()=>localStorage.clear());await pg.reload({waitUntil:'networkidle'});await sl(1500);await addMedia(pg,'Test video');await sl(800);
const val=k=>pg.evaluate(k=>document.querySelector(`.tl-rf[data-k="${k}"] b`).textContent,k);
const type=async(k,t)=>{const r=await pg.evaluate(k=>{const q=document.querySelector(`.tl-rf[data-k="${k}"]`).getBoundingClientRect();return [q.x+q.width/2,q.y+q.height/2]},k);await pg.mouse.click(...r);await sl(150);await pg.keyboard.press('Control+A');await pg.keyboard.type(t);await pg.keyboard.press('Enter');await sl(250)};
const all=async()=>[await val('rs'),await val('re'),await val('len')];
ok('Length shows End-Start+1',(await val('len'))===String(+(await val('re'))-(+await val('rs'))+1),await all());
await type('re','1s');ok('End 1s at 25 fps = 24, Length 25',JSON.stringify(await all())===JSON.stringify(['0','24','25']),await all());
await type('rs','10');await type('len','1s');ok('Start 10 + Length 1s = End 34',JSON.stringify(await all())===JSON.stringify(['10','34','25']),await all());
await type('re','2s');ok('End 2s = 49 (position), Length 40',JSON.stringify(await all())===JSON.stringify(['10','49','40']),await all());
await type('len','100');ok('Length 100 frames',JSON.stringify(await all())===JSON.stringify(['10','109','100']),await all());
await pg.keyboard.press('Control+z');await sl(250);ok('undo',JSON.stringify(await all())===JSON.stringify(['10','49','40']),await all());
console.log(errs.length?'ERR '+errs.join(' | '):'no errors');console.log(fails+' failed');await b.close()})();
