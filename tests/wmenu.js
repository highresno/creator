const {chromium}=require('playwright');const sl=ms=>new Promise(r=>setTimeout(r,ms));const addMedia=require('./_media.js');
(async()=>{const b=await chromium.launch({args:['--use-angle=swiftshader','--enable-unsafe-swiftshader']});const pg=await b.newPage({viewport:{width:1600,height:900}});const errs=[];pg.on('pageerror',e=>errs.push(e.message));
await pg.goto('http://localhost:8766/test.html',{waitUntil:'networkidle'});await pg.evaluate(()=>localStorage.clear());await pg.reload({waitUntil:'networkidle'});await sl(1500);await addMedia(pg,'Overlay');await sl(500);
const p=await pg.$$eval('.tl-bar',x=>{const r=x[0].getBoundingClientRect();return [r.left+30,r.top+r.height/2]});await pg.mouse.click(p[0],p[1]);await sl(400);
const lr=await pg.evaluate(()=>{const r=document.querySelector('.plrow[data-key=transform]').getBoundingClientRect();return [r.left+20,r.top+r.height/2]});await pg.mouse.click(lr[0],lr[1]);await sl(300);const dd=await pg.evaluate(()=>{const d=[...document.querySelectorAll('#props *')].filter(x=>x.children.length<=2&&/^Normal/.test(x.textContent.trim())).pop();const r=d.getBoundingClientRect();return [r.left+r.width/2,r.top+r.height/2]});
await pg.mouse.click(dd[0],dd[1]);await sl(300);
console.log(await pg.evaluate(()=>{const on=document.querySelector('.menu .mi[aria-checked=true]');return {svgs:document.querySelectorAll('.menu .mi svg').length,on:on&&on.textContent,col:on&&getComputedStyle(on.querySelector('.ml')).color}}));
const r=await pg.evaluate(()=>{const m=document.querySelector('.menu').getBoundingClientRect();return [m.left,m.top,m.width,m.height]});await pg.screenshot({path:'/tmp/t/menu.png',clip:{x:r[0],y:r[1],width:r[2],height:Math.min(r[3],300)}});
console.log(errs.length?errs:'no errors');await b.close()})();
