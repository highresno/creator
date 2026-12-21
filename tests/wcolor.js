// Curves, Gradient Map, Map Range: search, Properties widgets, direct manipulation, render, nodes
const {chromium}=require('playwright');const sl=ms=>new Promise(r=>setTimeout(r,ms));const addMedia=require('./_media.js');
(async()=>{const b=await chromium.launch({args:['--use-angle=swiftshader','--enable-unsafe-swiftshader']});const pg=await b.newPage({viewport:{width:1600,height:900}});const errs=[];pg.on('pageerror',e=>errs.push(e.message));pg.on('console',m=>{if(m.type()==='error')errs.push(m.text())});
await pg.goto('http://localhost:8766/test.html',{waitUntil:'networkidle'});await pg.evaluate(()=>localStorage.clear());await pg.reload({waitUntil:'networkidle'});await sl(1500);await addMedia(pg,'Test video');await addMedia(pg,'Overlay');await pg.evaluate(()=>__d.setT(__d.layers[0].in+30));await sl(800);
const p=await pg.$$eval('.tl-bar',x=>{const b=x.find(b=>b.textContent=='Test video')||x[0];const r=b.getBoundingClientRect();return [r.left+30,r.top+r.height/2]});await pg.mouse.click(p[0],p[1]);await sl(300);
const add=async(t,x=600,y=300)=>{await pg.mouse.move(x,y);await pg.keyboard.press('Control+Space');await sl(300);await pg.keyboard.type(t);await sl(300);const r=await pg.evaluate(()=>[...document.querySelectorAll('.search .si b')].map(x=>x.textContent).join('|'));await pg.keyboard.press('Enter');await sl(700);return r};
console.log('search curves:',await add('curves'));
let g=await pg.$('.fxc-graph');let gb=await g.boundingBox();console.log('graph',Math.round(gb.width),Math.round(gb.height));
// S-curve: add a point at 25% and pull it down, 75% up
const at=(x,y)=>[gb.x+6+x*(gb.width-12),gb.y+6+(1-y)*(gb.height-12)];
let q=at(.25,.25);await pg.mouse.move(q[0],q[1]);await pg.mouse.down();let q2=at(.25,.12);await pg.mouse.move(q2[0],q2[1],{steps:4});await pg.mouse.up();await sl(200);
q=at(.75,.75);await pg.mouse.move(q[0],q[1]);await pg.mouse.down();q2=at(.75,.9);await pg.mouse.move(q2[0],q2[1],{steps:4});await pg.mouse.up();await sl(200);
console.log('master pts',await pg.evaluate(()=>JSON.stringify(__d.layers.find(l=>l.name=='Test video').effects[0].values.curves.master.map(p=>p.map(v=>+v.toFixed(2))))));
// red channel: pick R chip, lift the middle
await pg.click('.fxc-chip.fxc-r');q=at(.5,.5);await pg.mouse.move(q[0],q[1]);await pg.mouse.down();q2=at(.5,.62);await pg.mouse.move(q2[0],q2[1],{steps:3});await pg.mouse.up();await sl(200);
// drag a point off the graph = removed
q=at(.5,.62);await pg.mouse.move(q[0],q[1]);await pg.mouse.down();await pg.mouse.move(q[0],q[1]+20);await pg.mouse.move(q[0],gb.y+gb.height+80,{steps:3});await pg.mouse.up();await sl(200);
console.log('red after drag-off',await pg.evaluate(()=>JSON.stringify(__d.layers.find(l=>l.name=='Test video').effects[0].values.curves.r)));
q=at(.5,.5);await pg.mouse.move(q[0],q[1]);await pg.mouse.down();q2=at(.5,.62);await pg.mouse.move(q2[0],q2[1],{steps:3});await pg.mouse.up();await sl(500);
await pg.screenshot({path:'/tmp/t/curves.png'});
// undo once restores
await pg.mouse.move(700,350);await pg.keyboard.press('Control+z');await sl(300);
console.log('red after undo',await pg.evaluate(()=>__d.layers.find(l=>l.name=='Test video').effects[0].values.curves.r.length));
// Gradient Map
console.log('search gradient:',await add('gradient map'));
const s=await pg.$('.fxr-strip');const sb=await s.boundingBox();
await pg.mouse.click(sb.x+sb.width*.5,sb.y+sb.height/2);await sl(200);
console.log('stops',await pg.evaluate(()=>JSON.stringify(__d.layers.find(l=>l.name=='Test video').effects[1].values.ramp.stops)));
// set its colour via data (picker is its own UI), then drag first stop off
await sl(100);
await pg.screenshot({path:'/tmp/t/gradmap.png'});
const st=await pg.$$('.fxr-stop');const stb=await st[0].boundingBox();await pg.mouse.move(stb.x+6,stb.y+6);await pg.mouse.down();await pg.mouse.move(stb.x+6,stb.y+90,{steps:4});await pg.mouse.up();await sl(200);
console.log('stops after drag-off',await pg.evaluate(()=>__d.layers.find(l=>l.name=='Test video').effects[1].values.ramp.stops.length));
console.log('search map range:',await add('map range'));
console.log('rows',await pg.evaluate(()=>[...document.querySelectorAll('.pldet .prow .plabel')].map(x=>x.textContent).join('|')));
await pg.screenshot({path:'/tmp/t/maprange.png'});
// nodes: Effect Nodes + add the three nodes over the Nodes panel
console.log('search en:',await add('effect nodes'));
const hd=await pg.$$('.pldet .fxhead');const r=await hd[hd.length-1].boundingBox();await pg.mouse.click(r.x+60,r.y+r.height/2);await sl(60);await pg.mouse.click(r.x+60,r.y+r.height/2);await sl(800);
const nb=await pg.evaluate(()=>{const r=document.getElementById('nodesHost').getBoundingClientRect();return [r.left,r.top,r.width,r.height]});
const inHd=await pg.$('.ng-node.io .ng-hd');const ib=await inHd.boundingBox();await pg.mouse.click(ib.x+20,ib.y+ib.height/2);await sl(200);
console.log('node search:',await add('map range',nb[0]+nb[2]/2,nb[1]+nb[3]/2));
await add('gradient',nb[0]+nb[2]/2,nb[1]+nb[3]/2);
console.log('nodes',await pg.evaluate(()=>[...document.querySelectorAll('.ng-node .ng-nm')].map(x=>x.textContent).join(',')));
await pg.mouse.move(nb[0]+100,nb[1]+100);await pg.keyboard.press('KeyF');await sl(500);
await pg.screenshot({path:'/tmp/t/nodes.png'});
console.log(errs.join('\n')||'no errors');await b.close()})();
