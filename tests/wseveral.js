// Several selected: renaming one renames them all, # = a number, Backspace resets each to its own original, one undo step (src/rename.js).
// node wseveral.js [timeline|markers|props|shapes|media|nodes]   no argument = all, one after the other
const run=require('./_rename.js');
const tools=({pg,sl,ok})=>{const E=c=>pg.evaluate(c=>__ng.ev(c),c),press=async(k,ms=400)=>{await pg.keyboard.press(k);await sl(ms)};
  const type=async t=>{const n=await pg.locator('.c-rename').count();if(n!==1)return ok('field opens for '+t,false,n);await pg.keyboard.type(t);await press('Enter')};
  const at=async loc=>{const b=await loc.boundingBox();return [b.x+Math.min(b.width/2,12),b.y+b.height/2]};
  const dbl=async loc=>{const [x,y]=await at(loc);await pg.mouse.move(x,y);await sl(60);await pg.mouse.click(x,y);await sl(90);await pg.mouse.click(x,y);await sl(300)};
  const over=async loc=>{const [x,y]=await at(loc);await pg.mouse.move(x,y);await sl(80)};
  const is=async(n,f,want)=>{const g=await f();ok(n,JSON.stringify(g)===JSON.stringify(want),g)};
  const row=t=>pg.locator('.menu .ml',{hasText:t}).first();
  const cmd=async q=>{await press('Control+Space',300);await pg.keyboard.type(q);await sl(400);await pg.locator('.search .si').first().click();await sl(400)};
  return {E,press,type,dbl,over,is,row,cmd}};
// three layers: name, start, track
const three=E=>E(`(()=>{for(const n of ['B','C'])layers.push(layerClone(layers[0]));['A','B','C'].forEach((n,i)=>{const L=layers[i];L.name=n;L.nameOwn=true;L.track=i;L.in=10+i*20;L.out=L.in+80});tlRender(true)})()`);
const parts={
timeline:async c=>{const {pg,ok,add,sl}=c,{E,press,type,dbl,over,is,row,cmd}=tools(c);await add(pg,'Overlay');await three(E);await sl(400);
  const names=()=>E('layers.map(L=>L.name)'),picked=()=>E('selSet.size'),pick=ix=>E(`selList([${ix}].map(i=>layers[i]));panelBuild();tlRender(true)`),name=i=>pg.locator(`#timelineHost [data-rn="layer:${ids[i]}"]`).first();const ids=await E('layers.map(L=>L.uid)');
  await pick('0,1,2');await sl(300);await dbl(name(1));ok('still selected while typing',await picked()===3,await picked());await type('Sky');await is('double-click names all',names,['Sky','Sky','Sky']);ok('selection kept',await picked()===3);
  await press('Control+z');await is('one undo',names,['A','B','C']);await press('Control+Shift+z');await is('one redo',names,['Sky','Sky','Sky']);
  await over(name(0));await press('F2',300);await type('Sky #');await is('F2 with #',names,['Sky 1','Sky 2','Sky 3']);await press('F2',300);await type('Shot ##');await is('##',names,['Shot 01','Shot 02','Shot 03']);
  await press('F2',300);await press('Enter');await is('untouched Enter',names,['Shot 01','Shot 02','Shot 03']);
  await press('F2',300);await pg.keyboard.type('Nope');await press('Escape');await is('Esc',names,['Shot 01','Shot 02','Shot 03']);
  await over(name(0));await press('Backspace');await is('Backspace, each its own',names,['Overlay','Overlay','Overlay']);await press('Control+z');await is('one undo of it',names,['Shot 01','Shot 02','Shot 03']);
  await pick('0,1');await sl(300);await dbl(name(2));await type('Solo');await is('a name not selected stands alone',names,['Shot 01','Shot 02','Solo']);
  await pick('0,1,2');await sl(300);const p=await pg.locator(`.tl-bar[data-uid="${ids[1]}"]`).boundingBox();await pg.mouse.click(p.x+p.width-30,p.y+8,{button:'right'});await sl(250);await row('Rename…').click();await sl(300);await type('Sea');await is('menu Rename',names,['Sea','Sea','Sea']);
  await pg.mouse.click(p.x+p.width-30,p.y+8,{button:'right'});await sl(250);await row('Number names').click();await sl(300);await is('menu Number names',names,['Sea 1','Sea 2','Sea 3']);
  await E(`layers[0].in=200;layers[0].out=280;tlRender(true)`);await sl(300);await over(name(1));await cmd('number names');await is('command, new order',names,['Sea 3','Sea 1','Sea 2']);
  await press('Control+z');await is('one undo of numbers',names,['Sea 1','Sea 2','Sea 3'])},
markers:async c=>{const {pg,add,sl,ok}=c,{E,press,type,dbl,over,is,row}=tools(c);await add(pg,'Overlay');
  await E(`(()=>{mkCommit(new Map([[comp,[10,40,70].map((f,i)=>({id:'m'+i,f,d:0,name:'abc'[i],color:null}))]]),'a');mkSel=new Set(comp.markers.map(m=>mkKey(comp,m)));mkDraw(true)})()`);await sl(300);
  const names=()=>E('comp.markers.map(m=>m.name)'),n=i=>pg.locator('.mk-lane .mk-n').nth(i);
  await dbl(n(1));await type('Beat #');await is('double-click',names,['Beat 1','Beat 2','Beat 3']);await press('Control+z');await is('one undo',names,['a','b','c']);
  await over(n(0));await press('F2',300);await type('Hit');await is('F2',names,['Hit','Hit','Hit']);ok('all still selected',await E('mkSel.size')===3);
  const b=await n(1).boundingBox();await pg.mouse.click(b.x+4,b.y+4,{button:'right'});await sl(250);await row('Number names').click();await sl(300);await is('menu Number names',names,['Hit 1','Hit 2','Hit 3']);
  await over(n(0));await press('Backspace');await is('Backspace clears all',names,['','','']);
  // the field stands beside its marker, with or without a name (Magnus 2026-12-23: it opened in the middle of the viewer)
  const by=async(n,sel='.mk-lane .mk')=>{const r=await pg.evaluate(s=>{const i=document.querySelector('.c-rename'),t=document.querySelector(s+'.sel .mk-t'),h=document.getElementById('timelineHost').getBoundingClientRect();if(!i||!t)return null;const a=i.getBoundingClientRect(),b=t.getBoundingClientRect();return {dx:a.left-b.right,dy:Math.abs(a.top+a.height/2-b.top-b.height/2),inside:a.left>=h.left&&a.right<=h.right+1&&a.top>=h.top-1&&a.bottom<=h.bottom+1}},sel);ok(n,r&&Math.abs(r.dx)<8&&r.dy<12&&r.inside,r);await press('Escape',250)};
  const tl=await pg.locator('#timelineHost').boundingBox(),rest=()=>pg.mouse.move(tl.x+tl.width-60,tl.y+tl.height-25),one=c=>E(`mkSel=new Set([${c}]);mkDraw(true)`),M='mkKey(comp,comp.markers[1])';
  await one(M);await rest();await press('F2',300);await by('unnamed, F2');
  const t=await pg.locator('.mk-lane .mk.sel .mk-t').boundingBox();await pg.mouse.click(t.x+4,t.y+3,{button:'right'});await sl(250);await row('Rename…').click();await sl(300);await by('unnamed, menu');
  await rest();await press('Control+Space',300);await pg.keyboard.type('rename marker');await sl(400);await pg.locator('.search .si').first().click();await sl(400);await by('unnamed, search');
  for(const [w,f] of [['left',900],['right',-2000]])for(const nm of ['','Beat']){await E(`comp.markers[1].name='${nm}';tl.fit=false;tl.f0=${f};tlRender(true)`);await sl(250);await rest();await press('F2',300);await by((nm?'named':'unnamed')+', scrolled out '+w)}
  await E(`(()=>{const L=layers[0];mkCommit(new Map([[L,[{id:'q',f:L.out-L.in-1,d:0,name:'',color:null}]]]),'a');mkSel=new Set([mkKey(L,L.markers[0])]);tl.y0=-2000;tlRender(true);mkDraw(true)})()`);await sl(300);await rest();await press('F2',300);await by('on a layer, last frame, scrolled out','.tl-bar .mk');
  await E(`tl.y0=500;tlRender(true);trackRename(0)`);await sl(300);const tr=await pg.evaluate(()=>{const i=document.querySelector('.c-rename'),n=document.querySelector('.tl-names').getBoundingClientRect(),r=i&&i.getBoundingClientRect();return !!r&&r.top>=n.top-1&&r.bottom<=n.bottom+1&&r.left>=n.left-1});ok('track name scrolled out',tr);await press('Escape');
  await E(`InlineName.open('layer',layers[0].uid,{within:'.gone'})`);await sl(300);ok('a layer name opens in a panel that shows it',await pg.evaluate(()=>{const i=document.querySelector('.c-rename');if(!i)return false;const r=i.getBoundingClientRect(),e=document.elementsFromPoint(r.left+6,r.top+6).find(x=>x!==i);return !!e.closest('#props,#timelineHost')}))},
props:async c=>{const {pg,add,sl,ok}=c,{E,press,type,dbl,over,is}=tools(c);await add(pg,'Overlay');
  await E(`(()=>{const L=layers[0];L.effects=L.effects.filter(e=>e.type==='transform');for(const t of ['gaussian_blur','curves','gradient_map'])L.effects.push(newInstance(t));selOnly(L);L.pick=L.effects.slice(-3).map(e=>e.uid);P.selected=L.pick[2];panelBuild();tlRender(true)})()`);await sl(500);
  const names=()=>E(`layers[0].effects.slice(-3).map(e=>InlineName.fxName?0:e.name||null)`),ids=await E('layers[0].effects.slice(-3).map(e=>e.uid)'),n=i=>pg.locator(`#props [data-rn="fx:${ids[i]}"]`).first();
  await dbl(n(0));await type('Look #');await is('effects',names,['Look 1','Look 2','Look 3']);await over(n(1));await press('Backspace');const t=await Promise.all([0,1,2].map(i=>n(i).textContent()));ok('Backspace = each type name',new Set(t).size===3&&!t.some(x=>/Look/.test(x)),t);
  await press('Control+z');await is('one undo',names,['Look 1','Look 2','Look 3'])},
shapes:async c=>{const {pg,ok,sl}=c,{E,press,type,dbl,over,is,row}=tools(c);const S=x=>`vcAddShape(sel,'rect',()=>({sh_x:${x},sh_y:300,sh_w:100,sh_h:100}));`;
  await E(`(()=>{compNew();lyNew('Vector');${S(200)}${S(400)}${S(600)}vcPick(sel,vcShapes(sel).map(e=>e.uid))})()`);await sl(500);const names=()=>E('vcShapes(layers[0]).map(e=>e.name)'),was=await names(),ids=await E('vcShapes(layers[0]).map(e=>e.uid)'),n=i=>pg.locator(`#props [data-rn="fx:${ids[i]}"]`).first();
  await dbl(n(1));await type('Box #');await is('shapes of a Vector layer',names,['Box 1','Box 2','Box 3']);await press('Control+z');await is('one undo',names,was);
  await n(0).click({button:'right'});await sl(250);await row('Rename…').click();await sl(300);await type('Bar');await is('menu Rename',names,['Bar','Bar','Bar']);
  // shapes of a mask: another list, the same rule
  await E(`(()=>{lyNew('Solid');ViewTools.set('rect')})()`);await sl(200);const v=await pg.locator('#viewerHost').boundingBox();
  for(const x of [.4,.55]){await pg.mouse.move(v.x+v.width*x,v.y+v.height*.45);await pg.mouse.down();await pg.mouse.move(v.x+v.width*(x+.05),v.y+v.height*.55,{steps:4});await pg.mouse.up();await sl(300)}
  await E('P.selected=sel.effects[0].uid;sel.pick=[P.selected];panelBuild();vcPick(mskActive(),vcShapes(mskActive()).map(e=>e.uid))');await sl(400);const m=pg.locator('#props [data-rn^="mskshape:"]');ok('two mask shapes',await m.count()===2,await m.count());
  await dbl(m.nth(0));await type('Cut #');await is('mask shapes',()=>m.allTextContents(),['Cut 1','Cut 2'])},
media:async c=>{const {pg,add,sl,ok}=c,{E,press,type,dbl,over,is,row,cmd}=tools(c);await add(pg,'Overlay');await pg.evaluate(()=>CreateShowEditor('media'));await sl(900);
  const lay=()=>E('layers[0].name'),l0=await lay(),all=()=>pg.evaluate(()=>CreateMedia.list().map(m=>m.name)),was=await all(),it=pg.locator('#mediaHost #content [data-rn^="media:"]');
  const rows=pg.locator('#mediaHost #content [data-id]');const click=async(l,m)=>{const b=await l.boundingBox();if(m)await pg.keyboard.down(m);await pg.mouse.click(b.x+b.width/2,b.y+b.height/2);if(m)await pg.keyboard.up(m);await sl(450)};
  console.log('INFO media '+was.join(', ')+' shown '+await it.count());
  const pickAll=async()=>{await click(it.first());for(let i=1;i<await it.count();i++)await click(it.nth(i),'Control')};await pickAll();const k=await pg.evaluate(()=>CreateMedia.selected().length);ok('several media',k>1,k);
  const got=async re=>(await all()).filter(n=>re.test(n)).length;
  await over(it.first());await press('F2',300);await type('Clip');ok('F2 names the media',await got(/^Clip$/)===k,await all());
  await press('Control+z');await is('one undo',all,was);
  await dbl(it.nth(1));await type('Clip #');ok('double-click with #',await got(/^Clip \d+$/)===k&&new Set(await all()).size===was.length,await all());ok('still selected',await pg.evaluate(()=>CreateMedia.selected().length)===k);
  await over(it.first());await press('Backspace');await is('Backspace, each its own',all,was);
  const b=await it.first().boundingBox();await pg.mouse.click(b.x+5,b.y+5,{button:'right'});await sl(300);await pg.locator('#mediaPop .c-menuitem',{hasText:'Number names'}).click();await sl(300);ok('menu Number names',(await all()).map(n=>+n.match(/ (\d+)$/)?.[1]).sort().join()==='1,2,3',await all());await press('Control+z');
  await over(it.first());await cmd('media: rename');await type('One');ok('command names all',await got(/^One$/)===k);await press('Control+z');
  await is('layer not renamed by F2 over media',lay,l0);
  // bins
  await pg.evaluate(()=>0);for(let i=0;i<2;i++){const f=await pg.locator('#mediaHost #side').boundingBox();await pg.mouse.click(f.x+f.width/2,f.y+f.height-20,{button:'right'});await sl(300);await pg.locator('#mediaPop .c-menuitem',{hasText:'New bin'}).first().click();await sl(400);await type('Bin'+'ab'[i])}
  const side=pg.locator('#mediaHost #side [data-rn^="bin:"]');const nb=await side.count();if(nb<2)return ok('two bins',false,nb);
  const bins=()=>side.allTextContents();await click(side.nth(0));await click(side.nth(1),'Control');await over(side.nth(0));await press('F2',300);await type('Bin #');const g=await bins();ok('bins',g.includes('Bin 1')&&g.includes('Bin 2'),g);
  await over(side.filter({hasText:'Bin 1'}));await press('Backspace');ok('bins back',(await bins()).every(n=>n==='New bin'),await bins())},
nodes:async c=>{const {pg,add,sl,ok}=c,{E,press,type,dbl,over,is,row}=tools(c);await add(pg,'Overlay');await E(`(()=>{const L=layers[0];selOnly(L);const g=ngNew(),e=newInstance('effect_nodes');e.values.graph=g.id;L.effects.push(e);P.selected=e.uid;panelBuild();ngShow();dirty=true})()`);await sl(1000);
  await E(`(()=>{const x=__ng.grp;for(let i=0;i<2;i++){let id;x.edit('t',g=>{const n=x.node(g,'gaussian_blur',300+i*300,300);id=n.id});x.pick(id);x.make();x.leave()}})()`);await sl(700);
  const v=await pg.locator('.ng-view').boundingBox();await pg.mouse.move(v.x+20,v.y+v.height-20);await press('f',80);await press('f',500);
  const names=()=>E('ngPicked(ngTarget().g).filter(n=>n.group).sort((a,b)=>a.x-b.x).map(n=>InlineName.find("graph",n.group).textContent)'),pick=()=>E('ngSel=new Set(ngTarget().g.nodes.filter(n=>n.group).map(n=>n.id));ngDraw(true)');await pick();await sl(300);
  const n=i=>pg.locator('.ng-node .ng-nm [data-rn^="graph:"]').nth(i),a=await names();ok('two groups selected',a.length===2,a);
  await dbl(n(0));await type('Fx #');await is('groups',names,['Fx 1','Fx 2']);await over(n(1));await press('Backspace');await is('Backspace',names,a);await press('Control+z');await is('one undo',names,['Fx 1','Fx 2'])}
};
(async()=>{const w=process.argv[2];for(const k of w?[w]:Object.keys(parts))await run(k,parts[k])})();
