const {chromium}=require('playwright');const sl=ms=>new Promise(r=>setTimeout(r,ms));
(async()=>{const b=await chromium.launch({args:['--use-angle=swiftshader','--enable-unsafe-swiftshader']});const pg=await b.newPage({viewport:{width:1600,height:900}});const errs=[];pg.on('pageerror',e=>errs.push(e.message));
await pg.goto('http://localhost:8766/test.html',{waitUntil:'networkidle'});await pg.evaluate(()=>localStorage.clear());await pg.reload({waitUntil:'networkidle'});await sl(1200);
await pg.mouse.move(600,300);await pg.keyboard.press('Control+Space');await sl(200);await pg.keyboard.type('New solid');await sl(200);await pg.keyboard.press('Enter');await sl(800);
console.log('layers',await pg.evaluate(()=>__d.layers.map(l=>l.kind+' '+l.solid)));
console.log('head',await pg.evaluate(()=>document.querySelector('.lname')?.innerText));
const t=await pg.evaluate(()=>{const b=document.querySelector('#props .thumb').getBoundingClientRect();return [b.left+b.width/2,b.top+b.height/2]});await pg.mouse.click(t[0],t[1]);await sl(500);
console.log('picker open',await pg.evaluate(()=>[...document.querySelectorAll('*')].some(e=>/picker|cp-/.test(e.className&&e.className.baseVal===undefined?e.className:'')&&e.getBoundingClientRect().width>150)));
await pg.screenshot({path:'/tmp/t/solid.png'});console.log(errs.length?errs:'no errors');await b.close()})();
