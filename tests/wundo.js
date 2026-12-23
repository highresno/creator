// ONE undo history (src/history.js): things done in different panels, comps and graphs come back in the order they were done,
// wherever the pointer is. Usage: node wundo.js [mix|comps|nodes|text|media] (none = all)
const {chromium}=require('playwright');const sl=ms=>new Promise(r=>setTimeout(r,ms));const add=require('./_media.js');
const T={};
async function start(tag){const b=await chromium.launch({args:['--use-angle=swiftshader','--enable-unsafe-swiftshader']});const pg=await b.newPage({viewport:{width:1600,height:1000}});pg.setDefaultTimeout(3000);const errs=[];pg.on('pageerror',e=>errs.push(e.message));
  await pg.goto('http://localhost:8766/test.html');await sl(1500);
  const ok=(n,c,x)=>{if(!c)process.exitCode=1;console.log((c?'PASS ':'FAIL ')+tag+' '+n+(c?'':'  '+JSON.stringify(x)))};
  const st=()=>pg.evaluate(()=>__h.state()),labels=()=>pg.evaluate(()=>AppHistory.done.map(u=>u.label));
  const box=async s=>pg.locator(s).first().boundingBox();
  const over=async s=>{const r=await box(s);await pg.mouse.move(r.x+r.width*.6,r.y+r.height-12)};
  const cmd=async(q,s='#viewerHost')=>{await over(s);await pg.keyboard.press('Control+Space');await sl(250);await pg.keyboard.type(q);await sl(300);await pg.keyboard.press('Enter');await sl(500)};
  const diff=(a,b)=>{let i=0;while(i<a.length&&a[i]===b[i])i++;return [a.slice(Math.max(0,i-60),i+40),b.slice(Math.max(0,i-60),i+40)]};
  // do each act, then undo all and redo all with the pointer over panels that have nothing to do with the step
  const walk=async(acts,panels)=>{const S=[await st()];for(const [n,f] of acts){const k=(await labels()).length;await f();await sl(350);const l=await labels();ok(n+' = one step',l.length===k+1,l.slice(k));S.push(await st());ok(n+' changed something',S.at(-1)!==S.at(-2))}
    const all=await labels();for(let i=acts.length-1;i>=0;i--){await over(panels[i%panels.length]);await pg.keyboard.press('Control+z');await sl(300);const s=await st();ok('undo '+acts[i][0]+' over '+panels[i%panels.length],s===S[i],diff(S[i],s))}
    for(let i=0;i<acts.length;i++){await over(panels[(i+1)%panels.length]);await pg.keyboard.press('Control+Shift+z');await sl(300);const s=await st();ok('redo '+acts[i][0],s===S[i+1],diff(S[i+1],s))}
    ok('same steps after',JSON.stringify(await labels())===JSON.stringify(all))};
  const end=async()=>{ok('no page errors',!errs.length,errs.slice(0,3));await b.close()};
  const bar=async(i=0)=>pg.locator('.tl-bar').nth(i).boundingBox();
  const blurGraph=()=>pg.evaluate(()=>__ng.grp.edit('build',g=>{const a=g.nodes.find(n=>n.type==='in'),o=g.nodes.find(n=>n.type==='out'),n=__ng.grp.node(g,'gaussian_blur',320,0);n.inp.in=a.id;o.inp.in=n.id;o.x=700;__ng.grp.pick(n.id)}));
  const drag=async(x,y,dx,dy)=>{await pg.mouse.move(x,y);await pg.mouse.down();await pg.mouse.move(x+dx/2,y+dy/2,{steps:4});await pg.mouse.move(x+dx,y+dy,{steps:4});await pg.mouse.up()};
  const edge=()=>pg.evaluate(()=>{const L=__d.layers[0];return __d.toScr(L.w,L.h/2)});
  return {b,pg,edge,ok,st,labels,box,over,cmd,walk,end,bar,blurGraph,drag,diff}}

T.mix=async()=>{const t=await start('mix'),{pg}=t;await add(pg,'Overlay');await t.cmd('effect nodes');await pg.evaluate(()=>{CreateShowEditor('nodes')});await sl(500);await t.blurGraph();await pg.evaluate(()=>__d.setT(__d.layers[0].in+5));await sl(300);
  const V='#viewerHost',N='#nodesHost',P='#propsHost';
  await t.walk([
    ['viewer: scale by the edge',async()=>{const g=await t.edge();await t.drag(g[0],g[1],-60,0)}],
    ['nodes: mute',async()=>{await t.over(N);await pg.keyboard.press('m')}],
    ['properties: opacity',async()=>{const L=await pg.evaluate(()=>{__d.commit(__d.layers[0],{op:.4})})}],
    ['nodes: rename',async()=>{await pg.evaluate(()=>InlineName.open('graph',__ng.t().g.id,{within:'.ng-head'}));await pg.keyboard.type('My look');await pg.keyboard.press('Enter')}],
    ['timeline: track off',async()=>{await pg.evaluate(()=>__h.trk(0,'hidden'))}],
    ['nodes: delete node',async()=>{await t.over(N);await pg.keyboard.press('x')}],
    ['viewer: rotate',async()=>{await t.over(V);await pg.keyboard.press('r');await pg.keyboard.type('30');await pg.keyboard.press('Enter')}],
  ],[P,V,N]);
  // a new edit in one panel ends redo everywhere
  await pg.keyboard.press('Control+z');await sl(200);await pg.evaluate(()=>__d.commit(__d.layers[0],{op:.9}));const s=await t.st();await t.over(N);await pg.keyboard.press('Control+Shift+z');await sl(200);t.ok('no old redo after a new edit',await t.st()===s);
  // in the middle of a drag Ctrl+Z does nothing
  const r=await t.box(V),n=(await t.labels()).length;const g=await t.edge();await pg.mouse.move(g[0],g[1]);await pg.mouse.down();await pg.mouse.move(g[0]-70,g[1],{steps:3});await pg.keyboard.press('Control+z');await pg.mouse.up();await sl(300);t.ok('Ctrl+Z during a drag is ignored',(await t.labels()).length===n+1);
  // right-click cancel leaves no step; view changes neither
  const n2=(await t.labels()).length;await pg.keyboard.press('g');await pg.mouse.move(r.x+r.width/2+90,r.y+r.height/2,{steps:3});await pg.mouse.click(r.x+r.width/2+90,r.y+r.height/2,{button:'right'});await sl(300);await pg.mouse.wheel(0,-300);await pg.keyboard.press('f');await sl(300);t.ok('cancel, zoom and frame are no steps',(await t.labels()).length===n2);
  await t.end()};

T.comps=async()=>{const t=await start('comps'),{pg}=t;const cur=()=>pg.evaluate(()=>__h.cur());const s0=await t.st();await add(pg,'Overlay');const c1=await cur();const s1=await t.st();
  await pg.evaluate(()=>__d.commit(__d.layers[0],{op:.5}));const s2=await t.st();
  await t.cmd('new comp');const c2=await cur(),s3=await t.st();t.ok('second comp open',c2!==c1);
  await add(pg,'Overlay');await pg.evaluate(()=>__d.commit(__d.layers[0],{op:.2}));const s4=await t.st();
  await pg.evaluate(()=>__h.cmds().find(c=>c.id==='comp.switch').run());await pg.locator('.menu .ml').first().click();await sl(400);t.ok('switched back',await cur()===c1);t.ok('switching is no step',(await t.labels()).length===5&&(await t.labels())[0]==='add media',await t.labels());
  await pg.evaluate(()=>__d.commit(__d.layers[0],{op:.7}));const s5=await t.st();const z=async()=>{await pg.keyboard.press('Control+z');await sl(400)},y=async()=>{await pg.keyboard.press('Control+Shift+z');await sl(400)};
  await z();t.ok('undo in comp 1',await t.st()===s4&&await cur()===c1);
  await z();t.ok('next undo opens comp 2',await cur()===c2);await z();t.ok('comp 2 empty again',await t.st()===s3,t.diff(s3,await t.st()));
  await z();t.ok('undo New comp: comp 1 shown',await t.st()===s2&&await cur()===c1&&await pg.evaluate(()=>__h.comps())===1,t.diff(s2,await t.st()));
  await z();t.ok('undo opacity',await t.st()===s1);await z();t.ok('back to an empty project',await t.st()===s0&&await pg.evaluate(()=>document.body.classList.contains('nocomp')),t.diff(s0,await t.st()));
  for(let i=0;i<6;i++)await y();t.ok('redo everything',await t.st()===s5&&await cur()===c1,t.diff(s5,await t.st()));
  // a desktop file in an empty project
  await t.end()};

T.nodes=async()=>{const t=await start('nodes'),{pg}=t;await add(pg,'Overlay');const s0=await t.st();const shown=()=>pg.evaluate(()=>__ng.t()?.g.id);
  await t.cmd('effect nodes');t.ok('adding Nodes with its new graph = one step',(await t.labels()).length===2,await t.labels());await pg.keyboard.press('Control+z');await sl(300);t.ok('undo takes effect and graph',await t.st()===s0,t.diff(s0,await t.st()));await pg.keyboard.press('Control+Shift+z');await sl(300);
  await pg.evaluate(()=>{CreateShowEditor('nodes')});await sl(500);await t.blurGraph();const s1=await t.st(),root=await shown();
  await t.over('#nodesHost');await pg.keyboard.press('Control+g');await sl(400);const inner=await shown();t.ok('group made and entered',inner!==root);const s2=await t.st();
  await pg.evaluate(()=>__ng.grp.edit('inside',g=>{g.nodes.find(n=>n.type==='gaussian_blur').values.radius=77}));const s3=await t.st();
  await pg.keyboard.press('Tab');await sl(400);t.ok('left the group',await shown()===root);
  await pg.evaluate(()=>{const g=__ng.t().g,n=g.nodes.find(n=>n.group);InlineName.open('graph',n.group,{within:'.ng-node'})});await pg.keyboard.type('Softener');await pg.keyboard.press('Enter');await sl(300);
  await pg.mouse.move(600,200);await pg.keyboard.press('Control+z');await sl(300);t.ok('undo only the group name',await t.st()===s3&&await shown()===root,t.diff(s3,await t.st()));
  await pg.keyboard.press('Control+z');await sl(300);t.ok('undo inside the group opens it',await t.st()===s2&&await shown()===inner,[await shown(),inner]);
  await pg.keyboard.press('Control+z');await sl(300);t.ok('undo Group: the graph as before',await t.st()===s1&&await shown()===root,t.diff(s1,await t.st()));
  for(let i=0;i<3;i++){await pg.keyboard.press('Control+Shift+z');await sl(300)}t.ok('redo all',await pg.evaluate(()=>__ng.all().some(g=>g.name==='Softener'&&g.nodes.some(n=>n.values.radius===77))));
  // deleting a graph that is in use comes back with the effect, also from another comp
  pg.on('dialog',d=>d.accept());const s4=await t.st();await t.cmd('new comp');await pg.evaluate(()=>{window.confirm=()=>true});
  const n=(await t.labels()).length;await pg.evaluate(()=>__h.delGraph());await sl(300);t.ok('delete a used graph = one step',(await t.labels()).length===n+1,await t.labels());
  await pg.keyboard.press('Control+z');await pg.keyboard.press('Control+z');await sl(400);t.ok('graph and effect are back',await t.st()===s4&&await shown()===root,t.diff(s4,await t.st()));
  // a new empty group placed from Shift+A = one step, and the group itself goes with it
  const s5=await t.st(),n5=(await t.labels()).length,c5=await pg.evaluate(()=>__ng.all().length);await t.over('#nodesHost');await pg.keyboard.press('Shift+A');await pg.keyboard.type('new group');await sl(250);await pg.keyboard.press('Enter');await sl(300);const nb=await t.box('#nodesHost');await pg.mouse.move(nb.x+nb.width*.5,nb.y+nb.height*.8,{steps:3});await pg.mouse.down();await pg.mouse.up();await sl(400);
  const s6=await t.st();t.ok('new empty group = one step',(await t.labels()).length===n5+1&&await pg.evaluate(()=>__ng.all().length)===c5+1,(await t.labels()).slice(n5));
  await pg.keyboard.press('Control+z');await sl(300);t.ok('undo takes the empty group out',await t.st()===s5,t.diff(s5,await t.st()));await pg.keyboard.press('Control+Shift+z');await sl(300);t.ok('redo brings it back',await t.st()===s6,t.diff(s6,await t.st()));
  await t.end()};

T.text=async()=>{const t=await start('text'),{pg}=t;await add(pg,'Overlay');await t.over('#viewerHost');const s0=await t.st(),n0=(await t.labels()).length;
  await t.cmd('new text');await pg.keyboard.press('Escape');await sl(400);t.ok('empty text leaves no step',(await t.labels()).length===n0&&await t.st()===s0,[await t.labels(),t.diff(s0,await t.st())]);
  await t.cmd('new text');await pg.keyboard.type('Hello');await sl(900);await pg.keyboard.type(' you');await sl(100);await pg.keyboard.press('Control+z');await sl(300);
  const txt=()=>pg.evaluate(()=>__d.layers.find(L=>L.kind==='Text')?.effects[0].values.text);t.ok('typing undoes the text',await txt()==='Hello',await txt());await pg.keyboard.press('Escape');await sl(300);
  await pg.evaluate(()=>__d.commit(__d.layers[0],{op:.3}));await t.over('#propsHost');await pg.keyboard.press('Control+z');await sl(300);t.ok('then the other layer first',await txt()==='Hello');
  // a name field undoes its own letters
  const n=(await t.labels()).length;await pg.keyboard.press('F2');await sl(200);await pg.keyboard.type('abc');await pg.keyboard.press('Control+z');await sl(200);t.ok('Ctrl+Z in a name field stays in the field',(await t.labels()).length===n&&await pg.locator('.c-rename').count()===1);await pg.keyboard.press('Escape');
  // an open colour is stored, then undone
  await t.cmd('solid');const s1=await t.st();await pg.locator('#props .thumb').click();await sl(300);const sv=await pg.locator('.c-picker').first().boundingBox();await t.drag(sv.x+40,sv.y+70,60,20);await sl(200);const mid=await t.st();await pg.keyboard.press('Control+z');await sl(300);t.ok('Ctrl+Z with the colour picker open takes the colour back',mid!==s1&&await t.st()===s1,t.diff(s1,await t.st()));
  await t.end()};

T.media=async()=>{const t=await start('media'),{pg}=t;await add(pg,'Overlay');
  await pg.evaluate(()=>CreateShowEditor('media'));await sl(600);const M='#mediaHost',V='#viewerHost',P='#propsHost',names=()=>pg.evaluate(()=>CreateMedia.list().map(m=>m.name));
  const item=n=>pg.locator('#mediaHost [data-id]',{hasText:n}).first();
  await t.walk([
    ['properties: opacity',()=>pg.evaluate(()=>__d.commit(__d.layers[0],{op:.4}))],
    ['media: rename',async()=>{await pg.evaluate(()=>{const id=CreateMedia.list().find(m=>m.name==='Overlay').id;InlineName.open('media',id)});await pg.keyboard.type('Plate');await pg.keyboard.press('Enter')}],
    ['viewer: rotate',async()=>{await t.over(V);await pg.keyboard.press('r');await pg.keyboard.type('30');await pg.keyboard.press('Enter')}],
    ['media: favourite',async()=>{await item('Test video').click({button:'right'});await sl(200);await pg.locator('#mediaPop .c-menuitem',{hasText:'favourites'}).click()}],
    ['comp renamed',async()=>{await pg.evaluate(()=>InlineName.open('comp',document.querySelector('.ctab.cur [data-rn^="comp:"]').dataset.rn.slice(5),{within:'.vh-comp'}));await pg.keyboard.type('Intro');await pg.keyboard.press('Enter')}],
    ['media: remove the comp',async()=>{await item('Intro').click();await pg.keyboard.press('x')}],
  ],[V,M,'.vh-comp']);
  await pg.keyboard.press('Control+z');await sl(300);t.ok('comp is back with its layer',await pg.evaluate(()=>__d.layers.length===1&&__h.comps()===1));t.ok('comp and media share the name',(await names()).includes('Intro'),await names());
  // search letters are not undone: Ctrl+Z in the search field takes back the last edit
  const n=(await t.labels()).length;const q=pg.locator('#mediaHead #q, #mediaHost #q').first();await q.click();await pg.keyboard.type('pla');await pg.keyboard.press('Control+z');await sl(300);t.ok('Ctrl+Z in media search = last edit',(await t.labels()).length===n-1&&await q.inputValue()==='pla',[await t.labels(),await q.inputValue()]);
  await t.end()};

(async()=>{const w=process.argv[2];for(const k of w?[w]:Object.keys(T))try{await T[k]()}catch(e){process.exitCode=1;console.log('FAIL '+k+' crash '+e.message.slice(0,400))}process.exit()})();
