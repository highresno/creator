// Effect Nodes: a whole Effect Nodes used as a group, insert into / separate from a group, the library across projects.
// Needs dist/ on 8766 (see README). Usage: node wnodegroupedit.js [edit|nested|library] (none = all)
const {chromium}=require('playwright');const sl=ms=>new Promise(r=>setTimeout(r,ms));
const part=process.argv[2],on=n=>!part||part===n;
(async()=>{
const b=await chromium.launch({args:['--use-angle=swiftshader','--enable-unsafe-swiftshader']});
const pg=await b.newPage({viewport:{width:1600,height:1400}});pg.setDefaultTimeout(5000);const errs=[];let bad=0;
pg.on('pageerror',e=>errs.push(e.message));
const E=(f,...a)=>pg.evaluate(s=>__ng.ev(s),'('+f+')('+a.map(x=>JSON.stringify(x)).join()+')');
const ok=(name,got,want)=>{const g=JSON.stringify(got),w=JSON.stringify(want);if(g!==w)bad++;console.log(g===w?'ok  ':'FAIL',name,g===w?'':g+' wanted '+w)};
await pg.goto('http://localhost:8766/test.html',{waitUntil:'networkidle'});await E(()=>localStorage.clear());await pg.reload({waitUntil:'networkidle'});await sl(1200);
await require('./_media.js')(pg,'Overlay');await sl(500);await E(()=>{selList([layers[0]]);panelBuild()});
const add=async q=>{await pg.mouse.move(600,300);await pg.keyboard.press('Control+Space');await sl(300);await pg.keyboard.type(q);await sl(250);await pg.keyboard.press('Enter');await sl(400)};
await add('effect nodes');await add('show effect nodes');await sl(400);
// what a graph does, read back from its output: "in>blur 5>blur 9"
const does=id=>E(id=>{const g=ngExpanded(id?ngById(id):NG[0]),up=r=>{const n=r&&ngRefNode(g,r);return !n?'-':n.type==='in'?'in':up(n.inp.in)+'>'+(n.type==='out'?'':n.type.slice(0,1)+(ngVal(null,n,'radius',g)??''))};return up(g.nodes.find(n=>n.type==='out').id)},id);
const chain=vals=>E(vals=>ngEdit('build',g=>{const i=g.nodes.find(n=>n.type==='in'),o=g.nodes.find(n=>n.type==='out');g.nodes=[i,o];let last=i.id;vals.forEach((v,k)=>{const a=ngNewNode(g,'gaussian_blur',250+k*250,0);a.values.radius=v;a.inp.in=last;last=a.id});o.inp.in=last;o.x=300+vals.length*250;o.y=0;i.x=0;i.y=0}),vals);
const pick=(...vals)=>E(vals=>{const g=ngTarget().g;ngSel=new Set(g.nodes.filter(n=>vals.includes(n.group?'g':n.values.radius)).map(n=>n.id));ngDraw(true);return ngSel.size},vals);
const run=id=>E(id=>COMMANDS.find(c=>c.id===id).run(),id).then(()=>sl(200));
const shape=()=>E(()=>{const g=NG.find(g=>g.outputs);return [g.nodes.filter(n=>n.type==='gaussian_blur').length,g.inputs.length,g.outputs.length]});
if(on('edit')){
await chain([1,2,3,4]);const all=await does();ok('start',all,'in>g1>g2>g3>g4>');
await pick(2,3);await E(()=>{ngMakeGroup();ngLeave()});ok('grouped',[await does(),await shape()],[all,[2,1,1]]);
// insert the one after, then the one before
await pick('g',4);await run('nodes.insert_group');ok('insert the next node',[await does(),await shape()],[all,[3,1,1]]);
await pg.keyboard.press('Control+z');await sl(250);ok('undo',[await does(),await shape()],[all,[2,1,1]]);await pg.keyboard.press('Control+Shift+z');await sl(250);
await pick('g',1);await run('nodes.insert_group');ok('insert the node before',[await does(),await shape()],[all,[4,1,1]]);
await E(()=>ngFrame());await sl(200);await pg.screenshot({path:'/tmp/g1.png'});
// separate: last, first, and one in the middle is refused
await E(()=>ngEnter(ngTarget().g.nodes.find(n=>n.group)));await sl(150);
await pick(2);await run('nodes.separate');ok('a node between others stays',(await shape())[0],4);
await pick(4);await run('nodes.separate');ok('separate the last',[await does(),await shape(),await E(()=>ngPath.length)],[all,[3,1,1],0]);
ok('the separated node is selected',await E(()=>[...ngSel].map(id=>ngNode(ngTarget().g,id).values.radius)),[4]);
// used twice: both places keep their picture
await E(()=>ngEdit('twice',g=>{const a=g.nodes.find(n=>n.group),o=g.nodes.find(n=>n.type==='out'),c=ngGroupNode(g,ngById(a.group),900,200);c.inp[Object.keys(a.inp)[0]]=o.inp.in;o.inp.in=c.id+':'+ngById(a.group).outputs[0].id}));
const twice=await does();ok('group used twice',twice,'in>g1>g2>g3>g4>g1>g2>g3>');
await E(()=>ngEnter(ngTarget().g.nodes.find(n=>n.group)));await pick(1);await run('nodes.separate');ok('separate the first, everywhere',[await does(),await shape()],[twice,[2,1,1]]);
await pg.keyboard.press('Control+z');await sl(250);ok('one undo',[await does(),await shape()],[twice,[3,1,1]]);
await E(()=>ngLeave(0));
// a value linked into the group follows
await chain([1,2]);await E(()=>ngEdit('v',g=>{const v=ngNewNode(g,'value',0,200);v.values.num=33;for(const p of nodeParams(v))if(p.type==='number')v.values[p.id]=33;g.nodes.find(n=>n.values.radius===2).vin.radius=ngOutRefs(g,v)[0]}));
await pick(1);await E(()=>{ngMakeGroup();ngLeave()});await pick('g',2);await run('nodes.insert_group');
ok('an outside value becomes an input',await E(()=>{const g=ngTarget().g,n=g.nodes.find(n=>n.group),c=ngById(n.group);return [c.inputs.length,Object.keys(n.vin).length,ngRefNode(g,Object.values(n.vin)[0]).type]}),[2,1,'value']);
}
const v=await pg.locator('#nodesHost .ng-view').boundingBox();
if(on('nested')){
// a whole Effect Nodes inside another
await E(()=>{const g=ngNew('Look');ngHeadPick(g)});await sl(200);await chain([7,8]);await E(()=>ngEdit('e',g=>ngExpose(g,g.nodes.find(n=>n.values.radius===8),nodeParams(g.nodes.find(n=>n.values.radius===8)).find(p=>p.id==='radius'))));
await E(()=>ngHeadPick(ngNew('Main')));await sl(200);await chain([]);
await pg.hover('#nodesHost .ng-view');await pg.mouse.move(v.x+v.width/2,v.y+60);
await pg.keyboard.press('Shift+A');await sl(250);await pg.keyboard.type('Look');await sl(250);await pg.keyboard.press('Enter');await sl(200);await pg.mouse.click(v.x+v.width/2,v.y+60);await sl(300);
ok('Shift+A adds an Effect Nodes',await E(()=>ngTarget().g.nodes.filter(n=>n.group).map(n=>ngById(n.group).name)),['Look']);
await E(()=>ngEdit('wire',g=>{const n=g.nodes.find(n=>n.group),i=g.nodes.find(n=>n.type==='in'),o=g.nodes.find(n=>n.type==='out');delete n.inp.src;if(!ngLinkOk(g,i.id,n,'in','src'))throw 1;n.inp.src=i.id;const r=ngOutRefs(g,n)[0];o.inp.in=null;if(!ngLinkOk(g,r,o,'in','in'))throw 2;o.inp.in=r;n.values[nodeParams(n)[0].id]=50}));
const main=await E(()=>ngTarget().g.id);ok('its picture and its input',await does(main),'in>g7>g50>');
await E(()=>ngFrame());await sl(200);await pg.screenshot({path:'/tmp/g2.png'});
await E(()=>ngEnter(ngTarget().g.nodes.find(n=>n.group)));ok('Tab goes into it',await E(()=>ngTarget().g.name),'Look');
await E(()=>ngEdit('x',g=>{g.nodes.find(n=>n.values.radius===7).values.radius=6}));await E(()=>ngLeave());ok('an edit inside lands here',await does(main),'in>g6>g50>');
ok('not inside itself',await E(()=>ngContains(ngById(ngTarget().g.id),ngTarget().g.id)),true);
await E(()=>{const n=ngTarget().g.nodes.find(n=>n.group);ngSel=new Set([n.id]);ngUngroup()});ok('ungroup',await does(main),'in>g6>g50>');
}
if(on('library')){
await E(()=>ngHeadPick(ngNew()));await chain([3,4]);await pick(3);await E(()=>{ngMakeGroup();ngLeave();const g=NG.at(-1);g.name='Glow set';ngLibrarySave(g);const l=ngNew();l.name='Look';ngLibrarySave(l)});
ok('saved',await E(()=>ngLibrary().map(e=>e.name)),['Glow set','Look']);
await sl(1200);await E(()=>{projReady=false;localStorage.removeItem(PROJ_KEY)});await pg.reload({waitUntil:'networkidle'});await sl(1200);
ok('a new project',await E(()=>NG.length),0);
await E(()=>CreateShowEditor('timeline'));await sl(300);await require('./_media.js')(pg,'Overlay');await sl(400);await E(()=>{selList([layers[0]]);panelBuild()});await add('effect nodes');await add('show effect nodes');await sl(400);
await pg.mouse.move(v.x+v.width/2,v.y+60);await pg.keyboard.press('Shift+A');await sl(250);await pg.keyboard.type('Glow set');await sl(250);await pg.screenshot({path:'/tmp/g3.png'});await pg.keyboard.press('Enter');await sl(200);await pg.mouse.click(v.x+v.width/2,v.y+60);await sl(300);
ok('added from the library',await E(()=>[NG.map(g=>g.name),ngLibraryRest().map(e=>e.name)]),[['Effect Nodes 1','Glow set'],['Look']]);
await pg.keyboard.press('Control+z');await sl(250);ok('undo takes it out',await E(()=>NG.map(g=>g.name)),['Effect Nodes 1']);
await pg.locator('.ng-head .ngsel svg').first().click();await sl(250);await pg.screenshot({path:'/tmp/g4.png'});
ok('the picker lists it',await pg.$$eval('.ngdrop .ngl > *',x=>x.map(n=>n.textContent.trim()).filter(t=>/Library/.test(t)).map(t=>t.split(' ')[0])),['Glow','Look']);
await pg.locator('.ngdrop .ngl > *',{hasText:'Look'}).first().click();await sl(300);ok('and a pick uses it',await E(()=>ngTarget().g.name),'Look');
}
ok('page errors',errs,[]);console.log(bad?bad+' failed':'all good');await b.close();process.exit(bad?1:0)})();
