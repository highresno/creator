// Names on group nodes in Effect Nodes: double-click = rename in place for every use, hover + Backspace = original (src/rename.js).
const run=require('./_rename.js');
run('groups',async({pg,sl,add,ok,ren,back})=>{await add(pg,'Overlay');const b=await pg.locator('.tl-bar').boundingBox();await pg.mouse.click(b.x+b.width-60,b.y+8);await sl(400);
  const cmd=async(q,x=600,y=300)=>{await pg.mouse.move(x,y);await pg.keyboard.press('Control+Space');await sl(300);await pg.keyboard.type(q);await sl(400);await pg.locator('.search .si').first().click();await sl(600)};
  await cmd('effect nodes');await pg.evaluate(()=>CreateShowEditor('nodes'));await sl(900);
  // Input -> blur (radius from the graph's own input) -> Output, grouped with the app's own command; then a second use of it
  await pg.evaluate(()=>{const x=__ng.grp;x.edit('t',g=>{const a=g.nodes.find(n=>n.type==='in'),o=g.nodes.find(n=>n.type==='out'),n=x.node(g,'gaussian_blur',320,0);n.inp.in=a.id;o.inp.in=n.id;o.x=700;x.pick(n.id)});x.make();x.leave();x.edit('t',g=>{const n=g.nodes.find(q=>q.group),c=x.by(n.group);x.use(g,c,320,420)})});
  const has=await pg.evaluate(()=>__ng.t().g.nodes.filter(n=>n.group).length);ok('two uses of one group',has===2,has);if(has!==2)return;
  const v=await pg.locator('.ng-view').boundingBox();const fit=async()=>{await pg.mouse.move(v.x+20,v.y+v.height-20);await pg.keyboard.press('f');await pg.keyboard.press('f');await sl(500)};await fit();
  const node=pg.locator('.ng-node').filter({has:pg.locator('.ng-nm [data-rn^="graph:"]')}),N=i=>node.nth(i).locator('.ng-nm [data-rn]'),names=()=>node.locator('.ng-nm').allTextContents(),g0=await N(0).textContent();
  await ren('group name',N(0),'Softener',{shot:'group'});ok('both uses follow',(await names()).join()==='Softener,Softener',await names());
  await pg.mouse.move(v.x+20,v.y+v.height-20);await pg.keyboard.press('Control+z');await sl(400);ok('undo from the parent graph',(await names()).join()===[g0,g0].join(),await names());
  ok('undo took only the name',await pg.evaluate(()=>__ng.t().g.nodes.filter(n=>n.group).length)===2);
  await pg.keyboard.press('Control+Shift+z');await sl(400);ok('redo',(await names())[0]==='Softener',await names());
  await back('group',N(1),g0);ok('both back',(await names()).join()===[g0,g0].join(),await names());
  const hb=await node.nth(0).locator('.ng-nm').boundingBox();await pg.mouse.dblclick(hb.x+hb.width-4,hb.y+hb.height/2,{delay:30});await sl(300);ok('rest of the header does not rename',await pg.locator('.c-rename').count()===0);
  await ren('group output',node.nth(0).locator('[data-rn^="output:"]'),'Result');ok('output on both',(await pg.locator('.ng-node [data-rn^="output:"]').allTextContents()).join()==='Result,Result');await back('group output',node.nth(1).locator('[data-rn^="output:"]'),'Image 1');
  const im=node.nth(0).locator('.ng-in:not(.ng-io) [data-rn^="input:"]');await ren('image input',im,'Plate');await back('image input',im,'Image');
  // inside the group: its values become inputs
  await node.nth(0).locator('.ng-nm').click();await pg.keyboard.press('Tab');await sl(700);
  await ren('group name in the head',pg.locator('.ng-head [data-rn^="graph:"]'),'Inner');await ren('output inside the group',pg.locator('.ng-node [data-rn^="output:"]'),'Out A');
  await pg.locator('.ng-p .plabel').first().click({button:'right'});await sl(200);await pg.locator('.menu .ml',{hasText:'Expose'}).click();await sl(500);
  await ren('input in the details',pg.locator('.ng-details .ng-sh [data-rn]'),'First');
  await pg.mouse.move(v.x+20,v.y+v.height-20);await pg.keyboard.press('Tab');await sl(700);await fit();ok('names seen outside',(await names())[0]==='Inner'&&await node.nth(0).locator('[data-rn^="output:"]').textContent()==='Out A',await names());
  const val=node.nth(0).locator('.plabel [data-rn^="input:"]').first();await ren('value input on the group',val,'Softness');ok('value input on both',(await node.locator('.plabel [data-rn^="input:"]').allTextContents()).filter(t=>t==='Softness').length===2);
  // a linked value (as in Magnus's screenshot) can be renamed too, but not dragged
  await pg.evaluate(()=>{const x=__ng.grp;x.edit('link',g=>{const n=g.nodes.find(q=>q.group),c=x.by(n.group),i=c.inputs.find(q=>q.type!=='layer');const m=x.node(g,'math',0,300);n.vin[i.pid]=m.id})});await sl(400);await fit();
  const lk=node.nth(0).locator('.ng-lock .plabel [data-rn]');await ren('linked value',lk,'Amount X');await back('linked value',lk,'Radius');
  await node.nth(0).locator('.ng-nm').click({button:'right'});await sl(200);await pg.locator('.menu .ml',{hasText:'Rename'}).click();await sl(300);ok('menu Rename',await pg.locator('.c-rename').count()===1);await pg.keyboard.type('Menu name');await pg.keyboard.press('Enter');await sl(300);ok('menu renamed',(await names())[1]==='Menu name',await names());
  await node.nth(0).locator('.ng-nm').click();await cmd('rename group',v.x+30,v.y+v.height-30);ok('command Rename group',await pg.locator('.c-rename').count()===1);await pg.keyboard.press('Escape');
  await node.nth(0).locator('.ngusers').click();await sl(400);ok('user count still makes it single user',new Set(await names()).size===2,await names())});
