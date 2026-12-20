const p=require('puppeteer-core');const sl=ms=>new Promise(r=>setTimeout(r,ms));
(async()=>{const b=await p.launch({executablePath:'/usr/bin/google-chrome',args:['--no-sandbox','--use-angle=swiftshader','--enable-unsafe-swiftshader'],headless:'new'});
const pg=await b.newPage();await pg.setViewport({width:1600,height:900});const errs=[];pg.on('pageerror',e=>errs.push('ERR '+e.message));
await pg.goto('http://localhost:8766/test.html',{waitUntil:'networkidle0'});await pg.evaluate(()=>localStorage.clear());await pg.reload({waitUntil:'networkidle0'});await sl(1200);
const st=()=>pg.evaluate(()=>__d.layers.map(L=>L.name+':'+L.in+':'+L.track).join(' '));
console.log('start',await st());
const r=await pg.evaluate(()=>{const e=[...document.querySelectorAll('.tl-bar')].find(b=>b.textContent.includes('Square'));const r=e.getBoundingClientRect();return [r.left+r.width/2,r.top+r.height/2]});
await pg.mouse.move(r[0],r[1]);await pg.mouse.down();await pg.mouse.move(r[0]+80,r[1],{steps:6});await pg.mouse.up();await sl(300);
console.log('moved',await st(),'active',await pg.evaluate(()=>{let a=document.activeElement;return a.tagName+'.'+a.className}));
await pg.keyboard.down('Control');await pg.keyboard.press('z');await pg.keyboard.up('Control');await sl(300);
console.log('undo',await st());
// click clip then delete then undo
await pg.mouse.click(r[0],r[1]);await pg.keyboard.press('Delete');await sl(300);console.log('deleted',await st());
await pg.keyboard.down('Control');await pg.keyboard.press('z');await pg.keyboard.up('Control');await sl(300);console.log('undo del',await st());
console.log(errs.join('\n')||'no errors');await b.close()})();
