const p=require('puppeteer-core');const sl=ms=>new Promise(r=>setTimeout(r,ms));
(async()=>{const b=await p.launch({executablePath:'/usr/bin/google-chrome',args:['--no-sandbox','--use-angle=swiftshader','--enable-unsafe-swiftshader'],headless:'new'});
const pg=await b.newPage();await pg.setViewport({width:1600,height:900});const errs=[];pg.on('pageerror',e=>errs.push('ERR '+e.message));pg.on('console',m=>{if(m.type()==='error')errs.push('CONSOLE '+m.text())});
await pg.goto('http://localhost:8766/test.html',{waitUntil:'networkidle0'});await pg.evaluate(()=>localStorage.clear());await pg.reload({waitUntil:'networkidle0'});await sl(1200);
const chip=await pg.evaluate(()=>{const a=document.getElementById('timelineHost').closest('.area');const c=a.querySelector('.chip.cur');const r=c.getBoundingClientRect();return [r.left+r.width/2,r.top+r.height/2]});
await pg.mouse.click(chip[0],chip[1]);await sl(300);
const it=await pg.evaluate(()=>{const m=[...document.querySelectorAll('.menu button, .c-menu button, [role=menuitem]')].find(x=>/^\s*Media/.test(x.textContent));if(!m)return null;const r=m.getBoundingClientRect();return [r.left+r.width/2,r.top+r.height/2]});
console.log('menu item',it);await pg.mouse.click(it[0],it[1]);await sl(800);
console.log(await pg.evaluate(()=>{const h=document.getElementById('mediaHost');const a=h.closest('.area');return {inArea:!!a,headIn:!!document.getElementById('mediaHead').closest('.area'),tiles:h.shadowRoot.querySelectorAll('.tile').length,size:[h.offsetWidth,h.offsetHeight]}}));
const ar=await pg.evaluate(()=>{const r=document.getElementById('mediaHost').closest('.area').getBoundingClientRect();return [r.left,r.top,r.width,r.height]});
await pg.screenshot({path:'mb1.png',clip:{x:ar[0],y:ar[1],width:ar[2],height:ar[3]}});
// tooltip on a header button
const bt=await pg.evaluate(()=>{const r=document.getElementById('mediaHead').shadowRoot.getElementById('bViewMode').getBoundingClientRect();return [r.left+r.width/2,r.top+r.height/2]});
await pg.mouse.move(bt[0],bt[1]);await sl(700);console.log('tip',await pg.evaluate(()=>{const t=document.getElementById('mediaPop').shadowRoot.getElementById('tip');return t.classList.contains('on')+' '+t.textContent}));
await pg.mouse.click(bt[0],bt[1]);await sl(400);
await pg.screenshot({path:'mb2.png',clip:{x:ar[0],y:ar[1],width:ar[2],height:ar[3]}});
// typing into search must not trigger canvas keys
const q=await pg.evaluate(()=>{const r=document.getElementById('mediaHead').shadowRoot.getElementById('q').getBoundingClientRect();return [r.left+20,r.top+r.height/2]});
await pg.mouse.click(q[0],q[1]);const lc=await pg.evaluate(()=>__d.layers.length);await pg.keyboard.type('portrait');await sl(400);
console.log('q',await pg.evaluate(()=>document.getElementById('mediaHead').shadowRoot.getElementById('q').value),'layers',lc,await pg.evaluate(()=>__d.layers.length),'hits',await pg.evaluate(()=>document.getElementById('mediaHead').shadowRoot.getElementById('hits').textContent));
await pg.screenshot({path:'mb3.png',clip:{x:ar[0],y:ar[1]-10,width:ar[2],height:Math.min(ar[3]+10,400)}});
await pg.keyboard.press('Escape');await sl(200);
// right-click a tile opens its menu
const t=await pg.evaluate(()=>{const e=document.getElementById('mediaHost').shadowRoot.querySelector('.tile,.lr');const r=e.getBoundingClientRect();return [r.left+20,r.top+10]});
await pg.mouse.click(t[0],t[1],{button:'right'});await sl(300);console.log('ctx menu',await pg.evaluate(()=>document.getElementById('mediaPop').shadowRoot.querySelectorAll('.c-menu .c-menuitem').length));
await pg.screenshot({path:'mb4.png'});
console.log(errs.join('\n')||'no errors');await b.close()})();
