// Layer groups (Magnus 2026-12-22): N over the timeline = the panel, click a group = its layers in solo (src/layergroups.js)
const {chromium}=require('playwright');const sl=ms=>new Promise(r=>setTimeout(r,ms));
(async()=>{const b=await chromium.launch({args:['--use-angle=swiftshader','--enable-unsafe-swiftshader']});const pg=await b.newPage({viewport:{width:1600,height:950}});
const errs=[];pg.on('pageerror',e=>errs.push(e.message));let bad=0;const ok=(m,c,x)=>{if(!c){bad++;process.exitCode=1}console.log((c?'PASS ':'FAIL ')+m+(c?'':'  '+JSON.stringify(x)))};
await pg.goto('http://localhost:8766/test.html',{waitUntil:'networkidle'});await sl(1500);
const ev=s=>pg.evaluate(s=>__ng.ev(s),s);
const st=()=>ev(`({solo:tlSolo&&[...tlSolo].map(L=>L.name).sort().join(),on:[...tgOn].join(),g:tgList().map(g=>g.name+':'+tgLayers(g).map(L=>L.name).join('+')),sel:[...selSet].map(L=>L.name).join(),n:layers.length,open:tgOpen,f0:tl.f0,z:tl.z,W:tlW(),clean,steps:AppHistory.done.length})`);
const grp=n=>pg.locator('.tg-grp',{hasText:n}),lay=n=>pg.locator('.tg-layers .tg-row',{hasText:new RegExp('^'+n+'$')}),bar=n=>pg.locator('.tl-bar',{hasText:n});
const tl=await pg.locator('#timelineHost').boundingBox(),overTl=()=>pg.mouse.move(tl.x+600,tl.y+tl.height-12);
await overTl();await pg.keyboard.press('n');await sl(150);let s=await st();ok('no comp: N does nothing',!s.open,s);
await ev(`(()=>{compNew();for(const n of ['A','B','C','D','E']){selOnly(null);lyNew('Solid');sel.name=n;sel.nameOwn=true}selList([]);sel=null;panelBuild();setT(15);tlFit()})()`);await sl(400);
const w0=(await st()).W;await pg.keyboard.press('n');await sl(200);s=await st();ok('N opens the panel, the tracks give room',s.open&&s.W<w0-150&&!s.clean,s);
await pg.keyboard.press('n');await sl(200);s=await st();ok('N closes it',!s.open&&s.W===w0,s);await pg.keyboard.press('n');await sl(200);
ok('+ is grey with nothing selected',await pg.locator('.tg-new').isDisabled());
// make groups: from the timeline, and from the list
await bar('A').click({position:{x:150,y:8}});await bar('B').click({position:{x:150,y:8},modifiers:['Control']});await sl(150);
const k0=(await st()).steps;await pg.locator('.tg-new').click();await sl(200);s=await st();ok('group from the timeline selection, one step',s.g[0]==='Group 1:A+B'&&s.steps===k0+1,s);
await lay('E').click();await lay('C').click({modifiers:['Shift']});await sl(150);s=await st();ok('Shift picks a range in the list',s.sel.split(',').length===3,s);
await lay('D').click({modifiers:['Control']});await pg.locator('.tg-new').click();await sl(200);s=await st();ok('second group, lowest free name',s.g[1]==='Group 2:C+E',s);
const v0=await st();
// solo
await grp('Group 1').click();await sl(300);s=await st();ok('click = exactly its layers in solo',s.solo==='A,B',s);ok('hidden layers are not left selected',s.sel==='',s);
await grp('Group 2').click();await sl(300);s=await st();ok('another group takes over',s.solo==='C,E',s);
await grp('Group 1').click({modifiers:['Control']});await sl(300);s=await st();ok('Ctrl+click adds a group',s.solo==='A,B,C,E'&&s.on==='tg2,tg1',s);
await grp('Group 1').click();await sl(300);await grp('Group 1').click();await sl(300);s=await st();ok('click again = off, the view as before',!s.solo&&!s.on&&s.f0===v0.f0&&s.z===v0.z,s);
ok('solo is no undo step',s.steps===v0.steps,s);
await grp('Group 1').click();await sl(250);await pg.keyboard.press('NumpadDivide');await sl(250);s=await st();ok('Num / ends it and the mark follows',!s.solo&&!s.on,s);
// + on a greyed layer
await grp('Group 1').click();await sl(250);await lay('D').hover();ok('only greyed layers have a +',await pg.locator('.tg-layers .tg-x').count()===3);
await lay('D').locator('.tg-x').click();await sl(250);s=await st();ok('+ puts it in the group in solo, at once',s.solo==='A,B,D'&&s.g[0]==='Group 1:A+B+D'&&s.on==='tg1'&&s.sel==='',s);
await pg.keyboard.press('Control+z');await sl(250);s=await st();ok('undo takes it out again, solo follows',s.g[0]==='Group 1:A+B'&&s.solo==='A,B'&&s.on==='tg1',s);await grp('Group 1').click();await sl(200);
// rename, drag in, undo, sort
await grp('Group 1').locator('.tg-nm span').dblclick();await sl(250);await pg.keyboard.type('Back');await pg.keyboard.press('Enter');await sl(200);s=await st();ok('double-click renames and changes no solo',s.g[0]==='Back:A+B'&&!s.solo,s);
await lay('D').click();const p=await lay('D').boundingBox(),q=await grp('Back').boundingBox();await pg.mouse.move(p.x+40,p.y+10);await pg.mouse.down();await pg.mouse.move(p.x+40,p.y-10,{steps:3});await pg.mouse.move(q.x+60,q.y+10,{steps:5});await pg.mouse.up();await sl(200);s=await st();ok('drag a layer onto a group',s.g[0]==='Back:A+B+D',s);
await pg.keyboard.press('Control+z');await sl(250);s=await st();ok('undo, the selection stays',s.g[0]==='Back:A+B'&&s.sel==='D',s);
{const a=await grp('Group 2').boundingBox(),c=await grp('Back').boundingBox();await pg.mouse.move(a.x+70,a.y+10);await pg.mouse.down();await pg.mouse.move(a.x+70,a.y-8,{steps:3});await pg.mouse.move(c.x+70,c.y+2,{steps:6});await sl(200);await pg.mouse.up();await sl(400);s=await st();ok('drag sorts the groups, no solo',s.g[0].startsWith('Group 2')&&!s.solo,s)}
// menu, keys
await grp('Back').click({button:'right'});await sl(150);ok('menu rows are commands, grey when they do nothing',await pg.locator('.mi:disabled',{hasText:'Remove selected layers'}).count()===1&&await pg.locator('.mi:not(:disabled)',{hasText:'Add selected layers'}).count()===1);
await pg.locator('.mi',{hasText:'Add selected layers'}).click();await sl(200);s=await st();ok('add from the menu',s.g[1]==='Back:A+B+D',s);
await grp('Back').hover();await pg.keyboard.press('F2');await sl(200);ok('F2 renames the group',await pg.locator('.c-rename').inputValue()==='Back');await pg.keyboard.press('Escape');
await pg.keyboard.press('x');await sl(250);s=await st();ok('X over the groups deletes the group, never layers',s.g.length===1&&s.n===5,s);
await lay('D').hover();await pg.keyboard.press('x');await sl(250);s=await st();ok('X over the list deletes the selected layer',s.n===4,s);
await bar('A').click({button:'right',position:{x:150,y:8}});await sl(150);ok('New layer group in the clip menu',await pg.locator('.mi',{hasText:'New layer group'}).count()===1);await pg.mouse.click(tl.x+4,tl.y+tl.height-4);
// comps, viewer key, saving
await ev('compNew()');await sl(300);s=await st();ok('a new comp has no groups',!s.g.length&&s.n===0,s);await ev('compSwitch(0)');await sl(300);s=await st();ok('and the first keeps its own',s.g[0]==='Group 2:C+E',s);
await pg.mouse.move(600,300);await pg.keyboard.press('n');await sl(200);s=await st();ok('N over the viewer is still Clean view',s.open&&s.clean,s);await pg.keyboard.press('n');
await sl(1300);await pg.reload({waitUntil:'networkidle'});await sl(1500);s=await st();ok('groups and the open panel are kept',s.g[0]==='Group 2:C+E'&&s.open,s);
ok('no page errors',!errs.length,errs);console.log(bad?bad+' failed':'all ok');await b.close()})();
