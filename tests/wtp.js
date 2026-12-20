const p=require('puppeteer-core');const sl=ms=>new Promise(r=>setTimeout(r,ms));
(async()=>{const b=await p.launch({executablePath:'/usr/bin/google-chrome',args:['--no-sandbox','--use-angle=swiftshader','--enable-unsafe-swiftshader'],headless:'new'});
const pg=await b.newPage();await pg.setViewport({width:1600,height:900});const errs=[];pg.on('pageerror',e=>errs.push('ERR '+e.message));
await pg.goto('http://localhost:8766/test.html',{waitUntil:'networkidle0'});await pg.evaluate(()=>localStorage.clear());await pg.reload({waitUntil:'networkidle0'});await sl(1200);
const typeIn=async(k,txt)=>{const r=await pg.evaluate(k=>{const e=document.querySelector(`[data-k="${k}"]:not(.tl-rg)`);const r=e.getBoundingClientRect();return [r.left+r.width/2,r.top+r.height/2]},k);
 await pg.mouse.click(r[0],r[1]);await sl(100);await pg.keyboard.type(txt);await pg.keyboard.press('Enter');await sl(150);
 return pg.evaluate(k=>document.querySelector(`[data-k="${k}"]:not(.tl-rg) b`).textContent,k)};
console.log('end 60s ->',await typeIn('re','60s'));
console.log('start 55s ->',await typeIn('rs','55s'));
console.log('start 1:00 ->',await typeIn('rs','1:00'));
console.log('start 30 ->',await typeIn('rs','30'));
console.log('end 2m ->',await typeIn('re','2m'));
console.log('start abc ->',await typeIn('rs','abc'));
// FF: move a clip far out, then FF
const L=await pg.evaluate(()=>{const L=__d.layers[0];L.in+=4000;L.out+=4000;return L.name});
const tr=await pg.evaluate(()=>{const r=document.querySelector('.tl-tracks').getBoundingClientRect();return [r.left+300,r.top+100]});
await pg.mouse.move(tr[0],tr[1]);await pg.keyboard.press('Escape');await pg.keyboard.press('KeyF');await sl(60);await pg.keyboard.press('KeyF');await sl(300);
console.log('bar visible',await pg.evaluate(()=>{const tt=document.querySelector('.tl-tracks').getBoundingClientRect();return [...document.querySelectorAll('.tl-bar')].map(b=>{const r=b.getBoundingClientRect();return r.left>=tt.left-1&&r.right<=tt.right+1}).join()}));
console.log(errs.join('\n')||'no errors');await b.close()})();
