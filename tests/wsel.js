const p=require('puppeteer-core');const sl=ms=>new Promise(r=>setTimeout(r,ms));
(async()=>{const b=await p.launch({executablePath:'/usr/bin/google-chrome',args:['--no-sandbox','--use-angle=swiftshader','--enable-unsafe-swiftshader'],headless:'new'});
const pg=await b.newPage();await pg.setViewport({width:1600,height:900});const errs=[];pg.on('pageerror',e=>errs.push('ERR '+e.message));
await pg.goto('http://localhost:8766/test.html',{waitUntil:'networkidle0'});await pg.evaluate(()=>localStorage.clear());await pg.reload({waitUntil:'networkidle0'});await sl(1200);
const c=async n=>{const r=await pg.evaluate(n=>{const e=[...document.querySelectorAll('.tl-bar')].find(b=>b.textContent.includes(n));const r=e.getBoundingClientRect();return [r.left+r.width/2,r.top+r.height/2]},n);return r};
let a=await c('Star');await pg.mouse.click(a[0],a[1]);a=await c('Portrait');await pg.keyboard.down('Control');await pg.mouse.click(a[0],a[1]);await pg.keyboard.up('Control');await sl(400);
const tt=await pg.evaluate(()=>{const r=document.querySelector('.tl-tracks').getBoundingClientRect();return {x:0,y:r.top-30,width:1600,height:r.height+30}});
await pg.screenshot({path:'sel.png',clip:tt});console.log(errs.join('\n')||'no errors');await b.close()})();
