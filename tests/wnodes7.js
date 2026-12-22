const {chromium}=require('playwright');const sl=ms=>new Promise(r=>setTimeout(r,ms));
(async()=>{const b=await chromium.launch({args:['--use-angle=swiftshader','--enable-unsafe-swiftshader']});const pg=await b.newPage({viewport:{width:1600,height:1400}});const errs=[];pg.on('pageerror',e=>errs.push(e.message));pg.on('console',m=>{if(m.type()==='error'||m.type()==='warning')errs.push('console: '+m.text())});
await pg.goto('http://localhost:8766/test.html',{waitUntil:'networkidle'});await pg.evaluate(()=>localStorage.clear());await pg.reload({waitUntil:'networkidle'});await sl(1500);await require('./_media.js')(pg,'Test video');await require('./_media.js')(pg,'Overlay');await pg.evaluate(()=>__d.setT(__d.layers[0].in+30));await sl(600);
const bar=async n=>pg.$$eval('.tl-bar',(x,n)=>{const b=x.find(b=>b.textContent==n);const r=b.getBoundingClientRect();return [r.left+30,r.top+r.height/2]},n);
console.log('bars',await pg.$$eval('.tl-bar',x=>x.map(b=>b.textContent).join('|')));
let p=await bar('Test video');await pg.mouse.click(p[0],p[1]);await sl(400);
const add=async(q,x,y,at)=>{await pg.mouse.move(x,y);await sl(50);await pg.keyboard.press('Control+Space');await sl(300);await pg.keyboard.type(q);await sl(300);await pg.keyboard.press('Enter');await sl(300);if(await pg.evaluate(()=>__ng.grabbing())){const c=at?await at():[x,y];await pg.mouse.move(c[0],c[1],{steps:4});await sl(100);await pg.mouse.click(c[0],c[1])}await sl(600)};
await add('effect nodes',600,300);
await add('show effect nodes',600,300);await sl(500);
const st=()=>pg.evaluate(()=>{const t=__ng.t();return t?{nodes:t.g.nodes.map(n=>n.type+'@'+n.x+','+n.y+' inp='+JSON.stringify(n.inp)+' vin='+JSON.stringify(n.vin)).join(' | '),inputs:t.g.inputs.map(i=>i.name+':'+i.type).join(','),links:__ng.links().length}:null});
console.log('head picker:',await pg.evaluate(()=>{const h=document.querySelector('.ng-head');return h&&h.isConnected&&h.parentElement.className+' '+h.textContent}));
// select Input node, add blur (goes after it)
// Magnus: the main image stream is straight: image in + out on the header, inserts land in line, moving snaps the image wire level
const nb=await pg.evaluate(()=>{const r=document.querySelector('#nodesHost .ng-view').getBoundingClientRect();return [r.left,r.top,r.width,r.height]});
const linkMid=()=>pg.evaluate(()=>{const L=__ng.links().find(l=>__ng.node(__ng.t().g,l.to).type==='out');const p=L.pts[Math.floor(L.pts.length/2)];const w=__ng.world().getBoundingClientRect();return [w.left+p[0]*__ng.cam().z,w.top+p[1]*__ng.cam().z]});
const free=[nb[0]+60,nb[1]+40];
await add('blur 30',free[0],free[1],linkMid);
await add('add blend node',free[0],free[1],linkMid);
const slope=()=>pg.evaluate(()=>__ng.links().filter(l=>!l.path.classList.contains('val')).map(l=>__ng.node(__ng.t().g,l.to).type+':'+l.k+':'+Math.round(l.pts.at(-1)[1]-l.pts[0][1])).join(' '));
const heads=await pg.evaluate(()=>[...document.querySelectorAll('#nodesHost .ng-node:not(.ng-rr)')].map(d=>{const h=d.querySelector('.ng-hd').getBoundingClientRect();return d.querySelector('.ng-nm').textContent+':'+[...d.querySelectorAll('.ng-hd>.ng-sock')].map(s=>s.dataset.k+(Math.abs(s.getBoundingClientRect().top+s.getBoundingClientRect().height/2-(h.top+h.height/2))<1?'=':'!')).join(',')}).join(' '));
const s1=await slope();
// move the blur 10 px down: snaps back level; 70 px down: stays
const hd=async name=>pg.evaluate(n=>{const d=[...document.querySelectorAll('#nodesHost .ng-node')].find(x=>x.querySelector('.ng-nm')?.textContent===n);const r=d.querySelector('.ng-hd').getBoundingClientRect();return [r.left+60,r.top+r.height/2]},name);
let h=await hd('Gaussian Blur');await pg.mouse.move(h[0],h[1]);await pg.mouse.down();await pg.mouse.move(h[0]+4,h[1]+10,{steps:5});await pg.mouse.up();await sl(300);const s2=await slope();
h=await hd('Gaussian Blur');await pg.mouse.move(h[0],h[1]);await pg.mouse.down();await pg.mouse.move(h[0]+4,h[1]+70,{steps:8});await pg.mouse.up();await sl(300);const s3=await slope();
await pg.screenshot({path:'/tmp/straight.png'});
console.log(JSON.stringify({heads,s1,s2,s3}),errs.filter(e=>!/GL Driver/.test(e)).slice(0,3));
const lvl=s=>s.split(' ').filter(x=>/^(gaussian_blur|blend|out):(in|a):/.test(x)).every(x=>x.endsWith(':0'));
const ok=!/!/.test(heads)&&lvl(s1)&&lvl(s2)&&!lvl(s3)&&!errs.filter(e=>!/GL Driver/.test(e)).length;console.log(ok?'PASS':'FAIL');await b.close()})();
