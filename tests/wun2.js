const p=require('puppeteer-core');const sl=ms=>new Promise(r=>setTimeout(r,ms));
(async()=>{const b=await p.launch({executablePath:'/usr/bin/google-chrome',args:['--no-sandbox','--use-angle=swiftshader','--enable-unsafe-swiftshader'],headless:'new'});
const pg=await b.newPage();await pg.setViewport({width:1600,height:900});const errs=[];pg.on('pageerror',e=>errs.push('ERR '+e.message));
await pg.goto('http://localhost:8766/test.html',{waitUntil:'networkidle0'});await pg.evaluate(()=>localStorage.clear());await pg.reload({waitUntil:'networkidle0'});await sl(1200);
const chip=await pg.evaluate(()=>{const a=document.querySelector('.props').closest('.area');const c=a.querySelector('.chip.cur');const r=c.getBoundingClientRect();return [r.left+r.width/2,r.top+r.height/2]});
await pg.mouse.click(chip[0],chip[1]);await sl(300);
const it=await pg.evaluate(()=>{const m=[...document.querySelectorAll('.menu button, .c-menu button, [role=menuitem]')].find(x=>/^\s*Media/.test(x.textContent));const r=m.getBoundingClientRect();return [r.left+r.width/2,r.top+r.height/2]});
await pg.mouse.click(it[0],it[1]);await sl(800);
const st=()=>pg.evaluate(()=>__d.layers.map(L=>L.name).join(' '));
// delete Square in timeline
const r=await pg.evaluate(()=>{const e=[...document.querySelectorAll('.tl-bar')].find(b=>b.textContent.includes('Square'));const r=e.getBoundingClientRect();return [r.left+r.width/2,r.top+r.height/2]});
await pg.mouse.click(r[0],r[1]);await pg.keyboard.press('Delete');await sl(300);console.log('deleted',await st());
// type in media search
const q=await pg.evaluate(()=>{const h=document.getElementById('mediaHost').closest('.area');const r=h.getBoundingClientRect();return [r.left+r.width/2,r.top+r.height/2]});
await pg.mouse.move(q[0],q[1]);const qi=await pg.evaluate(()=>{for(const id of ['mediaHead','mediaHost']){for(const i of document.getElementById(id).shadowRoot.querySelectorAll('input')){if(!i.getBoundingClientRect().width)continue;const r=i.getBoundingClientRect();return [r.left+r.width/2,r.top+r.height/2,id]}}});console.log('qi',qi);await pg.mouse.click(qi[0],qi[1]);await pg.keyboard.type('dro');await sl(200);
console.log('mb focus',await pg.evaluate(()=>{const h=document.getElementById('mediaHost');const a=h.shadowRoot.activeElement||document.getElementById('mediaHead').shadowRoot.activeElement;return a&&a.tagName+':'+a.value}));
await pg.mouse.move(r[0],r[1]+5);await sl(100);
await pg.keyboard.down('Control');await pg.keyboard.press('z');await pg.keyboard.up('Control');await sl(300);console.log('undo over timeline',await st());
console.log('mb search after',await pg.evaluate(()=>{const a=document.getElementById('mediaHost').shadowRoot.activeElement||document.getElementById('mediaHead').shadowRoot.activeElement;return a&&a.value}));
console.log(errs.join('\n')||'no errors');await b.close()})();
