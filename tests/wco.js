const p=require('puppeteer-core');const sl=ms=>new Promise(r=>setTimeout(r,ms));
(async()=>{const b=await p.launch({executablePath:'/usr/bin/google-chrome',args:['--no-sandbox','--use-angle=swiftshader','--enable-unsafe-swiftshader'],headless:'new'});
const pg=await b.newPage();await pg.setViewport({width:1600,height:900});const errs=[];pg.on('pageerror',e=>errs.push('ERR '+e.message));
await pg.goto('http://localhost:8766/test.html',{waitUntil:'networkidle0'});await pg.evaluate(()=>localStorage.clear());await pg.reload({waitUntil:'networkidle0'});await sl(1200);
await pg.evaluate(()=>{const L=__d.layers.find(x=>x.name==='Square');for(const f of [0,40])__d.setKey(L,'position',f);__d.setKey(L,'rotation',0);__d.setT(0)});
const sub=()=>pg.evaluate(()=>document.querySelectorAll('.tl-row.sub').length);
// deselect: click empty track area far right
await pg.evaluate(()=>{__d.selSet.clear()});await sl(300);console.log('nothing selected rows',await sub());
const tt=await pg.evaluate(()=>{const r=document.querySelector('.tl-tracks').getBoundingClientRect();return {x:0,y:r.top,width:900,height:r.height}});
await pg.screenshot({path:'co.png',clip:tt});
const cv=await pg.evaluate(()=>{const e=document.querySelector('.tl-cv:not(.none)');const r=e.getBoundingClientRect();return [r.left+r.width/2,r.top+r.height/2]});
await pg.mouse.click(cv[0],cv[1]);await sl(300);console.log('collapsed rows',await sub(),'sel',await pg.evaluate(()=>__d.selSet.size));
const c2=await pg.evaluate(()=>{const e=document.querySelector('.tl-cv:not(.none)');const r=e.getBoundingClientRect();return [r.left+r.width/2,r.top+r.height/2]});await pg.mouse.click(c2[0],c2[1]);await sl(300);console.log('expanded rows',await sub());
await pg.evaluate(()=>document.querySelector('.tl-cm').click());await sl(300);console.log('clip mode rows',await sub(),'chevrons',await pg.evaluate(()=>document.querySelectorAll('.tl-cv:not(.none)').length));
await pg.evaluate(()=>document.querySelector('.tl-cm').click());await sl(300);
console.log(errs.join('\n')||'no errors');await b.close()})();
