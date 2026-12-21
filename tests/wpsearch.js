const {chromium}=require('playwright');const sl=ms=>new Promise(r=>setTimeout(r,ms));
(async()=>{const b=await chromium.launch({args:['--use-angle=swiftshader','--enable-unsafe-swiftshader']});const pg=await b.newPage({viewport:{width:1600,height:900}});const errs=[];pg.on('pageerror',e=>errs.push(e.message));
await pg.goto('http://localhost:8766/test.html',{waitUntil:'networkidle'});await pg.evaluate(()=>localStorage.clear());await pg.reload({waitUntil:'networkidle'});await sl(1500);
const foc=()=>pg.evaluate(()=>{const a=document.activeElement;return (a&&a.tagName)+' '+(a&&a.closest&&a.closest('.tl-q')?'TL':'')+' parent='+(a&&a.parentElement&&a.parentElement.className)});
await pg.mouse.move(800,800);await pg.keyboard.down('Control');await pg.keyboard.press('Space');await sl(100);console.log('one',await foc());await pg.keyboard.press('Space');await pg.keyboard.up('Control');await sl(200);console.log('two over timeline',await foc());
await pg.keyboard.press('Escape');await pg.mouse.move(600,300);await sl(100);await pg.keyboard.down('Control');await pg.keyboard.press('Space');await sl(100);await pg.keyboard.press('Space');await pg.keyboard.up('Control');await sl(200);console.log('two over viewer',await foc());
console.log(errs.join('\n')||'no errors');await b.close()})();
