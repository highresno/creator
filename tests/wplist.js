const {chromium}=require('playwright');const sl=ms=>new Promise(r=>setTimeout(r,ms));
(async()=>{const b=await chromium.launch({args:['--use-angle=swiftshader','--enable-unsafe-swiftshader']});const pg=await b.newPage({viewport:{width:1600,height:900}});const errs=[];pg.on('pageerror',e=>errs.push(e.message));
await pg.goto('http://localhost:8766/test.html',{waitUntil:'networkidle'});await pg.evaluate(()=>localStorage.clear());await pg.reload({waitUntil:'networkidle'});await sl(1500);
const bar=async n=>pg.$$eval('.tl-bar',(x,n)=>{const b=x.find(b=>b.textContent==n);const r=b.getBoundingClientRect();return [r.left+30,r.top+r.height/2]},n);
let p=await bar('Portrait');await pg.mouse.click(p[0],p[1]);await sl(500);
await pg.mouse.move(600,300);await pg.keyboard.press('Control+Space');await sl(300);await pg.keyboard.type('gaussian');await sl(300);await pg.keyboard.press('Enter');await sl(600);
const st=()=>pg.evaluate(()=>[...document.querySelectorAll('.plrow')].map(r=>r.textContent+(r.classList.contains('sel')?'*':'')).join(' | ')+'  ## blocks: '+[...document.querySelectorAll('.pldet>*')].map(x=>(x.querySelector('.plhead,.fxname')||x).textContent).join(','));
console.log('after add',await st());
await pg.click('.plrow[data-key="transform"]');await sl(300);console.log('transform',await st());
const fx=await pg.$eval('.plrow:nth-child(3)',e=>e.dataset.key);
await pg.keyboard.down('Control');await pg.click('.plrow[data-key="layer"]');await pg.keyboard.up('Control');await sl(300);console.log('ctrl layer',await st());
await pg.screenshot({path:'/tmp/t/pl.png'});
await pg.mouse.move(1400,400);await sl(300);console.log('N',await pg.evaluate(()=>!!document.querySelector('.plist.nolist')));
// ctrl dbl in timeline then click effect header
p=await bar('Portrait');await pg.keyboard.down('Control');await pg.mouse.click(p[0],p[1]);await sl(80);await pg.mouse.click(p[0],p[1]);await pg.keyboard.up('Control');await sl(500);
console.log('rows',await pg.evaluate(()=>[...document.querySelectorAll('.tl-name.sub')].map(x=>x.dataset.g).join(',')));
await pg.click('.tl-name.sub.grp[data-g^="grp:fx"]');await sl(400);await pg.keyboard.press('KeyN');console.log('after header click',await st());
await pg.screenshot({path:'/tmp/t/pl2.png'});
console.log(errs.join('\n')||'no errors');await b.close()})();
