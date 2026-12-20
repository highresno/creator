const p=require('puppeteer-core');const sl=ms=>new Promise(r=>setTimeout(r,ms));
(async()=>{const b=await p.launch({executablePath:'/usr/bin/google-chrome',args:['--no-sandbox','--use-angle=swiftshader','--enable-unsafe-swiftshader'],headless:'new'});
const pg=await b.newPage();await pg.setViewport({width:1600,height:900});const errs=[];pg.on('pageerror',e=>errs.push('ERR '+e.message));
await pg.goto('http://localhost:8766/test.html',{waitUntil:'networkidle0'});await pg.evaluate(()=>localStorage.clear());await pg.reload({waitUntil:'networkidle0'});await sl(1200);
await pg.evaluate(()=>{const L=__d.layers.find(x=>x.name==='Square');for(const f of [0,20,45,70])__d.setKey(L,'position',f);__d.setT(0)});
const r=await pg.evaluate(()=>{const e=[...document.querySelectorAll('.tl-bar')].find(b=>b.textContent.includes('Square'));const r=e.getBoundingClientRect();return [r.left+r.width/2,r.top+r.height/2]});
await pg.mouse.click(r[0]+200,r[1]);await sl(400);
const tt=await pg.evaluate(()=>{const r=document.querySelector('.tl-tracks').getBoundingClientRect();return {x:r.left-100,y:r.top,width:800,height:r.height}});
await pg.screenshot({path:'ks.png',clip:tt});console.log(errs.join('\n')||'no errors');await b.close()})();
