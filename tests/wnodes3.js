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
const inHd=await pg.$('.ng-node.io .ng-hd');const ib=await inHd.boundingBox();await pg.mouse.click(ib.x+20,ib.y+ib.height/2);await sl(200);
const nb=await pg.evaluate(()=>{const r=document.querySelector('#nodesHost .ng-view').getBoundingClientRect();return [r.left,r.top,r.width,r.height]});
await add('blur 30',nb[0]+nb[2]/2,nb[1]+nb[3]/2,()=>pg.evaluate(()=>{const L=__ng.links().find(l=>__ng.node(__ng.t().g,l.to).type==='out');const p=L.pts[Math.floor(L.pts.length/2)];const w=__ng.world().getBoundingClientRect();return [w.left+p[0]*__ng.cam().z,w.top+p[1]*__ng.cam().z]}));await sl(500);
console.log('after blur',await st());
// expose radius by dragging its socket to empty space
let s=await pg.evaluate(()=>{const e=document.querySelector('.ng-node .prow[data-pid=radius] .ng-sock');const r=e.getBoundingClientRect();return [r.left+r.width/2,r.top+r.height/2]});
await pg.mouse.move(s[0],s[1]);await pg.mouse.down();await pg.mouse.move(s[0]-120,s[1]-150,{steps:6});await pg.mouse.up();await sl(500);
console.log('after expose',await st());
console.log('props inputs:',await pg.evaluate(()=>[...document.querySelectorAll('#propsHost .prow .plabel')].map(x=>x.textContent).join(',')));
await pg.screenshot({path:'/tmp/n1.png'});
// deselect all nodes, add math at empty spot then drag it onto the Input->Blur noodle
await pg.mouse.click(nb[0]+nb[2]-300,nb[1]+nb[3]-40);await sl(200);
await add('add math node',nb[0]+nb[2]-300,nb[1]+nb[3]-120);await sl(400);
console.log('after math add',await st());
const mh=await pg.evaluate(()=>{const d=[...document.querySelectorAll('.ng-node')].find(x=>x.querySelector('.ng-nm')&&x.querySelector('.ng-nm').textContent==='Math');const r=d.querySelector('.ng-hd').getBoundingClientRect();return [r.left+40,r.top+r.height/2]});
const lk=await pg.evaluate(()=>{const L=__ng.links().find(l=>__ng.node(__ng.t().g,l.to).type==='gaussian_blur');const p=L.pts[Math.floor(L.pts.length/2)];const w=__ng.world().getBoundingClientRect();return [w.left+p[0]*__ng.cam().z,w.top+p[1]*__ng.cam().z]});
await pg.mouse.move(mh[0],mh[1]);await pg.mouse.down();await pg.mouse.move(lk[0],lk[1],{steps:10});await sl(100);
console.log('hot path:',await pg.evaluate(()=>!!document.querySelector('.ng-links path.hot')));
await pg.mouse.up();await sl(400);console.log('after insert',await st());
await pg.screenshot({path:'/tmp/n2.png'});
// arrange
await add('arrange nodes',nb[0]+nb[2]/2,nb[1]+nb[3]/2);console.log('after arrange',await st());
// knife across all
const box=await pg.evaluate(()=>{const r=document.querySelector('#nodesHost .ng-view').getBoundingClientRect();return [r.left,r.top,r.width,r.height]});
const before=(await st()).links;
// figure a link midpoint to cut
const mid=await pg.evaluate(()=>{const L=__ng.links().find(l=>__ng.node(__ng.t().g,l.to).type==='gaussian_blur'&&l.k==='in');const p=L.pts[Math.floor(L.pts.length/2)];const w=__ng.world().getBoundingClientRect();return [w.left+p[0]*__ng.cam().z,w.top+p[1]*__ng.cam().z]});
await pg.keyboard.down('Control');await pg.mouse.move(mid[0],mid[1]-40);await pg.mouse.down({button:'right'});await pg.mouse.move(mid[0],mid[1]+40,{steps:5});await pg.mouse.up({button:'right'});await pg.keyboard.up('Control');await sl(400);
console.log('links before/after knife',before,(await st()).links,'menu open?',await pg.evaluate(()=>!!document.querySelector('.menu:not(.ngdrop)')));
await pg.keyboard.press('Control+z');await sl(300);console.log('after undo',(await st()).links);
// shift+rmb reroute on the out link
const mid2=await pg.evaluate(()=>{const L=__ng.links().find(l=>__ng.node(__ng.t().g,l.to).type==='out');const p=L.pts[Math.floor(L.pts.length/2)];const w=__ng.world().getBoundingClientRect();return [w.left+p[0]*__ng.cam().z,w.top+p[1]*__ng.cam().z]});
await pg.keyboard.down('Shift');await pg.mouse.move(mid2[0],mid2[1]-40);await pg.mouse.down({button:'right'});await pg.mouse.move(mid2[0],mid2[1]+40,{steps:5});await pg.mouse.up({button:'right'});await pg.keyboard.up('Shift');await sl(400);
console.log('after reroute',await st());
await add('add frame',nb[0]+100,nb[1]+100);console.log('after frame',(await st()).nodes.split('|').length);
// layer input
await add('add layer input',nb[0]+nb[2]/2,nb[1]+nb[3]/2);console.log('after layer input',await st());
console.log('props:',await pg.evaluate(()=>[...document.querySelectorAll('#propsHost .prow')].map(x=>x.textContent.trim().slice(0,30)).join(' / ')));
await pg.screenshot({path:'/tmp/n3.png'});
// pick the Overlay layer in the Layer field
let lf=await pg.$('#propsHost .ng-lf');let lb=await lf.boundingBox();await pg.mouse.click(lb.x+20,lb.y+lb.height/2);await sl(300);
console.log('layer list:',await pg.evaluate(()=>[...document.querySelectorAll('.ngdrop .mi')].map(x=>x.textContent).join('|')));
await pg.keyboard.type('over');await sl(100);await pg.keyboard.press('Enter');await sl(500);
console.log('layer field:',await pg.evaluate(()=>document.querySelector('#propsHost .ng-lf').textContent));
// link the layer input into a Blend: add blend after math? just check render key works: link Layer socket to Output's input
const ls=await pg.evaluate(()=>{const e=[...document.querySelectorAll('.ng-node .ng-sock.out:not(.val)')].find(x=>x.dataset.n.startsWith('i'));const r=e.getBoundingClientRect();return [r.left+r.width/2,r.top+r.height/2]});
const os=await pg.evaluate(()=>{const n=[...document.querySelectorAll('.ng-node')].find(x=>x.querySelector('.ng-nm')&&x.querySelector('.ng-nm').textContent==='Output');const e=n.querySelector('.ng-sock.in');const r=e.getBoundingClientRect();return [r.left+r.width/2,r.top+r.height/2]});
const vb=await pg.screenshot({clip:{x:200,y:120,width:600,height:400}});
await pg.mouse.move(ls[0],ls[1]);await pg.mouse.down();await pg.mouse.move(os[0],os[1],{steps:8});await pg.mouse.up();await sl(800);
console.log('after layer->output',await st());
const va=await pg.screenshot({clip:{x:200,y:120,width:600,height:400}});console.log('viewer changed by layer input:',Buffer.compare(va,vb)!==0);
await pg.screenshot({path:'/tmp/n4.png'});
// X on math: chain must close
await pg.mouse.click(nb[0]+nb[2]-200,nb[1]+20);await pg.keyboard.press('f');await sl(400);
const mh2=await pg.evaluate(()=>{const d=[...document.querySelectorAll('.ng-node')].find(x=>x.querySelector('.ng-nm')&&x.querySelector('.ng-nm').textContent==='Math');const r=d.querySelector('.ng-hd').getBoundingClientRect();return [r.left+40,r.top+r.height/2]});
console.log('mh2',mh2,await pg.evaluate(([x,y])=>{const e=document.elementFromPoint(x,y);return e&&e.className+' / '+(e.closest('[data-id]')||{}).className},mh2));await pg.mouse.click(mh2[0],mh2[1]);await sl(200);console.log('sel after click',await pg.evaluate(()=>[...document.querySelectorAll('.ng-node.sel,.ng-frame.sel')].map(x=>x.className).join('|')));await pg.keyboard.press('x');await sl(400);console.log('after X math',await st());
// pin + select other layer: the panel keeps the pinned graph (no preview window, Magnus)
await pg.evaluate(()=>{[...document.querySelectorAll('.ng-head .ngib')].pop().click()});await sl(300);
await pg.evaluate(()=>__d.run('x.sel=__d.layers.find(l=>l.name==="Overlay");x.selSet.clear();x.selSet.add(x.sel);x.panelBuild()'));await sl(800);
console.log('dbg',await pg.evaluate(()=>[__ng.pin(),!!(__ng.t()&&__ng.t().e)]));console.log('no preview:',await pg.evaluate(()=>!document.querySelector('.ng-prev')),'head:',await pg.evaluate(()=>document.querySelector('.ng-head').textContent));
await pg.screenshot({path:'/tmp/n5.png'});
console.log([...new Set(errs)].slice(0,15).join('\n')||'no errors');await b.close()})();
