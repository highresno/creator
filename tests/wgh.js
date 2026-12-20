const p=require('puppeteer-core');const sl=ms=>new Promise(r=>setTimeout(r,ms));
(async()=>{const b=await p.launch({executablePath:'/usr/bin/google-chrome',args:['--no-sandbox','--use-angle=swiftshader','--enable-unsafe-swiftshader'],headless:'new'});
const pg=await b.newPage();await pg.setViewport({width:1600,height:900});const errs=[];pg.on('pageerror',e=>errs.push('ERR '+e.message));
await pg.goto('http://localhost:8766/test.html',{waitUntil:'networkidle0'});await pg.evaluate(()=>localStorage.clear());await pg.reload({waitUntil:'networkidle0'});await sl(1200);
const st=()=>pg.evaluate(()=>__d.layers.map(L=>L.name+':'+L.in+':'+L.track).join(' '));
const r=await pg.evaluate(()=>{const e=[...document.querySelectorAll('.tl-bar')].find(b=>b.textContent.includes('Star'));const r=e.getBoundingClientRect();return [r.left+100,r.top+r.height/2]});
await pg.mouse.move(r[0],r[1]);await pg.mouse.down();await pg.mouse.move(r[0]+60,r[1]-40,{steps:8});await sl(200);
console.log('during',await st(),'ghosts',await pg.evaluate(()=>[...document.querySelectorAll('.tl-ghost')].filter(g=>g.style.display!=='none').length));
await pg.screenshot({path:'gh.png',clip:{x:0,y:620,width:1600,height:280}});
await pg.mouse.up();await sl(300);console.log('after release',await st());
// right-click cancel
const r2=await pg.evaluate(()=>{const e=[...document.querySelectorAll('.tl-bar')].find(b=>b.textContent.includes('Star'));const r=e.getBoundingClientRect();return [r.left+100,r.top+r.height/2]});
await pg.mouse.move(r2[0],r2[1]);await pg.mouse.down();await pg.mouse.move(r2[0]+80,r2[1],{steps:8});
await pg.mouse.down({button:'right'});await pg.mouse.move(r2[0]+82,r2[1]);await pg.mouse.up({button:'right'});await pg.mouse.up();await sl(300);
console.log('after cancel',await st(),'ghosts',await pg.evaluate(()=>[...document.querySelectorAll('.tl-ghost')].filter(g=>g.style.display!=='none').length));
console.log(errs.join('\n')||'no errors');await b.close()})();
