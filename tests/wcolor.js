// Curves, Gradient Map, Map Range: search, Properties widgets, direct manipulation, undo
const {chromium}=require('playwright');const sl=ms=>new Promise(r=>setTimeout(r,ms));const addMedia=require('./_media.js');
(async()=>{const b=await chromium.launch({args:['--use-angle=swiftshader','--enable-unsafe-swiftshader']});const pg=await b.newPage({viewport:{width:1600,height:900}});const errs=[];pg.on('pageerror',e=>errs.push(e.message));pg.on('console',m=>{if(m.type()==='error')errs.push(m.text())});
let bad=0;const ok=(n,c,x)=>{console.log((c?'ok   ':'FAIL ')+n,c?'':JSON.stringify(x));if(!c)bad++};
await pg.goto('http://localhost:8766/test.html',{waitUntil:'networkidle'});await pg.evaluate(()=>localStorage.clear());await pg.reload({waitUntil:'networkidle'});await sl(1500);await addMedia(pg,'Test video');await addMedia(pg,'Overlay');await pg.evaluate(()=>__d.setT(__d.layers[0].in+30));await sl(800);
const p=await pg.$$eval('.tl-bar',x=>{const b=x.find(b=>b.textContent=='Test video')||x[0];const r=b.getBoundingClientRect();return [r.left+30,r.top+r.height/2]});await pg.mouse.click(p[0],p[1]);await sl(300);
const add=async(t,x=600,y=300)=>{await pg.mouse.move(x,y);await pg.keyboard.press('Control+Space');await sl(300);await pg.keyboard.type(t);await sl(300);const r=await pg.evaluate(()=>[...document.querySelectorAll('.search .si b')].map(x=>x.textContent).join('|'));await pg.keyboard.press('Enter');await sl(700);return r};
let q0=await add('curves');ok('search: Curves first',q0.startsWith('Curves|'),q0);
let g=await pg.$('.fxc-graph');let gb=await g.boundingBox();ok('a square graph',gb.width>100&&Math.abs(gb.width-gb.height)<1,gb);
// S-curve: add a point at 25% and pull it down, 75% up
const at=(x,y)=>[gb.x+6+x*(gb.width-12),gb.y+6+(1-y)*(gb.height-12)];
let q=at(.25,.25);await pg.mouse.move(q[0],q[1]);await pg.mouse.down();let q2=at(.25,.12);await pg.mouse.move(q2[0],q2[1],{steps:4});await pg.mouse.up();await sl(200);
q=at(.75,.75);await pg.mouse.move(q[0],q[1]);await pg.mouse.down();q2=at(.75,.9);await pg.mouse.move(q2[0],q2[1],{steps:4});await pg.mouse.up();await sl(200);
q0=await pg.evaluate(()=>__d.layers.find(l=>l.name=='Test video').effects[0].values.curves.master);ok('two points added and dragged',q0.length===4&&[[0,0],[.25,.12],[.75,.9],[1,1]].every((p,i)=>p.every((v,j)=>Math.abs(v-q0[i][j])<.02)),q0);
// red channel: pick R chip, lift the middle
await pg.click('.fxc-chip.fxc-r');q=at(.5,.5);await pg.mouse.move(q[0],q[1]);await pg.mouse.down();q2=at(.5,.62);await pg.mouse.move(q2[0],q2[1],{steps:3});await pg.mouse.up();await sl(200);
// drag a point off the graph = removed
q=at(.5,.62);await pg.mouse.move(q[0],q[1]);await pg.mouse.down();await pg.mouse.move(q[0],q[1]+20);await pg.mouse.move(q[0],gb.y+gb.height+80,{steps:3});await pg.mouse.up();await sl(200);
const red=()=>pg.evaluate(()=>__d.layers.find(l=>l.name=='Test video').effects[0].values.curves.r.length);ok('dragged off the graph = removed',await red()===2,await red());
q=at(.5,.5);await pg.mouse.move(q[0],q[1]);await pg.mouse.down();q2=at(.5,.62);await pg.mouse.move(q2[0],q2[1],{steps:3});await pg.mouse.up();await sl(500);
ok('a point again',await red()===3);
// undo once restores
await pg.mouse.move(700,350);await pg.keyboard.press('Control+z');await sl(300);
ok('one undo',await red()===2,await red());
// Gradient Map
q0=await add('gradient map');ok('search: Gradient Map first',q0.startsWith('Gradient Map|'),q0);
const s=await pg.$('.fxr-strip');const sb=await s.boundingBox();
await pg.mouse.click(sb.x+sb.width*.5,sb.y+sb.height/2);await sl(200);
const stops=()=>pg.evaluate(()=>__d.layers.find(l=>l.name=='Test video').effects[1].values.ramp.stops);q0=await stops();ok('a click adds a stop with the colour that is there',q0.length===3&&q0.some(s=>Math.abs(s.p-.5)<.02&&/^#(7f|80|81)/i.test(s.c)),q0);
// set its colour via data (picker is its own UI), then drag first stop off
await sl(100);

const st=await pg.$$('.fxr-stop');const stb=await st[0].boundingBox();await pg.mouse.move(stb.x+6,stb.y+6);await pg.mouse.down();await pg.mouse.move(stb.x+6,stb.y+90,{steps:4});await pg.mouse.up();await sl(200);
ok('dragged off the strip = removed',(await stops()).length===2);
q0=await add('map range');ok('search: Map Range first',q0.startsWith('Map Range|'),q0);
q0=await pg.evaluate(()=>[...document.querySelectorAll('.pldet .prow .plabel')].map(x=>x.textContent).join('|'));ok('its values, then the shared ones',q0.startsWith('From min|From max|To min|To max|Interpolation|')&&/Blend mode\|Mix/.test(q0),q0);
ok('no errors',!errs.length,errs);console.log(bad?bad+' failed':'all ok');process.exitCode=bad?1:0;await b.close()})();
