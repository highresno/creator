const {chromium}=require('playwright');const sl=ms=>new Promise(r=>setTimeout(r,ms));
(async()=>{const b=await chromium.launch({args:['--use-angle=swiftshader','--enable-unsafe-swiftshader']});const pg=await b.newPage({viewport:{width:1600,height:1400}});const errs=[];pg.on('pageerror',e=>errs.push(e.message));pg.on('console',m=>{if(m.type()==='error'||m.type()==='warning')errs.push('console: '+m.text())});
await pg.goto('http://localhost:8766/test.html',{waitUntil:'networkidle'});await pg.evaluate(()=>localStorage.clear());await pg.reload({waitUntil:'networkidle'});await sl(1500);await require('./_media.js')(pg,'Test video');await require('./_media.js')(pg,'Overlay');await pg.evaluate(()=>__d.setT(__d.layers[0].in+30));await sl(600);
const bar=async n=>pg.$$eval('.tl-bar',(x,n)=>{const b=x.find(b=>b.textContent==n);const r=b.getBoundingClientRect();return [r.left+30,r.top+r.height/2]},n);
console.log('bars',await pg.$$eval('.tl-bar',x=>x.map(b=>b.textContent).join('|')));
let p=await bar('Test video');await pg.mouse.click(p[0],p[1]);await sl(400);
const add=async(q,x,y)=>{await pg.mouse.move(x,y);await sl(50);await pg.keyboard.press('Control+Space');await sl(300);await pg.keyboard.type(q);await sl(300);await pg.keyboard.press('Enter');await sl(600)};
await add('effect nodes',600,300);
await add('show effect nodes',600,300);await sl(500);
const st=()=>pg.evaluate(()=>{const t=__ng.t();return t?{nodes:t.g.nodes.map(n=>n.type+'@'+n.x+','+n.y+' inp='+JSON.stringify(n.inp)+' vin='+JSON.stringify(n.vin)).join(' | '),inputs:t.g.inputs.map(i=>i.name+':'+i.type).join(','),links:__ng.links().length}:null});
console.log('head picker:',await pg.evaluate(()=>{const h=document.querySelector('.ng-head');return h&&h.isConnected&&h.parentElement.className+' '+h.textContent}));
// select Input node, add blur (goes after it)
// a node from search follows the pointer: click over a noodle inserts it, Esc / right-click drop it (Magnus)
const nb=await pg.evaluate(()=>{const r=document.querySelector('#nodesHost .ng-view').getBoundingClientRect();return [r.left,r.top,r.width,r.height]});
const cnt=()=>pg.evaluate(()=>__ng.t().g.nodes.length);
const linkMid=()=>pg.evaluate(()=>{const L=__ng.links().find(l=>__ng.node(__ng.t().g,l.to).type==='out');const p=L.pts[Math.floor(L.pts.length/2)];const w=__ng.world().getBoundingClientRect();return [w.left+p[0]*__ng.cam().z,w.top+p[1]*__ng.cam().z]});
const n0=await cnt();const free=[nb[0]+60,nb[1]+40];
await add('blur 30',free[0],free[1]);const n1=await cnt();
const m=await linkMid();await pg.mouse.move(m[0]-30,m[1]-10,{steps:4});await pg.mouse.move(m[0],m[1],{steps:4});await sl(150);
const hot=await pg.evaluate(()=>!!document.querySelector('#nodesHost path.hot'));await pg.screenshot({path:'/tmp/grab.png'});
await pg.mouse.click(m[0],m[1]);await sl(400);
const chain=await pg.evaluate(()=>{const g=__ng.t().g,o=g.nodes.find(n=>n.type==='out');const b=g.nodes.find(n=>n.id===o.inp.in);return b&&b.type+'<-'+(g.nodes.find(n=>n.id===b.inp.in)||{}).type});
await add('math',free[0],free[1]);const n2=await cnt();await pg.mouse.move(free[0]+80,free[1]+30,{steps:3});await pg.keyboard.press('Escape');await sl(300);const n3=await cnt();
await add('math',free[0],free[1]);await pg.mouse.move(free[0]+80,free[1]+30,{steps:3});await pg.mouse.click(free[0]+80,free[1]+30,{button:'right'});await sl(300);const n4=await cnt();const menu=await pg.evaluate(()=>!!document.querySelector('.menu:not(.ngdrop)'));
await add('math',free[0],free[1]);await pg.mouse.move(free[0]+200,free[1]+20,{steps:3});await pg.mouse.click(free[0]+200,free[1]+20);await sl(300);const n5=await cnt();
console.log(JSON.stringify({n0,n1,hot,chain,n2,n3,n4,menu,n5}),errs.slice(0,3));
// PR 36: a node from search is a draft until it is placed, so it is not in the graph yet
const ok=n1===n0&&n2===n0+1&&hot&&chain==='gaussian_blur<-in'&&n3===n2&&n4===n2&&!menu&&n5===n2+1&&!errs.filter(e=>!/GL Driver/.test(e)).length;console.log(ok?'PASS':'FAIL');await b.close()})();
