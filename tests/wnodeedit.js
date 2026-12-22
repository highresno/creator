// Effect Nodes that work like Geometry Nodes: group outputs, empty sockets, solo in groups, double-click in and out,
// duplicate, copy / paste, fold, hide unused sockets, select all, ungroup, frame, swap. Needs dist/ on 8766 (see README).
const {chromium}=require('playwright');const sl=ms=>new Promise(r=>setTimeout(r,ms));
(async()=>{
const b=await chromium.launch({args:['--use-angle=swiftshader','--enable-unsafe-swiftshader']});
const pg=await b.newPage({viewport:{width:1600,height:1400}});const errs=[];let bad=0;
pg.on('pageerror',e=>errs.push(e.message));
const E=(f,...a)=>pg.evaluate(s=>__ng.ev(s),'('+f+')('+a.map(x=>JSON.stringify(x)).join()+')');
const ok=(name,got,want)=>{const g=JSON.stringify(got),w=JSON.stringify(want);if(g!==w)bad++;console.log(g===w?'ok  ':'FAIL',name,g===w?'':g+' wanted '+w)};
await pg.goto('http://localhost:8766/test.html',{waitUntil:'networkidle'});await E(()=>localStorage.clear());await pg.reload({waitUntil:'networkidle'});await sl(1200);
await require('./_media.js')(pg,'Test video');
const p=await pg.$eval('.tl-bar',b=>{const r=b.getBoundingClientRect();return [r.left+30,r.top+r.height/2]});await pg.mouse.click(...p);await sl(300);
const add=async q=>{await pg.mouse.move(600,300);await pg.keyboard.press('Control+Space');await sl(300);await pg.keyboard.type(q);await sl(250);await pg.keyboard.press('Enter');await sl(400)};
await add('effect nodes');await add('show effect nodes');await sl(400);
const empty=()=>E(()=>{const r=ngView.getBoundingClientRect();for(let y=r.bottom-20;y>r.top+40;y-=20)for(let x=r.left+20;x<r.right-20;x+=20){const h=document.elementFromPoint(x,y);
  if(h&&h.closest('.ng-view')&&!h.closest('.ng-node,.ng-frame,button,.ng-side')&&!ngLinkAt(ngTarget().g,ngWorldAt({clientX:x,clientY:y}),{type:'reroute'}))return [x,y]}return [r.left+r.width/2,r.bottom-20]});
const hover=async()=>pg.mouse.move(...await empty());
const key=async k=>{await hover();await pg.keyboard.press(k);await sl(250)};
const mid=(id,sel)=>E((id,sel)=>{const r=ngEl({id}).querySelector(sel).getBoundingClientRect();return [r.left+r.width/2,r.top+r.height/2]},id,sel);
const drag=async(a,c)=>{await pg.mouse.move(...a);await pg.mouse.down();await pg.mouse.move((a[0]+c[0])/2,(a[1]+c[1])/2,{steps:4});await pg.mouse.move(...c,{steps:4});await pg.mouse.up();await sl(300)};
const count=()=>E(()=>ngTarget().g.nodes.length),types=()=>E(()=>ngTarget().g.nodes.map(n=>n.type).sort());

await E(()=>{ngEdit('build',g=>{const o=g.nodes.find(n=>n.type==='out'),i=g.nodes.find(n=>n.type==='in');
  const a=ngNewNode(g,'gaussian_blur',300,0),c=ngNewNode(g,'gradient_map',600,0);a.inp.in=i.id;c.inp.in=a.id;o.inp.in=c.id;o.x=1000;o.y=0;ngSel=new Set([a.id,c.id])});ngFrame()});
await key('Control+g');
ok('Ctrl+G opens the group',await E(()=>[ngPath.length,ngTarget().g.outputs.length]),[1,1]);
await E(()=>ngFrame());await sl(200);
// empty socket on the Output: a new output, seen on the group in the parent
const ids=await E(()=>Object.fromEntries(ngTarget().g.nodes.map(n=>[n.type,n.id])));
await drag(await mid(ids.gaussian_blur,'.ng-sock.out'),await mid(ids.out,'.ng-sock.new'));
ok('cable on the empty Output socket = new output',await E(()=>{const g=ngTarget().g,o=g.nodes.find(n=>n.type==='out');return [g.outputs.map(x=>x.name),!!o.inp.o2]}),[['Image 1','Image 2'],true]);
await drag(await mid(ids.inputs,'.ng-sock.new'),await mid(ids.gaussian_blur,'.prow .ng-sock'));
ok('cable from the empty Inputs socket = new input',await E(()=>{const g=ngTarget().g,i=g.inputs.at(-1),n=g.nodes.find(n=>n.type==='gaussian_blur');return [i.name,i.type,Object.values(n.vin)[0].endsWith(i.id)]}),['Radius','number',true]);
ok('outputs listed at the side',await E(()=>[...ngOuts.children].map(r=>r.innerText.trim())),['Image 1','Image 2']);
await pg.locator('.ng-outs .ng-inrow').nth(1).click({button:'right'});await sl(200);await pg.locator('.menu .mi',{hasText:'Delete output'}).click();await sl(200);
ok('delete output',await E(()=>[ngTarget().g.outputs.length,ngTarget().g.nodes.find(n=>n.type==='out').inp.o2??null]),[1,null]);
// solo inside a group changes the picture and turning it off brings it back
const sum=async()=>{await sl(500);return pg.evaluate(()=>__ng.sum())};
await E(()=>{const g=ngTarget().g;g.nodes.find(n=>n.type==='gaussian_blur').values.radius=60;dirty=true});
const full=await sum();await E(id=>{ngSel=new Set([id]);ngDraw(true)},ids.gaussian_blur);await key('NumpadDivide');const solo=await sum();await key('NumpadDivide');
ok('solo inside a group acts',[solo!==full,await sum()===full],[true,true]);
// double-click: empty = out, group = in, one user = no number
await pg.mouse.dblclick(...await empty());await sl(300);
ok('double-click on empty space leaves',await E(()=>ngPath.length),0);
const gid=await E(()=>ngTarget().g.nodes.find(n=>n.group).id);
await E(()=>ngFrame());await sl(200);
ok('no user count with one user',await E(id=>!!ngEl({id}).querySelector('.ng-count'),gid),false);
await E(id=>{ngSel=new Set([id]);ngDraw(true)},gid);await key('NumpadDivide');ok('solo on a group keeps the group on',await sum()===full,true);await key('NumpadDivide');
const hd=await E(id=>{const r=ngEl({id}).querySelector('.ng-hd').getBoundingClientRect();return [r.right-10,r.top+r.height/2]},gid);
await pg.mouse.dblclick(...hd);await sl(300);ok('double-click on a group enters',await E(()=>ngPath.length),1);
await key('Tab');
// duplicate: follows the pointer, Esc drops it, click places it; the group stays shared
await E(id=>{ngSel=new Set([id]);ngDraw(true)},gid);
const n0=await count();await key('Shift+D');await pg.keyboard.press('Escape');await sl(200);ok('Shift+D then Esc = nothing',await count(),n0);
await key('Shift+D');await pg.mouse.down();await pg.mouse.up();await sl(300);
ok('Shift+D shares the group',await E(()=>{const g=ngTarget().g.nodes.filter(n=>n.group);return [g.length,new Set(g.map(n=>n.group)).size,NG.filter(x=>x.outputs).length]}),[2,1,1]);
ok('user count with two users',await E(id=>ngEl({id}).querySelector('.ng-count')?.textContent,gid),'2');
await key('Control+z');ok('undo duplicate',await count(),n0);
// copy between graphs
await E(id=>{ngEnter(ngNode(ngTarget().g,id));const n=ngTarget().g.nodes;ngSel=new Set(n.filter(x=>x.type!=='out').map(x=>x.id));ngDraw(true)},gid);
await key('Control+c');await key('Tab');await E(()=>ngFrame());await sl(200);await key('Control+v');await pg.mouse.down();await pg.mouse.up();await sl(300);
ok('paste in another graph brings links and inputs',await E(()=>{const g=ngTarget().g,m=g.nodes.find(n=>n.type==='gradient_map');return [g.nodes.find(n=>n.id===m.inp.in)?.type,g.inputs.map(i=>i.name)]}),['gaussian_blur',['Image','Radius']]);
await E(()=>ngFrame());await sl(200);
// fold, hide unused sockets
await E(()=>{ngSel=new Set([ngTarget().g.nodes.find(n=>n.type==='gaussian_blur').id]);ngDraw(true)});
const h=()=>E(()=>ngEl(ngTarget().g.nodes.find(n=>n.type==='gaussian_blur')).offsetHeight),h0=await h();
await key('h');const h1=await h();await pg.screenshot({path:'/tmp/wnodeedit.png'});await key('h');ok('H folds and unfolds',[h1<50,await h()],[true,h0]);
await key('Control+h');const h2=await h();await key('Control+h');ok('Ctrl+H hides unused sockets',[h2<h0,await h()],[true,h0]);
// several nodes: the same state for all, also when they start different
await E(()=>ngEdit('mixed',g=>{const io=g.nodes.find(ngIsIo),view=ngInputView(g,null,io.x,io.y+200),blur=g.nodes.find(n=>n.type==='gaussian_blur');io.compact=true;blur.fold=true;ngSel=new Set([io.id,view.id,blur.id])}));
const all3=()=>E(()=>ngPicked(ngTarget().g).map(n=>[ngIsIo(n)?ngTidyInputs(n):!!n.tidy,!!n.fold,!!n.muted].map(Number).join('')));
await key('Control+h');ok('Ctrl+H hides on all',(await all3()).map(x=>x[0]),['1','1','1']);await key('Control+h');ok('and shows on all',(await all3()).map(x=>x[0]),['0','0','0']);
await key('h');ok('H folds all',(await all3()).map(x=>x[1]),['1','1','1']);await key('h');ok('and unfolds all',(await all3()).map(x=>x[1]),['0','0','0']);
for(let i=0;i<5;i++)await key('Control+z');
await E(()=>{ngSel=new Set([ngTarget().g.nodes.find(n=>n.type==='gaussian_blur').id]);ngDraw(true)});
// frame, ungroup, swap, cut, select all
await key('Control+j');ok('Ctrl+J = frame',(await types()).includes('frame'),true);
await key('Control+z');
await E(()=>{ngSel=new Set([ngTarget().g.nodes.find(n=>n.type==='gradient_map').id]);ngDraw(true)});
await key('Shift+S');await pg.keyboard.type('gaussian');await sl(200);await pg.keyboard.press('Enter');await sl(300);
ok('Shift+S swaps and keeps the link',await E(()=>{const g=ngTarget().g,l=g.nodes.filter(n=>n.type==='gaussian_blur');return [l.length,!!l.find(n=>g.nodes.find(m=>m.id===n.inp.in)?.type==='gaussian_blur')]}),[2,true]);
await E(id=>{ngSel=new Set([id]);ngDraw(true)},gid);await key('Control+Alt+g');
ok('Ctrl+Alt+G ungroups',await E(()=>ngTarget().g.nodes.some(n=>n.group)),false);
const all=await count();await key('Control+a');ok('Ctrl+A selects all',await E(()=>ngSel.size),all);
await key('Control+x');ok('Ctrl+X cuts all but Input and Output',await types(),['in','out']);
await key('Control+z');ok('undo cut',await count(),all);
// link selected, unused groups
await E(()=>ngEdit('two',g=>{g.nodes=g.nodes.filter(n=>['in','out'].includes(n.type));const o=g.nodes.find(n=>n.type==='out');o.inp={};const a=ngNewNode(g,'gaussian_blur',300,0);o.x=900;g.nodes[0].x=0;ngSel=new Set(g.nodes.map(n=>n.id))}));
await E(()=>ngLinkPicked());ok('link selected nodes',await E(()=>{const g=ngTarget().g,a=g.nodes.find(n=>n.type==='gaussian_blur');return [!!a.inp.in,g.nodes.find(n=>n.type==='out').inp.in===a.id]}),[true,true]);
await key('Shift+A');await pg.keyboard.type('new group');await sl(200);await pg.keyboard.press('Enter');await sl(200);await pg.keyboard.press('Escape');await sl(200);
ok('New group then Esc leaves no group behind',await E(()=>NG.filter(g=>g.outputs).length),1);
ok('page errors',errs,[]);
console.log(bad?bad+' FAILED':'ALL OK');await b.close();process.exit(bad?1:0)})();
