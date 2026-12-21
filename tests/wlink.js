const {chromium}=require('playwright');const sl=ms=>new Promise(r=>setTimeout(r,ms));const addMedia=require('./_media.js');
(async()=>{const b=await chromium.launch({args:['--use-angle=swiftshader','--enable-unsafe-swiftshader']});const pg=await b.newPage({viewport:{width:1600,height:900}});const errs=[];pg.on('pageerror',e=>errs.push(e.message));
await pg.goto('http://localhost:8766/test.html',{waitUntil:'networkidle'});await pg.evaluate(()=>localStorage.clear());await pg.reload({waitUntil:'networkidle'});await sl(1500);
await addMedia(pg,'Test video');await sl(800);
const info=await pg.evaluate(()=>[...document.querySelectorAll('#props .slink')].map(b=>{const r=b.getBoundingClientRect();const pts=[[.5,.5],[.1,.1],[.9,.9],[.5,.1]].map(([fx,fy])=>{const t=document.elementFromPoint(r.x+r.width*fx,r.y+r.height*fy);return t===b||b.contains(t)?'btn':String(t.className)});return {r:[r.x,r.y,r.width,r.height].map(Math.round),pts,pressed:b.getAttribute('aria-pressed')}}));
console.log(JSON.stringify(info));
// 3 presses with a 1px wiggle on each link: every one must toggle, values must not change
const L0=await pg.evaluate(()=>{const L=__d.layers[0];return [L.sx,L.px,L.ax]});
for(let i=0;i<info.length;i++){for(const [dx,dy] of [[.5,.5],[.15,.15],[.85,.85]]){const r=await pg.evaluate(i=>{const r=document.querySelectorAll('#props .slink')[i].getBoundingClientRect();return [r.x,r.y,r.width,r.height]},i);const x=r[0]+r[2]*dx,y=r[1]+r[3]*dy;await pg.mouse.move(x,y);await pg.mouse.down();await pg.mouse.move(x+2,y);await pg.mouse.up();await sl(150)}}
console.log('pressed after 3 clicks each',JSON.stringify(await pg.evaluate(()=>[...document.querySelectorAll('#props .slink')].map(b=>b.getAttribute('aria-pressed')))));
const L=await pg.evaluate(()=>{const L=__d.layers[0];return [L.sx,L.px,L.ax,L.slink,L.plink,L.alink]});console.log('before',L0,'after',L);
// position linked: edit X by +100, Y follows
await pg.evaluate(()=>{const L=__d.layers[0];L.plink=true;__d.run('x.panelBuild()')});
const f=await pg.evaluate(()=>{const rows=[...document.querySelectorAll('#props .prow')];const r=rows.find(r=>/Position/.test(r.textContent));const v=r.querySelector('.nf .val').getBoundingClientRect();return [v.x+v.width/2,v.y+v.height/2]});
await pg.mouse.click(f[0],f[1]);await sl(200);await pg.keyboard.press('Control+a');await pg.keyboard.type('2020');await pg.keyboard.press('Enter');await sl(300);
console.log('pos linked',await pg.evaluate(()=>{const L=__d.layers[0];return [L.px,L.py]}));
// rotation: two fields
const rot=await pg.evaluate(()=>{const r=[...document.querySelectorAll('#props .prow')].find(r=>/Rotation/.test(r.textContent));return [...r.querySelectorAll('.nf')].map(n=>{const b=n.querySelector('.val').getBoundingClientRect();return [b.x+b.width/2,b.y+b.height/2,n.textContent]})});console.log('rot fields',JSON.stringify(rot.map(r=>r[2])));
await pg.mouse.click(rot[1][0],rot[1][1]);await sl(200);await pg.keyboard.press('Control+a');await pg.keyboard.type('45');await pg.keyboard.press('Enter');await sl(300);
let r2=await pg.evaluate(()=>{const r=[...document.querySelectorAll('#props .prow')].find(r=>/Rotation/.test(r.textContent));return [...r.querySelectorAll('.nf')].map(n=>{const b=n.querySelector('.val').getBoundingClientRect();return [b.x+b.width/2,b.y+b.height/2,n.textContent]})});
await pg.mouse.click(r2[0][0],r2[0][1]);await sl(200);await pg.keyboard.press('Control+a');await pg.keyboard.type('2');await pg.keyboard.press('Enter');await sl(300);
console.log('rot after 45 then 2 turns',await pg.evaluate(()=>__d.layers[0].rot),await pg.evaluate(()=>{const r=[...document.querySelectorAll('#props .prow')].find(r=>/Rotation/.test(r.textContent));return [...r.querySelectorAll('.nf')].map(n=>n.textContent)}));
const rr=await pg.evaluate(()=>{const r=[...document.querySelectorAll('#props .prow')].find(r=>/Rotation/.test(r.textContent)).getBoundingClientRect();return [r.x,r.y,r.width,r.height]});
await pg.screenshot({path:'link.png',clip:{x:rr[0]-10,y:rr[1]-110,width:rr[2]+20,height:150}});
console.log(errs.length?errs:'no errors');await b.close()})();
