const {chromium}=require('playwright');const addMedia=require('./_media.js');(async()=>{const b=await chromium.launch({args:['--use-angle=swiftshader','--enable-unsafe-swiftshader']});const pg=await b.newPage({viewport:{width:1600,height:1000}});
const errs=[];pg.on('pageerror',e=>errs.push(e.message));
await pg.goto('http://localhost:8766/test.html',{waitUntil:'networkidle'});await pg.evaluate(()=>localStorage.clear());await pg.reload({waitUntil:'networkidle'});await pg.waitForTimeout(1500);await addMedia(pg,'Test video');await pg.waitForTimeout(800);
const m=()=>pg.evaluate(()=>{const r=s=>[...document.querySelectorAll(s)].slice(0,1).map(e=>{const q=e.getBoundingClientRect();return Math.round(q.width)+'x'+Math.round(q.height)})[0];return {ti:r('.tl-bn .tl-ti svg'),snd:r('.tl-bn .tl-snd svg'),par:r('.tl-bn .tl-par svg')}});
console.log('z1',JSON.stringify(await m()));
await pg.evaluate(()=>document.querySelector('#timelineHost').style.setProperty('--tl-z','1.8'));await pg.waitForTimeout(300);
console.log('z1.8',JSON.stringify(await m()));
console.log(errs.length?'ERR '+errs:'no errors');await b.close()})();
