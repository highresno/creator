// Run after python3 build.py. Test the merged code so Python patches are covered.
const {readFileSync} = require('node:fs');
const vm = require('node:vm');
const test = require('node:test');
const assert = require('node:assert/strict');
const html = readFileSync(__dirname + '/../dist/index.html', 'utf8');
const scripts = Array.from(html.matchAll(/<script[^>]*>([\s\S]*?)<\/script>/g), match => match[1]);
const app = scripts.find(script => script.includes('function splitLayersAt('));

function section(start, end) {
  const first = app.indexOf(start);
  const last = app.indexOf(end, first + start.length);
  assert.ok(first >= 0 && last > first, start + ' to ' + end);
  return app.slice(first, last);
}

function editor(saved, graphs = []) {
  const store = new Map([['create.proto.nodes.v1', JSON.stringify(graphs)]]);
  const key = 'create.proto.project.v2';
  if (saved) store.set(key, JSON.stringify(saved));
  const noop = () => {};
  const context = vm.createContext({
    structuredClone, COMPS: [], compOpen:[], compTabs:()=>[], compBlank:()=>({fields:{},layers:[]}), comp: {fps:25}, compCur:0, layerN:1, compN:0,
    layers:[], selSet:new Set(), sel:null, dirty:false,
    addEventListener:noop, setInterval:noop, toast:noop, location:{reload:noop},
    localStorage:{getItem:k=>store.get(k), setItem:(k,v)=>store.set(k,v)},
    COMMANDS:[], NG:[], ngN:0, ngMigrate:noop, fxClipOld:noop, CreateMedia:{addComp:noop},
    compLoad:data=>{context.layers=data.layers;context.comp=data.fields},
    compSnap:()=>({fields:context.comp,layers:context.layers}),
    lyCanvas:noop, lySource:noop, makeTex:noop, upload:noop, mkId:()=> 'tail',
    mkList:layer=>layer.markers||[], stateOf:layer=>({in:layer.in,out:layer.out}),
    tlSort:noop, selList:noop, afterLayerEdit:noop, panelBuild:noop, tlRender:noop,
    cpGiveBack:noop, ncFits:()=>true, ncOf:()=>null, ncLayers:c=>c.data.layers,
    evalAll:noop, FX_FS:{}, RENDERERS:{}, FX_GROW:{}, NODE_TYPES:{},
    canKey:p=>['number','color','curves','ramp'].includes(p.type), ngAddrMove:noop, ngDrvFollow:noop, ngLimits:noop, ngHasName:()=>true, ngZonePairs:(g,l)=>l, ngZoneType:()=>false, ngZoneBoxes:noop, ngMidRound:()=>false, ngWidthDrag:()=>false, ngClock:null, ngPicProbes:()=>[], // drivers and expressions: tests/wnodedrive.js
    kmFxOn:()=>true, ngOf:effect=>effect.graph, ngInVal:(e,input)=>input.def,
    runEffects:layer=>context.order.push(layer.uid), order:[], mskReady:false, mskPaintIds:()=>[], mskCopyFor(){}, mskOrphan(){}
  });
  context.window=context;
  const run = code => vm.runInContext(code, context);
  run(scripts.find(script=>script.startsWith('// ---------- ONE undo history')));
  context.undo=context.AppHistory.done;context.redo=context.AppHistory.undone;
  context.c3IsCam=()=>false;
  run(section('var fwSes=null','// the same effect on another layer'));
  run(section('function fwTo(','// what belongs to the one layer'));
  run(section('function stepPush(','function stepRun('));
  run(section('const BLENDS=[','// blendOver:'));
  run(section('const LABELS={','const baseOf='));
  run(section('function sourceTime(', 'function copyVideo('));
  run(section('function layerClone(', 'function layersSplit('));
  run(section('const PROJ_KEY=', '// a picture dropped'));
  run(section('function newProject()', "COMMANDS.push({id:'file.new_project'"));
  run(section('const pendingReplacements=', "tracks.addEventListener('dragover'"));
  run(section('var fxRevisions=', 'var NG_HOST='));
  return {run, context, stored:()=>JSON.parse(store.get(key))};
}

test('all generated scripts parse', () => {
  assert.ok(app);
  for (const script of scripts) new vm.Script(script);
});

test('split preserves source time, partitions point markers and splits spans', () => {
  const {run,context} = editor();
  context.layers.push({in:0,out:100,uid:'layer0',effects:[],markers:[
    {id:'a',f:10},{id:'b',f:45,d:10},{id:'c',f:50},{id:'d',f:70}
  ]});
  run('splitLayersAt(layers,50)');
  const [left,right]=context.layers;
  assert.ok(Math.abs(run('sourceTime(layers[1],60.5,25)')-2.42)<1e-10);
  assert.deepEqual(Array.from(left.markers,m=>m.f),[10,45]);
  assert.equal(left.markers[1].d,5);
  assert.deepEqual(Array.from(right.markers,m=>m.f),[0,0,20]);
  assert.equal(right.markers[0].d,5);
  assert.notEqual(right.markers[0].id,left.markers[1].id);
  assert.equal(run('undo.length'),1);
  assert.equal(context.undo[0].multi[0].from.markers.length,4);
  run('trimStart(layers[1],55)');
  assert.ok(Math.abs(run('sourceTime(layers[1],60.5,25)')-2.42)<1e-10);
});

test('legacy IDs, missing media and graphs survive reload and reset', () => {
  const layer={uid:'layer9',effects:[{uid:'fx7',effect:'curves'}]};
  const {run,context,stored}=editor({v:1,cur:0,comps:[
    {id:'c1',fields:{fps:25},layers:[layer]}, {id:'c3',fields:{},layers:[]}
  ]},[{id:'g4',nodes:[],inputs:[]}]);
  assert.ok(run('projRestore(()=>{})'));
  assert.equal(context.compN,3);
  assert.equal(context.layerN,10);
  assert.equal(run("newInstance('gaussian_blur').uid"),'fx8');
  assert.equal(context.ngN,4);
  run('projSave()');
  assert.equal(stored().comps[0].layers.length,1);
  assert.equal(stored().graphs[0].id,'g4');
  run('newProject();projSave()');
  assert.deepEqual(stored().comps,[]);
  assert.deepEqual(stored().graphs,[]);
});

test('deleting last comp persists and ambiguous IDs are rejected', () => {
  const {run,stored}=editor({v:2,graphs:[],comps:[{id:'c9',fields:{},layers:[]}]});
  run('projRestore(()=>{});COMPS.length=0;projSave()');
  assert.deepEqual(stored().comps,[]);
  assert.throws(()=>run("restoredCounters([{id:'c1',fields:{},layers:[{uid:'layer1',effects:[{uid:'fx1'},{uid:'fx1'}]}]}])"),/duplicate/);
});

test('late replacement cannot overwrite a different layer',async()=>{
  const {run,context}=editor();
  let finish;
  context.mediaSource=()=>new Promise(resolve=>{finish=resolve});
  const keep={uid:'layer2'};
  context.layers.push({uid:'layer1'},keep);
  const task=run('tlReplaceSource(layers[0],{})');
  context.layers.shift();
  finish({src:{}});
  await task;
  assert.deepEqual(context.layers,[keep]);
  assert.equal(run('undo.length'),0);
});

test('Comp inputs render first, Source bypasses dependencies, cycles recover',()=>{
  const {run,context}=editor();
  const effect=def=>({enabled:true,values:{},graph:{inputs:[{type:'layer',def,mode:'comp'}]}});
  const a={uid:'a',effects:[effect('b')]}, b={uid:'b',effects:[]};
  context.layers.push(a,b);
  run('renderLayerEffects(1)');
  assert.deepEqual(context.order,['b','a']);
  context.order=[];
  b.effects.push(effect('a'));
  run('renderLayerEffects(1)');
  assert.deepEqual(context.order,[]);
  a.effects[0].graph.inputs[0].mode='source';
  run('renderLayerEffects(1)');
  assert.deepEqual(context.order,['a','b']);
});

test('one registration creates a renderer, node, search command and precise field',()=>{
  const {run,context}=editor();
  run(section('function fxcSpline(', '// ---------- widgets:'));
  const param=run("NODE_TYPES.map_range.params().find(p=>p.id==='from_min')");
  assert.equal(param.step,0.001);
  assert.equal(param.decimals,3);
  assert.equal(typeof context.RENDERERS.map_range,'function');
  assert.equal(context.COMMANDS.filter(c=>c.id==='nodes.add_map_range').length,1);
  assert.throws(()=>run("registerEffect('curves',{})"),/Invalid effect/);
});

test('undo is one history: graphs and other panels in the order things were done',()=>{
  const {run,context}=editor();
  const first={id:'g1',nodes:[]},second={id:'g2',nodes:[]};
  context.active=first;
  context.value=0;
  run('var ngPin=null,ngCur=null,ngPath=[],ngSel=new Set(),ngHeadSig="";var ngDraw=()=>{},isSel=()=>false,compShow=()=>{},selList=()=>{};');
  run('var ngTarget=()=>({g:active}),ngRootTarget=ngTarget,ngNode=()=>null,ngKeysTouch=()=>{},ngKeysEval=()=>{},T=0;'); // keys: tests/wnodekeys.js
  run(section('function ngAt(', '// the sizes come from the shell'));
  run("ngEdit('first',g=>g.x=8)");
  run("value=1;AppHistory.push({label:'other panel',run(k){value=k==='from'?0:1}})");
  context.active=second;
  run("ngEdit('second',g=>g.x=4)");
  run("ngEdit('noop',()=>{})");
  assert.equal(context.undo.length,3);
  context.active=first; // what the panel shows does not matter
  run('AppHistory.undo()');
  assert.deepEqual([first.x,context.value,second.x],[8,1,undefined]);
  run('AppHistory.undo()');
  assert.deepEqual([first.x,context.value,second.x],[8,0,undefined]);
  run('AppHistory.undo()');
  assert.equal(first.x,undefined);
  run('AppHistory.redo();AppHistory.redo();AppHistory.redo()');
  assert.deepEqual([first.x,context.value,second.x],[8,1,4]);
  run("AppHistory.undo();ngEdit('new',g=>g.x=9)");
  assert.equal(context.redo.length,0); // a new edit anywhere ends redo everywhere
});

test('a group is one step, late work joins it, a cancelled new thing leaves no trace',()=>{
  const {run,context}=editor();
  run("var log=[],step=n=>AppHistory.push({label:n,run(k){log.push(n+k)}})");
  run("AppHistory.group('both',()=>{step('a');AppHistory.group(null,()=>step('b'))})");
  assert.equal(run('undo.length'),1);
  run("AppHistory.join(AppHistory.last(),()=>step('c'))");
  assert.equal(run('undo.length'),1);
  run('AppHistory.undo()');
  assert.deepEqual([...context.log],['cfrom','bfrom','afrom']);
  run("log=[];step('d');var d=AppHistory.last();step('e');AppHistory.dropTo(d)");
  assert.deepEqual([...context.log],['efrom','dfrom']);
  assert.equal(run('undo.length'),0);
});

test('new comps do not inherit content from the current comp',()=>{
  const {run,context}=editor();
  context.comp.markers=[{f:5}];
  context.comp.rguides=[{x:6}];
  run(section('function compDefaults()', 'function compNew('));
  assert.equal(run('compDefaults().markers.length'),0);
  assert.equal(run('compDefaults().rguides.length'),0);
  assert.equal(run('compDefaults().fps'),25);
});

test('latest media request wins even when the first completes last',async()=>{
  const {run,context}=editor();
  const pending=[];
  context.mediaSource=()=>new Promise(resolve=>pending.push(resolve));
  context.layers.push({uid:'layer1',w:1,h:1,ax:0,ay:0});
  const older=run("tlReplaceSource(layers[0],{name:'first'})");
  const newer=run("tlReplaceSource(layers[0],{name:'second'})");
  pending[1]({src:{},w:1,h:1});
  await newer;
  pending[0]({src:{},w:1,h:1});
  await older;
  assert.equal(context.layers[0].name,'second');
  assert.equal(run('undo.length'),1);
});

test('save failure keeps the previous snapshot and retries successfully',()=>{
  const {run,context,stored}=editor({v:2,comps:[],graphs:[]});
  run('projRestore(()=>{})');
  const write=context.localStorage.setItem;
  context.localStorage.setItem=()=>{throw Error('quota')};
  context.NG.push({id:'g5',nodes:[],inputs:[]});
  run('projSave()');
  assert.equal(stored().graphs.length,0);
  context.localStorage.setItem=write;
  run('projSave()');
  assert.equal(stored().graphs.length,1);
});

test('a stale tab cannot overwrite a newer project snapshot',()=>{
  const {run,context,stored}=editor({v:2,comps:[],graphs:[]});
  run('projRestore(()=>{})');
  context.localStorage.setItem('create.proto.project.v2',JSON.stringify({v:2,comps:[],graphs:[{id:'g6'}]}));
  context.NG.push({id:'g5'});
  run('projSave()');
  assert.equal(stored().graphs[0].id,'g6');
});

function nodeEditor(){
  const {run,context}=editor();
  run(section('const NG_GRID=', '// ---------- Nodes').trim());
  run(section('var ngNode=', 'function ngNew(name)'));
  run(section('var ngInput=', 'function ngInpParam'));
  run(section('var ngInVal=', 'function ngRender('));
  run(section('var ngRefs=', 'function ngCanInsert('));
  run(section('function ngOutKind(', "ngView.addEventListener('wheel'"));
  run(section('function ngDetach(', 'function ngPullOut('));
  run(section('function ngArrange()', 'function ngFrameEl('));
  run(`var ngSel=new Set(),ngCam={z:1},ngLinks=[];
    const graph={nodes:[],nN:0,inputs:[{id:'i1',pid:'radius',type:'number',def:6},{id:'i2',pid:'gain',type:'number',def:2}]};
    const ngEdit=(label,fn)=>fn(graph);
    NODE_TYPES.blur={ins:['in'],out:true,params:()=>[{id:'radius',type:'number',default:1}]};
    NODE_TYPES.reroute={ins:['in'],out:true};
    NODE_TYPES.in={ins:[],out:true};const NG_ALIASES={},ngPicNum=()=>undefined,ngPre=()=>'';
    const add=(type,x=0,y=0)=>ngNewNode(graph,type,x,y);`);
  return {run,context};
}

test('grid and cable routing use graph coordinates',()=>{
  const {run}=nodeEditor();
  assert.equal(run("add('blur',23,-9).x"),16);
  assert.equal(run("graph.nodes[0].y"),-16);
  assert.equal(run("add('reroute',21,11).x+7"),32);
  assert.equal(run("ngRoute([0,20],[200,20]).points.length"),2);
  assert.equal(run("ngRoute([200,20],[0,20]).points.some(p=>p[1]>20)"),true);
});

test('multiple Inputs views share values and independently hide unused outputs',()=>{
  const {run}=nodeEditor();
  run(`const first=ngInputView(graph,null,0,0),second=ngInputView(graph,graph.inputs[0],200,0);
    const blur=add('blur');
    blur.vin.radius=first.id+':i1';
    first.compact=true;`);
  assert.equal(run('ngVisibleInputs(graph,first).length'),1);
  assert.equal(run('ngVisibleInputs(graph,second).length'),1);
  run("second.onlyInput='i2';graph.inputs.reverse()");
  assert.equal(run('ngVisibleInputs(graph,first)[0].id'),'i1');
  assert.equal(run('ngVisibleInputs(graph,second)[0].id'),'i2');
  run('delete second.onlyInput');
  assert.equal(run('ngVisibleInputs(graph,second).length'),2);
  assert.equal(run("ngValOf({values:{radius:14}},graph,second.id+':i1')"),14);
  assert.equal(run("ngValOf(null,graph,first.id+':i1')"),6);
});

test('reroutes preserve value links, reconnect on removal and reject loops',()=>{
  const {run}=nodeEditor();
  run(`const source=add('in'),target=add('blur');
    target.vin.radius=source.id+':i1';
    ngRerouteAt(graph,{from:target.vin.radius,to:target.id,k:'radius',kind:'v',pts:[[0,40],[200,40]]},[96,40]);
    const dot=graph.nodes.at(-1);`);
  assert.equal(run('dot.y+7'),40);
  assert.equal(run("ngVal(null,target,'radius',graph)"),6);
  assert.equal(run("ngLinkOk(graph,target.id,dot,'in','in')"),false);
  assert.equal(run("ngLinkOk(graph,add('blur').id,dot,'in','in')"),true); // a picture fits a number too
  run('ngDetach(graph,dot)');
  assert.equal(run('target.vin.radius'),'n1:i1');
});

test('arrange aligns actual sockets instead of node tops',()=>{
  const {run}=nodeEditor();
  run(`const ngEl=node=>({
    getBoundingClientRect:()=>({top:node.y}),
    querySelector:selector=>({getBoundingClientRect:()=>({top:node.y+(selector.includes('"out"')?10:34),height:8})})
  });
  const ngWOf=()=>188,ngHOf=()=>100;
  const a=add('blur',100,50),b=add('blur',120,170);
  b.inp.in=a.id;
  ngArrange();`);
  assert.equal(run('b.y+34'),run('a.y+10'));
  assert.ok(run('b.x-a.x')>=188);
});

test('moving a selection snaps connected ports and preserves internal offsets',()=>{
  const {run}=nodeEditor();
  run(`const a=add('blur'),b=add('blur',64,96),fixed=add('blur',320,0);
    const ngEl=()=>({style:{}});
    ngLinks.push({from:fixed.id,to:a.id,points:[[0,57],[160,20]],path:{setAttribute(){}}});
    const move=ngMovePlan(a,[a,b]);
    move(22,34);`);
  assert.equal(run('a.x'),16);
  assert.equal(run('a.y'),37);
  assert.equal(run('b.y-a.y'),96);
  assert.equal(run('ngLinks[0].pts.length'),2);
});

function groupEditor(){
  const {run,context}=nodeEditor();
  Object.assign(context,{ngWOf:()=>180,ngDraw:()=>{},ngHeadSig:'',ngPickedInput:null,
    ngRootTarget:()=>run('({g:graph})'),ngN:1,ngById:id=>context.NG.find(g=>g.id===id)});
  run(section('function ngNew(name)', '// older graphs:'));
  run(section('function ngInpParam(', 'function ngExposedParams('));
  run(section('function ngNewInput(', 'function ngPlaceOutlet('));
  run(section('NODE_TYPES.group=', '// The same palette'));
  run(section('function ngSeed(', 'function ngInputDetails('));
  run(`graph.id='g1';NG.push(graph);NODE_TYPES.out={ins:['in']};
    const start=add('in'),blur=add('blur'),end=add('out'),io=add('in');
    graph.inputs[1].name='Gain';graph.inputs[0].name='Radius';graph.inputs[0].p={id:'radius'};
    blur.inp.in=start.id;blur.vin.radius=io.id+':i1';end.inp.in=blur.id;
    ngSel.add(blur.id);ngMakeGroup();
    const child=NG[1],inst=graph.nodes.find(n=>n.group);ngLeave();`);
  return {run,context};
}
test('group boundaries preserve pixels, per-layer inputs and independent instance IDs',()=>{
  const {run}=groupEditor();
  assert.equal(run('child.inputs.length'),2);
  assert.equal(run('ngExpanded(graph).nodes.find(n=>n.type==="blur").inp.in'), 'n1');
  assert.equal(run(`const flat=ngExpanded(graph);
    ngVal({values:{radius:41}},flat.nodes.find(n=>n.type==='blur'),'radius',flat)`),41);
  assert.equal(run('ngGroupNode(graph,child,100,100);ngGroupUsers(child).length'),2);
  assert.equal(run('const expanded=ngExpanded(graph);new Set(expanded.nodes.map(n=>n.id)).size===expanded.nodes.length'),true);
  assert.equal(run('JSON.stringify(ngExpanded(JSON.parse(JSON.stringify(graph))))===JSON.stringify(expanded)'),true);
});
test('nested group round trip, single user and cycle prevention',()=>{
  const {run}=groupEditor();
  run('ngSel=new Set([inst.id]);ngMakeGroup();ngLeave()');
  assert.equal(run('ngExpanded(graph).nodes.filter(n=>n.type==="blur").length'),1);
  assert.throws(()=>run('ngGroupNode(child,NG[2],0,0)'),/Recursive/);
  run('const unpacked=ngUnpack(graph,graph.nodes.find(n=>n.group))[0];unpacked.group=ngClone(child).id');
  assert.equal(run('ngGroupUsers(child)[0].parent===NG[2]'),true);
  assert.equal(run('ngUnpack(graph,unpacked)[0].vin.radius'), 'n4:i1');
  assert.equal(run('ngRefNode(graph,end.inp.in).type'),'blur');
});
test('changing a default preserves previously unset and edited instance values',()=>{
  const {run}=groupEditor();
  run(`const input=child.inputs[1],other=ngGroupNode(graph,child,0,0);
    delete inst.values[input.pid];other.values[input.pid]=31;
    ngSeed(child);input.def=82;`);
  assert.equal(run('inst.values[input.pid]'),1);
  assert.equal(run('other.values[input.pid]'),31);
  assert.equal(run('ngGroupNode(graph,child,0,0).values[input.pid]'),82);
});

function paletteEditor(){
  const {run,context}=groupEditor();
  const listeners={},ghosts=[];
  Object.assign(context,{NODE_IN_LABEL:{},cmdIcon:()=>'',AbortController,
    ngHOf:()=>100,ngEl:()=>({style:{},querySelector:()=>null}),ngHot:null,lastPtr:[20,20],
    ngWorldAt:e=>[e.clientX,e.clientY],opCancel:null,ngEatMenu:false,setTimeout:()=>{},
    addEventListener:(key,fn)=>listeners[key]=fn,
    fire:(type,props={})=>listeners[type]({type,button:0,clientX:20,clientY:20,
      preventDefault(){},stopImmediatePropagation(){},...props}),
    ngWorld:{querySelectorAll:()=>[...ghosts],append:g=>ghosts.push(g)},
    el:()=>({style:{},remove(){ghosts.splice(ghosts.indexOf(this),1)}}),ghosts,
    srch:{box:{querySelector:()=>({lastChild:{}})}},
    openSearch:fn=>{context.results=fn('')}});
  run(section('function ngCanInsert(', 'function ngDetach('));
  run('var ngPin=null,ngCur=null,ngPath=[],isSel=()=>false,compShow=()=>{};if(typeof ngRootTarget==="undefined")var ngRootTarget=()=>ngTarget();');
  run(section('function ngAt(', 'function ngEdit('));
  run(section('function ngCrossesBox(', '// ---------- nodes in and out of a group'));
  run(`function wire(from,to,k,y){
    const pts=[[120,y],[500,y]];
    ngLinks.push({from,to,k,kind:'in',pts,points:pts,path:{classList:{add(){},remove(){}},setAttribute(){}}});
  }`);
  run(scripts.find(script => script.includes('var SearchMatch='))); // src/match.js
  run(section('function scoreText(', 'function searchItems('));
  run('var ngLibraryRest=()=>[];'); // the library: tests/wnodegroupedit.js
  run(section('function ngAddSearch(', 'function ngBreadcrumbs('));
  run(section('function ngPlaceOutlet(', 'function ngNodeMenu('));
  run("NODE_TYPES.blur.label='Blur';NODE_TYPES.in.label='Inputs';NODE_TYPES.reroute.label='Reroute'");
  run('undo.length=0');
  return {run,context};
}

test('moving off a highlighted wire leaves a branch and does not move its siblings',()=>{
  const {run}=paletteEditor();
  run(`wire('n1','n5','i1',70);
    ngAddSearch({},{node:start,kind:'out',key:'out',from:start.id});
    results.find(x=>x.name==='Blur').run()`);
  assert.equal(run('ngHot.to'),'n5');
  run("fire('pointermove',{clientY:350});fire('pointerdown',{clientY:350})");
  assert.equal(run("ngNode(graph,'n5').inp.i1"),'n1');
  assert.equal(run('graph.nodes.at(-1).inp.in'),'n1');
  assert.equal(run('ghosts.length'),0);
});
test('Escape and right click discard pending nodes, exposed inputs, selection changes and undo',()=>{
  const {run}=paletteEditor();
  run(`const original=JSON.stringify(graph),selected=[...ngSel].join();
    ngAddSearch({});results.find(x=>x.name==='Blur').run();
    fire('keydown',{key:'Escape'});
    ngAddSearch({},{node:inst,kind:'v',key:child.inputs[1].pid});
    results.find(x=>x.name==='Group Input').run();fire('pointerdown',{button:2})`);
  assert.equal(run('JSON.stringify(graph)'),run('original'));
  assert.equal(run('[...ngSel].join()'),run('selected'));
  assert.equal(run('undo.length'),0);
  assert.equal(run('ngDragging'),false);
});
test('G moves without rewiring, Shift rejoins every consumer and preserves parameter drivers',()=>{
  const {run}=paletteEditor();
  run(`const mover=add('blur');mover.inp.in=start.id;mover.vin.radius='n4:i1';
    const consumers=[add('blur'),add('blur'),add('blur')];
    for(const c of consumers)c.inp.in=mover.id;
    ngSel=new Set([mover.id]);ngGrabSelected();fire('pointerdown',{clientX:100})`);
  assert.equal(run("consumers.every(c=>ngNode(graph,c.id).inp.in===mover.id)"),true);
  run(`ngGrabSelected();fire('keydown',{key:'Shift',shiftKey:true});
    fire('pointerdown',{shiftKey:true,clientX:200})`);
  assert.equal(run("consumers.every(c=>ngNode(graph,c.id).inp.in===start.id)"),true);
  assert.equal(run("ngNode(graph,mover.id).vin.radius"),'n4:i1');
});
test('Shift refuses to bypass ambiguous multi-input nodes',()=>{
  const {run}=paletteEditor();
  run(`const mixer=add('blur');mixer.inp={a:start.id,b:inst.id+':o1'};end.inp.in=mixer.id;
    const before=JSON.stringify(graph)`);
  assert.equal(run('ngSpliceOut(graph,mixer)'),false);
  assert.equal(run('JSON.stringify(graph)'),run('before'));
});

test('Shift moves a node into a different wire and bridges its old connection in one undo step',()=>{
  const {run}=paletteEditor();
  run(`const moving=add('blur'),oldTarget=add('blur'),newSource=add('in'),newTarget=add('blur');
    moving.inp.in=start.id;oldTarget.inp.in=moving.id;newTarget.inp.in=newSource.id;
    wire(newSource.id,newTarget.id,'in',70);
    ngSel=new Set([moving.id]);ngGrabSelected();
    fire('pointermove',{clientX:170,clientY:52,shiftKey:true})`);
  assert.equal(run('ngHot.to===newTarget.id'),true);
  assert.equal(run('oldTarget.inp.in===moving.id'),true);
  run("fire('pointerdown',{clientX:170,clientY:52,shiftKey:true})");
  assert.equal(run('ngNode(graph,oldTarget.id).inp.in===start.id'),true);
  assert.equal(run('ngNode(graph,moving.id).inp.in===newSource.id'),true);
  assert.equal(run('ngNode(graph,newTarget.id).inp.in===moving.id'),true);
  assert.equal(run('undo.length'),1);
});

test('exact output socket restricts insertion and Alt suppresses a pending highlight',()=>{
  const {run}=paletteEditor();
  run(`graph.inputs[0].type=graph.inputs[1].type='layer';
    wire('n4:i2','n2','in',20);wire('n4:i1','n5','i1',80);
    ngAddSearch({},{node:io,kind:'out',key:'i1',from:'n4:i1'});
    results.find(x=>x.name==='Blur').run()`);
  assert.equal(run('ngHot.from'),'n4:i1');
  run("fire('keydown',{key:'Alt',altKey:true})");
  assert.equal(run('ngHot'),null);
  run("fire('pointerdown',{altKey:true})");
  assert.equal(run('graph.nodes.at(-1).inp.in'),'n4:i1');
  assert.equal(run("ngNode(graph,'n5').inp.i1"),'n1');
});

test('node palette branches from an output without replacing an existing wire',()=>{
  const {run}=paletteEditor();
  run(`const fromStart={g:graph,node:start,kind:'out',key:'out',from:start.id,point:[40,48]};
    ngAddSearch({},fromStart);results.find(x=>x.name==='Blur').run()`);
  assert.equal(run('ngDragging'),true);
  assert.equal(run('graph.nodes.length'),4);
  run("fire('pointerdown')");
  assert.equal(run('graph.nodes.at(-1).inp.in'), 'n1');
  assert.equal(run("ngNode(graph,'n5').inp.i1"), 'n1');
  assert.equal(run('results.some(x=>x.name===child.name)'),true);
});
test('body overlap inserts on the selected branch only and previews downstream spacing',()=>{
  const {run}=paletteEditor();
  run(`wire('n4:i2','n2','in',30);wire('n1','n5','i1',180);
    ngAddSearch({},{node:start,kind:'out',key:'out',from:start.id});
    results.find(x=>x.name==='Blur').run();
    fire('pointermove',{clientX:160,clientY:110})`);
  assert.equal(run('ngHot.to'),'n5');
  assert.equal(run('ghosts.length>0'),true);
  assert.equal(run('inst.x'),0);
  assert.equal(run('inst.inp.i1'),'n1');
  run(`fire('pointerdown',{clientX:160,clientY:110});const inserted=graph.nodes.at(-1)`);
  assert.equal(run("ngNode(graph,'n5').inp.i1===inserted.id"),true);
  assert.equal(run("ngNode(graph,'n5').x>inserted.x"),true);
  assert.equal(run('ghosts.length'),0);
  assert.equal(run('undo.length'),1);
  run(`ngAddSearch({},{node:inserted,kind:'v',key:'radius'});
    results.find(x=>x.name==='Radius').run();fire('pointerdown')`);
  assert.equal(run('graph.inputs.length'),2);
  assert.equal(run('ngRef(ngNode(graph,inserted.id).vin.radius)[1]'),'i1');
  run('ngTidyInputsSet(graph.nodes.at(-1),!ngTidyInputs(graph.nodes.at(-1)))');
  assert.equal(run('ngVisibleInputs(graph,graph.nodes.at(-1)).length'),2);
  run('ngTidyInputsSet(graph.nodes.at(-1),!ngTidyInputs(graph.nodes.at(-1)))');
  assert.equal(run('ngVisibleInputs(graph,graph.nodes.at(-1)).length'),1);
});

function attachmentEditor(){
  const {run,context}=nodeEditor();
  Object.assign(context,{P:{selected:'second'},ngPin:null,ngPath:[],ngDraw:()=>{},
    ngHeadSig:'',ngCur:null,pChange:(_,fn)=>fn()});
  run(section('var ngById=', 'var ngNode='));
  run(section('function ngNew(name)', '// older graphs:'));
  run(section('function ngIsRoot(', '// ---------- the graph picker'));
  run(section('function ngSelectedEffect(', 'function ngShow('));
  run(section('function ngHeadPick(', 'function ngPinToggle('));
  run(`const first={uid:'first',effect:'effect_nodes',values:{}};
    const second={uid:'second',effect:'effect_nodes',values:{}};
    sel={effects:[first,second]};P.selected=second.uid;`);
  return run;
}

test('only the first Nodes attachment creates a root, ignoring nested groups',()=>{
  const run=attachmentEditor();
  run("NG.push({id:'nested',outputs:[]});ngAttach(first);ngAttach(second)");
  assert.equal(run('NG.filter(ngIsRoot).length'),1);
  assert.equal(run('ngOf(first)===NG[1]'),true);
  assert.equal(run('ngRootTarget()'),null);
  run('ngHeadPick(NG[1])');
  assert.equal(run('ngOf(first)===ngOf(second)'),true);
  assert.equal(run('sel.effects.length'),2);
  assert.equal(run('NG.length'),2);
});

test('explicit New fills the selected pending effect without duplicating it',()=>{
  const run=attachmentEditor();
  run('ngAttach(first);ngAttach(second);ngNewOnLayers()');
  assert.equal(run('NG.length'),2);
  assert.equal(run('sel.effects.length'),2);
  assert.equal(run('ngOf(first)===NG[0]&&ngOf(second)===NG[1]'),true);
});
