const {chromium}=require('playwright');const sl=ms=>new Promise(r=>setTimeout(r,ms));
(async()=>{const b=await chromium.launch({args:['--use-angle=swiftshader','--enable-unsafe-swiftshader']});const pg=await b.newPage({viewport:{width:1600,height:900}});const errs=[];pg.on('pageerror',e=>errs.push(e.message));
await pg.goto('http://localhost:8766/test.html',{waitUntil:'networkidle'});await pg.evaluate(()=>localStorage.clear());await pg.reload({waitUntil:'networkidle'});await sl(1200);
const chip=await pg.evaluate(()=>{const a=document.getElementById('timelineHost').closest('.area');const c=a.querySelector('.chip.cur');const r=c.getBoundingClientRect();return [r.left+r.width/2,r.top+r.height/2]});
await pg.mouse.click(chip[0],chip[1]);await sl(300);
const it=await pg.evaluate(()=>{const m=[...document.querySelectorAll('.menu button, .c-menu button, [role=menuitem]')].find(x=>/^\s*Media/.test(x.textContent));const r=m.getBoundingClientRect();return [r.left+r.width/2,r.top+r.height/2]});
await pg.mouse.click(it[0],it[1]);await sl(1200);
const R=()=>[...document.querySelectorAll('*')].find(h=>h.shadowRoot&&h.shadowRoot.getElementById('bNewComp')).shadowRoot;
const z=await pg.evaluate(R=>{const s=eval(R)();const r=s.getElementById('bNewComp').getBoundingClientRect();const c=s.getElementById('content').getBoundingClientRect();return [r.right,r.bottom,r.width,c.right,c.bottom]},'('+R.toString()+')');console.log('tile',z);
// click tile with Test video selected -> new comp
const tv=await pg.evaluate(R=>{const s=eval(R)();const t=[...s.querySelectorAll('[data-id]')].find(x=>/Test video/.test(x.textContent));const r=t.getBoundingClientRect();return [r.left+20,r.top+10]},'('+R.toString()+')');
await pg.evaluate(()=>{window.__ev=[];{const h=[...document.querySelectorAll('*')].find(h=>h.shadowRoot&&h.shadowRoot.getElementById('bNewComp'));const z=h.shadowRoot.getElementById('bNewComp');for(const t of ['dragenter','dragover','dragleave','drop'])z.addEventListener(t,e=>window.__ev.push('Z'+t+':'+e.defaultPrevented+':'+[...e.dataTransfer.types]))}for(const t of ['dragstart','dragover','drop','dragend'])addEventListener(t,e=>{if(t==='dragover')window.__types=[...e.dataTransfer.types];const p=e.composedPath()[0];window.__ev.push(t+':'+(p.id||p.className||p.tagName)+':'+e.defaultPrevented)},true)});await pg.mouse.move(tv[0],tv[1]);await pg.mouse.down();await pg.mouse.move(tv[0]+30,tv[1]+10,{steps:5});await pg.mouse.move(z[0]-20,z[1]-10,{steps:10});await sl(200);console.log('types',await pg.evaluate(()=>window.__types));console.log('zone class',await pg.evaluate(R=>eval(R)().getElementById('bNewComp').className,'('+R.toString()+')'));await pg.mouse.up();await sl(1500);console.log(await pg.evaluate(()=>[...new Set(window.__ev)].slice(0,30)));
console.log('comp after tile',await pg.evaluate(()=>__d.run('return x.COMPS.length+" "+x.comp.name')),await pg.evaluate(()=>__d.layers.length));
// bin rename by dblclick
await pg.evaluate(R=>{eval(R)().getElementById('bNewBin').click()},'('+R.toString()+')');await sl(300);await pg.keyboard.press('Enter');await sl(300);
const nb=await pg.evaluate(R=>{const n=eval(R)().querySelector('#side [data-bin] .nm');const r=n.getBoundingClientRect();return [r.left+5,r.top+r.height/2]},'('+R.toString()+')');
await pg.mouse.dblclick(nb[0],nb[1]);await sl(300);console.log('rename input',await pg.evaluate(R=>!!eval(R)().querySelector('#side input.rn'),'('+R.toString()+')'));
await pg.keyboard.type('Video');await pg.keyboard.press('Enter');await sl(300);console.log('bin name',await pg.evaluate(R=>eval(R)().querySelector('#side [data-bin] .nm').textContent,'('+R.toString()+')'));
await pg.screenshot({path:'/tmp/t/mbz.png'});console.log(errs.length?errs:'no errors');await b.close()})();
