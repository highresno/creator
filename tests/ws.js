const p=require('puppeteer-core');const sl=ms=>new Promise(r=>setTimeout(r,ms));
(async()=>{const b=await p.launch({executablePath:'/usr/bin/google-chrome',args:['--no-sandbox','--use-angle=swiftshader','--enable-unsafe-swiftshader'],headless:'new',defaultViewport:{width:1500,height:900}});
const pg=await b.newPage();pg.on('pageerror',e=>console.log('ERR '+e.message));pg.on('console',m=>{if(m.type()==='error')console.log(m.text())});
await pg.goto('http://localhost:8766/index.html',{waitUntil:'networkidle0'});await pg.evaluate(()=>localStorage.clear());await pg.reload({waitUntil:'networkidle0'});await sl(1200);
await pg.screenshot({path:'s0.png'});
const mb=await pg.$$('.brand');await mb[0].click();await sl(300);await pg.screenshot({path:'s1.png'});
await pg.evaluate(()=>{[...document.querySelectorAll('.c-menu button, .c-menu [role=menuitem], .c-menu .mi')].find(x=>/Settings/.test(x.textContent)).click()});await sl(300);
await pg.screenshot({path:'s2.png'});
for(const v of [0,10]){await pg.evaluate(v=>{const r=document.getElementById('setBright');r.value=v;r.dispatchEvent(new Event('input'))},v);await sl(400);await pg.screenshot({path:'s'+(v?'4':'3')+'.png'});}
console.log(await pg.evaluate(()=>getComputedStyle(document.documentElement).getPropertyValue('--surface')+' '+localStorage.getItem('create.proto.appearance')));
await pg.keyboard.press('Escape');await sl(200);console.log('open?',await pg.evaluate(()=>!!document.querySelector('.settings')));
await b.close()})();
