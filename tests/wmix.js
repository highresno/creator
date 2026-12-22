// Mix rename + Blend above Mix + linked toggle accent (Magnus 2026-12-22)
const {chromium}=require('playwright');const sl=ms=>new Promise(r=>setTimeout(r,ms));const addMedia=require('./_media.js');
(async()=>{const b=await chromium.launch({args:['--use-angle=swiftshader','--enable-unsafe-swiftshader']});const pg=await b.newPage({viewport:{width:1600,height:900}});const errs=[];pg.on('pageerror',e=>errs.push(e.message));
let fails=0;const ok=(n,c,x)=>{console.log((c?'PASS ':'FAIL ')+n+(x!==undefined?' '+JSON.stringify(x):''));if(!c)fails++};
await pg.goto('http://localhost:8766/test.html',{waitUntil:'networkidle'});await pg.evaluate(()=>localStorage.clear());await pg.reload({waitUntil:'networkidle'});await sl(1500);
await addMedia(pg,'Test video');await sl(800);
const bar=await pg.$$eval('.tl-bar',x=>{const r=x[0].getBoundingClientRect();return [r.left+30,r.top+r.height/2]});await pg.mouse.click(...bar);await sl(300);
await pg.mouse.move(800,300);await pg.keyboard.press('Control+Space');await sl(300);await pg.keyboard.type('gaussian blur');await sl(300);await pg.keyboard.press('Enter');await sl(800);
const labs=await pg.evaluate(()=>[...document.querySelectorAll('#propsHost .fxbody .lbl, #propsHost .fxbody label, #propsHost .fxbody .pl')].map(e=>e.textContent.trim()).filter(Boolean));
const txt=await pg.evaluate(()=>document.querySelector('.fxbody')?.innerText||'');
ok('Mix shown, no Amount',/Mix/.test(txt)&&!/Amount/.test(txt),txt.replace(/\s+/g,' ').slice(0,200));
ok('Blend mode above Mix',txt.indexOf('Blend mode')>=0&&txt.indexOf('Blend mode')<txt.indexOf('Mix'));
const col=await pg.evaluate(()=>{const mk=c=>{const x=document.createElement('button');x.className=c;document.body.append(x);return x};const s=[mk('slink on'),mk('slink')];const on=s.find(x=>x.classList.contains('on')),off=s.find(x=>!x.classList.contains('on'));const ac=getComputedStyle(document.documentElement).getPropertyValue('--accent');return {on:on&&getComputedStyle(on).color,off:off&&getComputedStyle(off).color,n:s.length}});
ok('linked toggle differs from unlinked',col.on&&col.on!==col.off,col);
console.log(errs.length?'ERR '+errs.join(' | '):'no errors');console.log(fails+' failed');await b.close()})();
