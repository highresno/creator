// Gaussian Blur: edges, grow past the layer, blur alpha, big radius
const {chromium}=require('playwright');const sl=ms=>new Promise(r=>setTimeout(r,ms));const addMedia=require('./_media.js');
(async()=>{const b=await chromium.launch({args:['--use-angle=swiftshader','--enable-unsafe-swiftshader']});const pg=await b.newPage({viewport:{width:1600,height:900}});const errs=[];pg.on('pageerror',e=>errs.push(e.message));pg.on('console',m=>{if(m.type()==='error')errs.push(m.text())});
await pg.goto('http://localhost:8766/test.html',{waitUntil:'networkidle'});await pg.evaluate(()=>localStorage.clear());await pg.reload({waitUntil:'networkidle'});await sl(1500);await addMedia(pg,'Test video');await addMedia(pg,'Overlay');await pg.evaluate(()=>__d.setT(__d.layers[0].in+30));await sl(800);
const names=await pg.$$eval('.tl-bar',x=>x.map(b=>b.textContent));console.log('layers',names.join('|'));
const bar=async n=>pg.$$eval('.tl-bar',(x,n)=>{const b=x.find(b=>b.textContent==n)||x[0];const r=b.getBoundingClientRect();return [r.left+30,r.top+r.height/2]},n);
const p=await bar(process.argv[2]||'Overlay');await pg.mouse.click(p[0],p[1]);await sl(400);
const q=async t=>{await pg.mouse.move(600,300);await sl(50);await pg.keyboard.press('Control+Space');await sl(300);await pg.keyboard.type(t);await sl(300);const r=await pg.evaluate(()=>[...document.querySelectorAll('.search .si b')].map(x=>x.textContent).join('|'));await pg.keyboard.press('Escape');return r};
console.log('search blur:',await q('blur'));console.log('search curves:',await q('curves'));console.log('search glow:',await q('glow'));console.log('search preset:',await q('preset'));
await pg.mouse.move(600,300);await pg.keyboard.press('Control+Space');await sl(300);await pg.keyboard.type('blur 60');await sl(300);await pg.keyboard.press('Enter');await sl(800);
const shot=async n=>{await pg.evaluate(()=>__d.fx(''));await sl(500);await pg.screenshot({path:'/tmp/t/'+n+'.png'})};
await shot('blur-extend');
for(const [k,v] of [['edges','transparent']]){await pg.evaluate(([k,v])=>__d.fx(`sel.effects[0].values.${k}='${v}'`),[k,v]);}
await shot('blur-transparent');
await pg.evaluate(()=>__d.fx('sel.effects[0].values.blur_alpha=false'));await shot('blur-keepalpha');
await pg.evaluate(()=>__d.fx('const v=sel.effects[0].values;v.blur_alpha=true;v.radius=400'));await shot('blur-400');
console.log('props',await pg.evaluate(()=>[...document.querySelectorAll('.prow .plabel')].map(x=>x.textContent).join('|')));
console.log(errs.join('\n')||'no errors');await b.close()})();
