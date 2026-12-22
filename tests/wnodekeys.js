// Effect Nodes: keyframes on values inside a graph. Comp time, shared by every layer that uses the graph.
// Needs dist/ on 8766 (see README).
const {chromium}=require('playwright');const sl=ms=>new Promise(r=>setTimeout(r,ms));
(async()=>{
const b=await chromium.launch({args:['--use-angle=swiftshader','--enable-unsafe-swiftshader']});
const pg=await b.newPage({viewport:{width:1600,height:1400}});const errs=[];let bad=0;
pg.on('pageerror',e=>errs.push(e.message));
const E=(f,...a)=>pg.evaluate(s=>__ng.ev(s),'('+f+')('+a.map(x=>JSON.stringify(x)).join()+')');
const ok=(name,got,want)=>{const g=JSON.stringify(got),w=JSON.stringify(want);if(g!==w)bad++;console.log(g===w?'ok  ':'FAIL',name,g===w?'':g+' wanted '+w)};
await pg.goto('http://localhost:8766/test.html',{waitUntil:'networkidle'});await E(()=>localStorage.clear());await pg.reload({waitUntil:'networkidle'});await sl(1200);
await require('./_media.js')(pg,'Overlay');await sl(500);
await E(()=>{selList([layers[0]]);panelBuild();setT(layers[0].in+10)});
const add=async q=>{await pg.mouse.move(600,300);await pg.keyboard.press('Control+Space');await sl(300);await pg.keyboard.type(q);await sl(250);await pg.keyboard.press('Enter');await sl(400)};
await add('effect nodes');await add('show effect nodes');await sl(400);
await E(()=>{ngEdit('build',g=>{const o=g.nodes.find(n=>n.type==='out'),i=g.nodes.find(n=>n.type==='in');const a=ngNewNode(g,'gaussian_blur',300,0);a.inp.in=i.id;o.inp.in=a.id;o.x=700;o.y=0;i.x=0;i.y=0});ngFrame()});await sl(300);
const F='#nodesHost .ng-node:not(.io) [data-pid="radius"]';
const val=()=>E(()=>{const n=NG[0].nodes.find(n=>n.type==='gaussian_blur');return Math.round(n.values.radius*10)/10}),keys=()=>E(()=>NG[0].nodes.find(n=>n.type==='gaussian_blur').keys?.radius.map(k=>[k.f-layers[0].in,k.v.v])??null);
const at=f=>E(f=>setT(layers[0].in+f),f),type=async v=>{await pg.locator(F+' .nf').click();await sl(120);await pg.keyboard.press('Control+A');await pg.keyboard.type(String(v));await pg.keyboard.press('Enter');await sl(200)};
await type(10);await pg.locator(F+' .plabel').hover();await sl(100);await pg.keyboard.press('i');await sl(200);
ok('I over the value on the node keys it',await keys(),[[10,10]]);
ok('the field is keyed',await pg.$eval(F,r=>r.classList.contains('keyed')),true);
await at(30);await type(50);ok('auto key off: no key from an edit',(await keys()).length,1);
await pg.mouse.move(500,300);await pg.keyboard.press('i');await sl(200);
ok('I keys the value changed on this frame',await keys(),[[10,10],[30,50]]);
await at(20);ok('between the keys',await val(),30);ok('the field follows',(await pg.locator(F+' .nf').textContent()).trim().startsWith('30'),true);
await at(30);await type(60);ok('an edit on a key changes the key',await keys(),[[10,10],[30,60]]);
await pg.keyboard.press('Control+z');await sl(250);ok('undo takes it back',await keys(),[[10,10],[30,50]]);
// a second layer with the same graph
await E(()=>{const L=layerClone(layers[0]);L.in+=15;L.out+=15;L.track=1;layers.push(L);tlSort();selList([...layers]);panelBuild();tlRender(true)});await sl(200);
await E(()=>CreateShowEditor('timeline'));await sl(400);await pg.hover('#timelineHost .tl-bar');await pg.keyboard.press('u');await sl(200);await pg.keyboard.press('u');await sl(300); // a new effect's row is open: the first U closes
const rows=()=>pg.$$eval('.tl-name.sub',x=>x.map(n=>n.dataset.g).filter(g=>g.startsWith('ng.')).length),dots=()=>pg.$$eval('.tl-row.sub .tl-key',x=>x.map(d=>[+d.dataset.f,d.classList.contains('on')]));
ok('U shows the row under both layers',await rows(),2);
ok('same comp frames under both',(await dots()).map(x=>x[0]),await E(()=>[10,30,10,30].map(f=>layers[0].in+f)));
ok('shared mark',await pg.$eval('.tl-ng',n=>n.dataset.tip),'Gaussian Blur · Radius in Effect Nodes 1, shared by 2 layers');
ok('row label',await pg.$eval('.tl-name.sub .tl-ng',n=>n.parentNode.textContent),'Gaussian Blur · Radius');
await pg.locator('.tl-row.sub .tl-key').nth(1).click();await sl(200);
ok('a key picked under one layer is picked under both',(await dots()).map(x=>x[1]),[false,true,false,true]);
{const r=await pg.locator('.tl-row.sub .tl-key').nth(1).boundingBox();await pg.mouse.move(r.x+4,r.y+4);await pg.keyboard.press('g');await pg.keyboard.type('5');await pg.keyboard.press('Enter');await sl(250)}
ok('G moves it',(await keys()).map(k=>k[0]),[10,35]);
await pg.keyboard.press('Control+z');await sl(250);ok('undo the move',(await keys()).map(k=>k[0]),[10,30]);ok('a layer is still selected',await E(()=>!!sel&&!sel.ng),true);
await pg.keyboard.press('Control+Shift+z');await sl(250);ok('redo the move',(await keys()).map(k=>k[0]),[10,35]);await pg.keyboard.press('Control+z');await sl(200);
await E(()=>{const L=layers[0],o=clipState(L);tlShift(L,40);tlShift(L,-40)});ok('moving a clip leaves the keys',(await keys()).map(k=>k[0]),[10,30]);
// keys on the row, and delete
await at(20);await sl(100);await pg.locator('.tl-name.sub .tl-pb.kd').first().click();await sl(200);ok('add keyframe on the row',await keys(),[[10,10],[20,30],[30,50]]);
await pg.screenshot({path:'/tmp/nk.png'});
await pg.locator('.tl-row.sub .tl-key').nth(1).click();await pg.keyboard.press('x');await sl(250);ok('X deletes the key',await keys(),[[10,10],[30,50]]);
// into a group, copies
await E(()=>{ngSel=new Set([NG[0].nodes.find(n=>n.type==='gaussian_blur').id]);ngMakeGroup()});await sl(300);
ok('the keys follow into a group',await E(()=>{const g=NG.find(g=>g.outputs);return g.nodes.find(n=>n.type==='gaussian_blur').keys.radius.length}),2);
ok('rows are still there',await E(()=>tlKeyed(layers[0]).filter(g=>g.startsWith('ng.')).length),1);
await at(20);ok('and still animate',await E(()=>{const e=layers[0].effects.find(e=>e.effect==='effect_nodes');return ngExpanded(ngOf(e),true).nodes.find(n=>n.type==='gaussian_blur').values.radius}),30);
await sl(1300);await pg.reload({waitUntil:'networkidle'});await sl(1500);ok('saved with the project',await E(()=>NG.flatMap(g=>g.nodes).filter(n=>n.keys).map(n=>n.keys.radius.length)),[2]);
ok('page errors',errs,[]);console.log(bad?bad+' failed':'all good');await b.close();process.exit(bad?1:0)})();
