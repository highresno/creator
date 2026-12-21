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
    structuredClone, COMPS: [], comp: {fps:25}, compCur:0, layerN:1, compN:0,
    layers:[], selSet:new Set(), sel:null, undo:[], redo:[], dirty:false,
    addEventListener:noop, setInterval:noop, toast:noop, location:{reload:noop},
    localStorage:{getItem:k=>store.get(k), setItem:(k,v)=>store.set(k,v)},
    COMMANDS:[], NG:[], ngN:0, ngMigrate:noop, CreateMedia:{addComp:noop},
    compLoad:data=>{context.layers=data.layers;context.comp=data.fields},
    compSnap:()=>({fields:context.comp,layers:context.layers}),
    lyCanvas:noop, lySource:noop, makeTex:noop, upload:noop, mkId:()=> 'tail',
    mkList:layer=>layer.markers||[], stateOf:layer=>({in:layer.in,out:layer.out}),
    tlSort:noop, selList:noop, afterLayerEdit:noop, panelBuild:noop, tlRender:noop,
    evalAll:noop, FX_FS:{}, RENDERERS:{}, FX_GROW:{}, NODE_TYPES:{},
    kmFxOn:()=>true, ngOf:effect=>effect.graph, ngInVal:(e,input)=>input.def,
    runEffects:layer=>context.order.push(layer.uid), order:[]
  });
  context.window=context;
  const run = code => vm.runInContext(code, context);
  run(section('const LABELS={','const baseOf='));
  run(section('function sourceTime(', 'function copyVideo('));
  run(section('function layerClone(', 'function layersSplit('));
  run(section('const PROJ_KEY=', '// a picture dropped'));
  run(section('function newProject()', "COMMANDS.push({id:'file.new_project'"));
  run(section('const pendingReplacements=', "tracks.addEventListener('dragover'"));
  run(section('const fxRevisions=', 'var NG_HOST='));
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
  assert.equal(context.undo.length,1);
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
  assert.equal(context.undo.length,0);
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

test('node undo and redo follow the active graph and ignore no-ops',()=>{
  const {run,context}=editor();
  const first={id:'g1'},second={id:'g2'};
  context.active=first;
  context.ngDraw=()=>{};
  run('var ngUndo=[],ngRedo=[],ngTarget=()=>({g:active});');
  run(section('function ngRecord(', 'var NG_W='));
  run("ngEdit('first',g=>g.x=8)");
  context.active=second;
  run("ngEdit('second',g=>g.x=4)");
  context.active=first;
  run('ngUndoDo(ngUndo,ngRedo)');
  assert.equal(first.x,undefined);
  assert.equal(second.x,4);
  run("ngEdit('noop',()=>{});ngUndoDo(ngRedo,ngUndo)");
  assert.equal(first.x,8);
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
  assert.equal(context.undo.length,1);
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
