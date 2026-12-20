const p=require('puppeteer-core');const sl=ms=>new Promise(r=>setTimeout(r,ms));
(async()=>{const b=await p.launch({executablePath:'/usr/bin/google-chrome',args:['--no-sandbox','--use-angle=swiftshader','--enable-unsafe-swiftshader'],headless:'new'});
const pg=await b.newPage();await pg.setViewport({width:1600,height:900});const errs=[];pg.on('pageerror',e=>errs.push('ERR '+e.message));
await pg.goto('http://localhost:8766/index.html',{waitUntil:'networkidle0'});await pg.evaluate(()=>localStorage.clear());await pg.reload({waitUntil:'networkidle0'});await sl(1500);
const nm=()=>pg.$$eval('.tl-name',x=>x.map(e=>e.textContent).join(','));
console.log('names',await nm());await pg.screenshot({path:'n0.png'});
const t=await pg.$eval('.tl-tracks',e=>{const r=e.getBoundingClientRect();return [r.left,r.top,r.width,r.height]});
await pg.mouse.move(t[0]+t[2]/2,t[1]+t[3]/2);for(let i=0;i<4;i++){await pg.mouse.wheel({deltaY:-120});await sl(30)}
await pg.mouse.down({button:'middle'});await pg.mouse.move(t[0]+t[2]/2+300,t[1]+t[3]/2+80,{steps:5});await pg.mouse.up({button:'middle'});await sl(200);
console.log('names2',await nm(),await pg.$eval('.tl-tc',e=>e.textContent));await pg.screenshot({path:'n1.png'});
await pg.keyboard.press('Home');await sl(200);
// drag Star clip up 3 rows
const bar=await pg.$$eval('.tl-bar',x=>x.map(b=>{const r=b.getBoundingClientRect();return [r.left+30,r.top+r.height/2,b.textContent]}));console.log(bar.map(x=>x[2]));
const st=bar.find(x=>x[2]==='Star');await pg.mouse.move(st[0],st[1]);await pg.mouse.down();await pg.mouse.move(st[0]+40,st[1]-60,{steps:6});await pg.mouse.up();await sl(300);
console.log('after drag',await nm());await pg.screenshot({path:'n2.png'});
console.log(errs.join('\n')||'no errors');await b.close()})();
