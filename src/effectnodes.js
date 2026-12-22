// ---------- Effect Nodes (Magnus 2026-12-21, threads "Plan Effect Nodes and layer values" + "Improve Effect Nodes from Encoder") ----------
// An effect you put on a layer. It points at a node GRAPH (like a Blender data block), picked in a searchable dropdown that is
// the same component in Properties and at the top of the Nodes panel (New, Duplicate, user count; click the count = a copy
// only for this layer). A graph is built in the Nodes panel: Input, effects, Blend, Math, reroutes and frames, with branches.
// Drag a socket to open compatible node search. Properties edit instance
// values. The sidebar edits defaults for new instances and explicit resets.
// Everything not driven by an input is edited inside the graph and applies to every layer that uses it.
// Graphs are never deleted by themselves (only by hand in the dropdown). Saved in this browser like the project.
// Editing tools (insert on a noodle, Arrange, frames, reroutes, knife, preview, layer inputs): nodetools.js.
var NG=[],ngN=0; // restored with the project in persist.js
EFFECTS.effect_nodes={version:1,category:'utility',kind:'graph',main:null,ownShell:true,body:(e,b)=>ngBody(e,b),aliases:['nodes','node','graph','effect nodes','node group','group','chain','tree'],params:[]};
LABELS['effect.effect_nodes']='Effect Nodes';LABELS['category.utility']='Utility';
// node types: what a node does, its image inputs (ins) and values (params). Inputs, Math, Reroute and Frame: nodetools.js
var NODE_TYPES={
  in:{label:'Inputs',ins:[],out:true,icon:'nodes.add_inputs'}, // the ONE Inputs node, as many times as you like: the layer's own picture (header socket) + the graph's inputs, like Group Input
  out:{label:'Output',ins:['in'],out:false,icon:'nodes.output'},
  blend:{label:'Blend',ins:['a','b'],out:true,params:()=>SHELL_PARAMS},
};
var NODE_IN_LABEL={in:'',a:'Base',b:'Top'};
var ngById=id=>NG.find(g=>g.id===id);
var ngOf=e=>e&&e.effect==='effect_nodes'?ngById(e.values.graph):null;
var ngNode=(g,id)=>g&&g.nodes.find(n=>n.id===id);
var ngIsIo=n=>n.type==='in'; // a node that shows the inputs of its graph
var nodeParams=n=>{const t=n.group?ngSpec(n):NODE_TYPES[n.type];return t&&t.params?t.params(n):[]};
// a link is a string: 'n3' (node n3's output) or 'n5:i2' (socket i2 of node n5, an Inputs node)
var ngRef=r=>{const i=String(r).indexOf(':');return i<0?[r,'out']:[r.slice(0,i),r.slice(i+1)]};
var ngRefNode=(g,r)=>r?ngNode(g,ngRef(r)[0]):null;
function ngNewNode(g,type,x,y){const n={id:'n'+(g.nN=(g.nN||0)+1),type,x:ngOrigin(type,x),y:ngOrigin(type,y),values:{},inp:{},vin:{}};for(const p of nodeParams(n))n.values[p.id]=p.default;g.nodes.push(n);return n}
// default name = lowest free number (Magnus: deleted numbers come back)
function ngFreeName(base){let n=1;while(NG.some(x=>x.name===base+' '+n))n++;return base+' '+n}
function ngNew(name){const g={id:'g'+(++ngN),name:name||ngFreeName('Effect Nodes'),nodes:[],inputs:[],nN:0,iN:0};
  const a=ngNewNode(g,'in',0,0),b=ngNewNode(g,'out',320,0);b.inp.in=a.id;return ngLib('new Effect Nodes',g)}
// a graph added to or taken out of the project = one undo step (part of the edit around it when there is one)
function ngLib(label,add,drop){const put=(a,d)=>{if(d&&NG.includes(d.g))NG.splice(NG.indexOf(d.g),1);if(a&&!NG.includes(a.g)){NG.splice(Math.min(a.i,NG.length),0,a.g);if(!ngCur&&!a.g.outputs)ngCur=a.g.id}ngHeadSig='';dirty=true;ngDraw(true);panelBuild();tlRender(true)};
  const A=add&&{g:add,i:NG.length},D=drop&&{g:drop,i:NG.indexOf(drop)};if(A)NG.push(add);else NG.splice(D.i,1);
  AppHistory.push({label,run:k=>k==='from'?put(D,A):put(A,D)});return add}
function ngClone(g){const c=JSON.parse(JSON.stringify(g));delete c.name0;c.id='g'+(++ngN);let n=2,base=g.name.replace(/ \d+$/,'');while(NG.some(x=>x.name===base+' '+n))n++;c.name=base+' '+n;return ngLib('duplicate Effect Nodes',c)}
// older graphs: exposed = [{nid,pid,name}] (one value each) -> inputs on an Inputs node. The layer's value keeps its id.
function ngMigrate(g){for(const n of g.nodes){n.inp=n.inp||{};n.vin=n.vin||{}}g.iN=g.iN||0;if(g.inputs)return ngMergeInputs(g);g.inputs=[]; // an 'inputs' node below becomes an Inputs node there
  const xs=(g.exposed||[]).filter(x=>ngNode(g,x.nid));delete g.exposed;if(!xs.length)return ngMergeInputs(g);
  const x0=Math.min(...g.nodes.map(n=>n.x)),y0=Math.min(...g.nodes.map(n=>n.y)),io=ngNewNode(g,'inputs',x0-260,y0);
  for(const x of xs){const n=ngNode(g,x.nid),p=nodeParams(n).find(q=>q.id===x.pid);if(!p)continue;
    const inp={id:'i'+(++g.iN),pid:'x_'+x.nid+'_'+x.pid,name:x.name,type:p.type,p:{...p},def:n.values[x.pid]};g.inputs.push(inp);n.vin[x.pid]=io.id+':'+inp.id}
  ngMergeInputs(g)}
// Input (the picture, type 'in') and Inputs (the values, type 'inputs') were two nodes until 2026-12-22: now one, type 'in'
// ranges saved before 2026-12-22 carry what drew the old ruler. Both ends equal to it = a Min / Max set by hand; -10..10 = the
// old range of Map Range
function ngMigrateRange(p){if(!p||!('softMax' in p))return;
  if(p.softMax===p.hardMax&&p.lo===p.min)p.own=true;else if(p.min===-10&&p.hardMax===10){p.min=-10000;p.hardMax=10000}
  for(const k of ['lo','softMax','curve','k','ruler'])delete p[k]}
function ngMergeInputs(g){g.inputs.forEach(x=>ngMigrateRange(x.p));const to=g.nodes.find(n=>n.type==='in'&&!n.onlyInput),old=new Set(g.nodes.filter(n=>n.type==='inputs'&&!n.onlyInput&&!n.compact).map(n=>n.id));
  if(to&&old.size){for(const n of g.nodes)for(const map of [n.inp,n.vin])for(const k in map){const [id,s]=ngRef(map[k]);if(old.has(id))map[k]=to.id+':'+s}
    g.nodes=g.nodes.filter(n=>!old.has(n.id))}
  for(const n of g.nodes)if(n.type==='inputs')n.type='in'}
// every Effect Nodes instance in every comp (for the user count and "used by")
function ngInstances(){const out=[];const comps=typeof COMPS!=='undefined'?COMPS.map((c,i)=>i===compCur?layers:(c.data?c.data.layers:[])):[layers];
  for(const ls of comps)for(const L of ls)for(const e of L.effects||[])if(e.effect==='effect_nodes')out.push({L,e});return out}
var ngUsers=g=>g?ngGroupUsers(g).length+(g.outputs?0:ngInstances().filter(x=>x.e.values.graph===g.id).length):0;
// ---------- inputs: one per g.inputs entry; on the layer its value sits at inp.pid ----------
var ngInput=(g,id)=>g&&g.inputs.find(x=>x.id===id);
function ngInpParam(inp){const p={...inp.p,type:inp.type,id:inp.pid,ngIn:inp.id,ngName:inp.name,ngSec:inp.sec,ngTip:inp.tip,ngHide:inp.hide,default:inp.def};LABELS['param.'+inp.pid]=inp.name;
  if(inp.type==='enum')for(const o of p.options||[])LABELS[`enum.${inp.pid}.${o}`]=lbl(`enum.${inp.p.id}.${o}`);return p}
function ngExposedParams(e){const g=ngOf(e);return g?g.inputs.map(ngInpParam):[]}
var ngInVal=(e,inp)=>e&&e.values[inp.pid]!==undefined?e.values[inp.pid]:inp.def;
// the params of ANY effect instance (Effect Nodes adds its inputs): used by the timeline rows and keys
function fxParams(e){if(e.effect==='text')return txTextParams(e);if(e.effect==='text_animator')return txaParams(e); // values that come and go (text.js, textanim.js)
  return e.effect==='effect_nodes'?[...ngExposedParams(e),...SHELL_PARAMS]:paramsOf(e.effect)}
// what a link carries, as a number, on/off or colour: an input, a node's result, whatever a reroute passes on, or (a picture)
// the average of what is visible in it, as [r, g, b]
function ngValOf(e,g,r,d=0){const n=ngRefNode(g,r);if(!n||d>64)return undefined;
  if(n.group){
    if(!ngById(n.group))return undefined;
    const probe={id:'probe',type:'out',inp:{in:r},vin:{}};
    const copy=ngExpanded({...g,pre:ngPre(g),nodes:[...g.nodes,probe]});
    return ngValOf(e,copy,ngNode(copy,'probe').inp.in,d+1);
  }
  if(ngOutKind(g,r)==='image')return ngPicNum(e,g,r);
  if(ngIsIo(n)){const inp=ngInput(g,ngRef(r)[1]);return inp?ngFlow(ngInVal(e,inp),{...inp.p,type:inp.type}):undefined}
  if(n.type==='reroute')return n.inp.in?ngValOf(e,g,n.inp.in,d+1):undefined;
  const pic=k=>ngConv(n.inp[k]?ngValOf(e,g,n.inp[k],d+1)??0:0,{type:'number'}); // the average of an image input (Average)
  return NODE_TYPES[n.type]?.value?.(p=>ngVal(e,n,p,g,d+1),ngRef(r)[1],pic)}
// Every value turns into every other through one number (Magnus, the whole rule is in nodevalues.js): 1 = 100 % = white = on.
// ngFlow = a value as it leaves its field (a dropdown is its index, 100 % is 1), ngConv = what arrives, as value p reads it.
var ngScale=p=>p.unit==='%'?100:1;
// how far an input's Min / Max can go: the widest range of the values it drives, since past that nothing happens.
// No end when it drives nothing, a picture, or a number that takes any value (free).
function ngInputLimit(g,x){let lo=Infinity,hi=-Infinity;const any=[-Infinity,Infinity],refs=new Set(g.nodes.filter(ngIsIo).map(n=>n.id+':'+x.id));
  for(let more=true;more;){more=false;for(const n of g.nodes)if(n.type==='reroute'&&refs.has(n.inp.in)&&!refs.has(n.id)){refs.add(n.id);more=true}}
  for(const n of g.nodes){
    if(n.type!=='reroute'&&Object.values(n.inp||{}).some(r=>refs.has(r)))return any;
    for(const p of nodeParams(n))if(refs.has(n.vin?.[p.id])){if(p.type!=='number'||p.free)return any;const s=ngScale(x.p)/ngScale(p);lo=Math.min(lo,p.min*s);hi=Math.max(hi,p.hardMax*s)}}
  return hi<lo?any:[lo,hi]}
var ngFlow=(v,p)=>p.type==='enum'?Math.max(0,(p.options||[]).indexOf(v)):p.type==='number'?v/ngScale(p):v;
function ngConv(v,p){
  if(!['number','bool','color','enum'].includes(p.type))return v; // a curve or a gradient is itself
  if(p.type==='color')return typeof v==='string'?v:fxcToHex(Array.isArray(v)?v:[+v,+v,+v]);
  const x=typeof v==='object'||typeof v==='string'?(Array.isArray(v)?v:fxcHex(v)).reduce((a,c,i)=>a+c*[.2126,.7152,.0722][i],0):+v||0;
  if(p.type==='bool')return x>.5;
  if(p.type==='enum')return p.options[Math.min(p.options.length-1,Math.max(0,Math.round(x)))];
  const y=ngScale(p)===1?x:+(x*ngScale(p)).toFixed(6);
  return p.free?y:Math.min(p.hardMax??Infinity,Math.max(p.min??-Infinity,y))}
function ngVal(e,n,pid,g,d=0){const r=n&&n.vin&&n.vin[pid];if(r){const v=ngValOf(e,g||ngOf(e)||ngGraphOfNode(n),r,d);if(v!==undefined){const p=nodeParams(n).find(q=>q.id===pid),c=p?ngConv(v,p):v;if(c!==undefined)return c}}return n.values[pid]}
var ngGraphOfNode=n=>NG.find(g=>g.nodes.includes(n));
// ---------- render: walk the graph from Output; every node renders into its own target and KEEPS it ----------
// A node is drawn again only when its values or a picture going into it changed. Targets are per layer (a graph can be shared)
// and per size, so the full-size pictures are still there after a drag at half resolution. ngTrim drops the oldest ones.
var NG_KEEP=768*1024*1024; // bytes of kept node pictures
var ngHosts=new WeakMap(),ngHostN=0,ngRev=0,ngTick=1;
var ngHostKey=L=>{if(!ngHosts.has(L))ngHosts.set(L,++ngHostN);return ngHosts.get(L)};
function ngKept(name,key,draw){key=JSON.stringify(key);const old=RT[name];if(old&&old.key===key){old.used=ngTick;return old}
  if(old)old.key=null;const t=draw(name);if(t&&t===RT[name]){t.key=key;t.rev=++ngRev;t.used=ngTick}return t}
function ngTrim(){const kept=Object.keys(RT).filter(k=>k.startsWith('ng_'));let size=kept.reduce((a,k)=>a+RT[k].w*RT[k].h*8,0);
  if(size>NG_KEEP)for(const k of kept.sort((a,b)=>(RT[a].used||0)-(RT[b].used||0))){if(size<=NG_KEEP||RT[k].used===ngTick)break;size-=RT[k].w*RT[k].h*8;freeTarget(RT[k]);delete RT[k]}
  ngTick++}
function ngRender(inT,e,w,h,outKey,res){const g=ngExpanded(ngOf(e),true),v=e.values,amount=g?.view?1:(v.amount??100)/100;if(!g||amount<=0)return inT;const was=ngNow;
  const outN=g.nodes.find(n=>n.type==='out');if(!outN)return inT;const memo={},busy=new Set();
  const name=id=>`ng_${ngHostKey(FXR.host)}_${e.uid}_${id}_${w}x${h}`,rev=t=>t===inT?FXR.root:t.rev;
  const ev=r=>{if(!r)return null;if(memo[r])return memo[r];const [id,sock]=ngRef(r),n=ngNode(g,id);if(!n||busy.has(r))return null;busy.add(r);let r2=null;
    const T2=NODE_TYPES[n.type],mask=n.vin.amount&&ngImgLink(g,n,'amount')?ev(n.vin.amount):null; // Mix from a picture
    const masked=(A,B)=>mask&&A&&B&&A!==B?ngKept(name(n.id+'_mix'),['mix',rev(A),rev(B),rev(mask),FXR.rect],k=>{const d=target(k,w,h);pass('ng_mask',d,{u_in:A.tex,u_b:B.tex,u_m:mask.tex,u_rect:FXR.rect});return d}):B;
    if(n.type==='in'&&sock==='out')r2=inT;
    else if(ngOutKind(g,r).startsWith('value')){const v2=ngValOf(e,g,r);r2=v2===undefined?null:ngFill(name(id+'_'+sock+'_fill'),ngFillColor(v2),w,h)} // a value in an image socket fills the picture
    else if(n.type==='out')r2=ev(n.inp.in);
    else if(ngIsIo(n)){const inp=ngInput(g,sock);r2=inp&&inp.type==='layer'?ngKept(name(id+'_'+sock),[FXR.root,ngLayerSig(e,g,inp)],k=>ngLayerImg(e,inp,w,h,k)):null}
    else if(n.type==='reroute')r2=ev(n.inp.in);
    else if(n.type==='frame')r2=null;
    else if(kmNgBypass(g,n))r2=ev(n.inp[NODE_TYPES[n.type].ins[0]]);
    else if(n.type==='blend'){const A=ev(n.inp.a),B=ev(n.inp.b);if(A&&B){const mix=mask?1:(ngVal(e,n,'amount',g)??100)/100,bl=BLEND_INDEX[ngVal(e,n,'blend',g)]||0;
      r2=ngKept(name(n.id),['blend',mix,bl,rev(A),rev(B)],k=>{const d=target(k,w,h);pass('shell',d,{u_in:A.tex,u_b:B.tex,u_amount:mix,u_blend:{i:bl}});return d});r2=masked(A,r2)}else r2=A||B}
    else if(T2.draw)r2=T2.draw(ngDrawCtx(null,e,g,n,sock,ev,name,rev,w,h))||null
    else if(RENDERERS[n.type]){const num=T2.numKey; // no picture in Image but one on its numbers: its own number is the picture
      const src=ev(n.inp.in)||(num&&!n.inp.in?ngImgLink(g,n,num)?ev(n.vin[num]):ngFill(name(id+'_num'),ngFillColor(ngVal(e,n,num,g)),w,h):null);
      if(src)r2=masked(src,ngDrawEffect(e,g,n,src,ev,rev,name(n.id),w,h,res,!!mask))}
    busy.delete(r);return memo[r]=r2};
  let r;try{FXR.layer=FXR.rect;ngNow={e,g,ev,rev};r=(g.view&&ev(g.view))||ev(outN.id)}finally{ngNow=was}if(!r||r===inT)return inT;
  const out=target(outKey,w,h);pass('shell',out,{u_in:inT.tex,u_b:r.tex,u_amount:amount,u_blend:{i:g.view?0:BLEND_INDEX[v.blend]||0}});return out}
RENDERERS.effect_nodes=ngRender;
function ngKey(effect){
  const graph=ngExpanded(ngOf(effect),true);
  if(!graph)return '';
  // Editing the layout of the graph does not change its pixels.
  const nodes=graph.nodes.map(({x,y,compact,onlyInput,fold,tidy,closed,keys,...data})=>data);
  const solo=[...kmNgSolo];
  return [nodes,graph.inputs,ngLayerSig(effect,graph),solo,graph.view,graph.nodes.some(n=>n.type==='scene_time')?T:0];
}
// Only root graphs can be assigned to a clip. A project with just nested
// groups still needs its first root. Later effects wait for an explicit choice.
function ngIsRoot(g){return !g.outputs}
function ngAttach(inst){
  if(inst.effect!=='effect_nodes'||ngOf(inst)||NG.some(ngIsRoot))return;
  inst.values.graph=ngNew().id;
}
// ---------- the graph picker: ONE component, in Properties and at the top of the Nodes panel (Magnus) ----------
// o: {g:()=>graph, pick(g), users:()=>count, single() (click the count), pin() (Nodes panel only)}
// how many places use a graph: ONE round badge everywhere (Magnus), never text beside the name. run = a click makes a single-user copy
function ngCountEl(n,run){const u=el(run?'button':'span','ng-count');u.textContent=n;u.dataset.tip=run?'Used in '+n+' places: make a copy only for this one':'Used in '+n+(n===1?' place':' places');
  if(run){u.setAttribute('aria-label','Make single user');for(const t of ['mousedown','pointerdown'])u.addEventListener(t,ev=>ev.stopPropagation());u.addEventListener('click',ev=>{ev.stopPropagation();run()})}return u}
function ngPickerEl(o0){const o={...o0};for(const k of ['pick','newG','single'])if(o0[k])o[k]=(...a)=>AppHistory.group(null,()=>o0[k](...a.map(x=>typeof x==='function'?x():x))); // a new or copied graph and its use = one step
  const row=el('div','ngpick'),g=o.g();
  const choose=!g&&NG.some(ngIsRoot);
  const b=el('button','ngsel'+(g?'':' ng-empty'));b.innerHTML=`<span class="ngn"></span>${ICON.chev}`;{const s=b.querySelector('.ngn');s.textContent=g?g.name:'None';if(g)InlineName.mark(s,'graph',g.id)}b.dataset.tip='Effect Nodes';b.setAttribute('aria-label','Effect Nodes');
  b.addEventListener('mousedown',ev=>ev.stopPropagation());b.addEventListener('click',ev=>{ev.stopPropagation();const r=b.getBoundingClientRect();ngDrop(o,r.left,r.bottom+4,r.width)});
  if(g){
    const name=b.querySelector('.ngn');
    name.addEventListener('click',ev=>{ev.stopPropagation();InlineName.open('graph',g.id,{at:[ev.clientX,ev.clientY]})});
    name.title='Rename · use the arrow to switch graphs';
  }else if(choose){
    b.querySelector('.ngn').textContent='Select Effect Nodes';
    b.setAttribute('aria-label','Select Effect Nodes');
  }else{
    b.querySelector('.ngn').textContent='+  New';
    b.querySelector('.ngn').onclick=e=>{e.stopPropagation();o.newG?o.newG():o.pick(()=>ngNew())};
  }
  row.append(b);
  const n=g&&o.users?o.users():0;if(n>1)row.append(ngCountEl(n,()=>o.single()));
  const ib=(cmd,tip,fn,on)=>{const x=el('button','ngib'+(on?' on':''),cmdIcon(cmd)||'');x.dataset.tip=tip;x.setAttribute('aria-label',tip);x.addEventListener('mousedown',ev=>ev.stopPropagation());x.addEventListener('click',ev=>{ev.stopPropagation();fn()});row.append(x)};
  if(g||choose)ib('nodes.new_graph','New Effect Nodes',()=>o.newG?o.newG():o.pick(()=>ngNew()));
  if(g)ib('nodes.duplicate_graph','Duplicate Effect Nodes',()=>o.pick(()=>ngClone(g)));
  if(o.pin)ib('nodes.pin',ngPin?'Unpin':'Pin these Effect Nodes',o.pin,!!ngPin);
  return row}
// names in Effect Nodes: a graph or group, its inputs, outputs and frames (rename.js). A rename is a step like any other edit.
var ngDropClose=()=>{closeMenu();document.querySelectorAll('.ngdrop').forEach(x=>x.remove())};
function ngRenamed(g,label,o,v,key='name'){const before=JSON.stringify(g);o[key]=v;ngRecord(g,before,label);
  ngHeadSig='';dirty=true;ngDraw(true);panelBuild();tlRender(true)}
InlineName.kind('graph',{obj:id=>ngById(id),get:id=>ngById(id)?.name??null,set:(id,v)=>{const g=ngById(id);if(g)ngRenamed(g,g.outputs?'rename group':'rename Effect Nodes',g,v)},start:()=>ngDropClose()}); // the first press opened the list
var ngNamed=(id,list)=>{const [gid,x]=id.split('/'),g=ngById(gid);return {g,x:g&&g[list]?.find(o=>o.id===x)}};
InlineName.kind('input',{obj:id=>ngNamed(id,'inputs').x,get:id=>ngNamed(id,'inputs').x?.name??null,set:(id,v)=>{const {g,x}=ngNamed(id,'inputs');if(x)ngRenamed(g,'rename input',x,v)}});
InlineName.kind('output',{obj:id=>ngNamed(id,'outputs').x,get:id=>ngNamed(id,'outputs').x?.name??null,set:(id,v)=>{const {g,x}=ngNamed(id,'outputs');if(x)ngRenamed(g,'rename output',x,v)}});
var ngNameEl=(type,id,text)=>{const s=el('span');s.textContent=text;return InlineName.mark(s,type,id)};
InlineName.kind('frame',{orig:()=>'Frame',get:id=>{const {x}=ngNamed(id,'nodes');return x?x.label||'Frame':null},set:(id,v)=>{const {g,x}=ngNamed(id,'nodes');if(x)ngRenamed(g,'rename frame',x,v,'label')}});
function ngPicker(e){return ngPickerEl({g:()=>ngOf(e),pick:g=>{pChange('use Effect Nodes',()=>{e.values.graph=g.id},true);ngShow()},
  users:()=>ngUsers(ngOf(e)),single:()=>{const c=ngClone(ngOf(e));pChange('make single user',()=>{e.values.graph=c.id},true);ngShow()}})}
// the searchable list (Blender's data-block menu): type to filter, pick a graph, or right-click a graph to delete it
function ngDrop(o,x,y,w){const cur=o.g();ngSearchMenu(x,y,w,'Search Effect Nodes',()=>NG.filter(g=>ngIsRoot(g)||o.pin).map(g=>{const n=ngUsers(g);
  return {label:g.name,count:n,cur:cur===g,act:()=>o.pick(g),del:()=>ngDeleteGraph(g),ctx:ev=>openMenu(ev.clientX,ev.clientY,[{label:'Save to library',action:()=>ngLibrarySave(g)},{label:g.outputs?'Delete group':'Delete Effect Nodes',action:()=>ngDeleteGraph(g)}])}}).concat(
    ngLibraryRest().filter(x=>!x.graphs[0].outputs||o.pin).map(x=>({label:x.name,note:'Library',act:()=>o.pick(()=>ngLibraryLoad(x,g=>ngLib('add from library',g))),del:()=>ngLibraryDrop(x),ctx:ev=>openMenu(ev.clientX,ev.clientY,[{label:'Remove from library',action:()=>ngLibraryDrop(x)}])}))))}
function ngDeleteGraph(g){
  if(!g||!NG.includes(g))return false;
  const users=ngInstances().filter(x=>x.e.values.graph===g.id);
  const groups=ngGroupUsers(g);
  if(users.length||groups.length){
    const names=[...users.map(x=>x.L.name),...groups.map(x=>x.parent.name)];
    if(!confirm('Delete “'+g.name+'” from '+names.length+' places?\n'+names.join(', ')+
      (groups.length?'\nGroups will be unpacked to keep their result.':'\nThis removes the effect from these layers.')))return false;
  }
  AppHistory.group('delete Effect Nodes',()=>{
    const states=[...new Set(users.map(x=>x.L))].map(L=>({L,from:{fx:JSON.stringify(L.effects)}}));
    for(const {L,e} of users)L.effects=L.effects.filter(x=>x!==e);
    for(const s of states)s.to={fx:JSON.stringify(s.L.effects)};
    pushMulti(states,'delete Effect Nodes');
    for(const {parent,node} of groups){const before=JSON.stringify(parent);ngUnpack(parent,node);ngRecord(parent,before,'unpack group')}
    ngLib('delete Effect Nodes',null,g);
  });
  if(ngPin===g.id)ngPin=null;
  if(ngCur===g.id)ngCur=null;
  ngHeadSig='';dirty=true;panelBuild();ngDraw(true);tlRender(true);return true;
}
// items() gives every row; what is typed filters them here (src/match.js)
function ngSearchMenu(x,y,w,ph,items){closeMenu();document.querySelectorAll('.ngdrop').forEach(b=>b.remove());const box=el('div','menu c-menu ngdrop');box.style.minWidth=Math.max(220,w)+'px';
  const inp=el('input','ngq');inp.spellcheck=false;inp.placeholder='Search';inp.setAttribute('aria-label',ph);const list=el('div','ngl');box.append(inp,list);
  const close=()=>{box.remove();removeEventListener('pointerdown',out,true)};const out=ev=>{if(!box.contains(ev.target))close()};
  const draw=()=>{list.innerHTML='';for(const it of SearchMatch.list(inp.value,items())){const b=el('button','mi'+(it.cur?' cur':''));b.innerHTML='<span></span>';b.firstChild.textContent=it.label;
    if(it.note)b.append(el('span','ng-note',it.note));if(it.count)b.append(ngCountEl(it.count));
    b.addEventListener('click',()=>{close();it.act()});if(it.del){
      b._del=it.del;
      const del=el('span','ng-delete','×');del.title='Delete '+it.label;
      del.addEventListener('click',e=>{e.stopPropagation();if(it.del())draw()});b.append(del);
    }if(it.ctx)b.addEventListener('contextmenu',ev=>{ev.preventDefault();ev.stopPropagation();close();it.ctx(ev)});list.append(b)}};
  inp.addEventListener('input',draw);inp.addEventListener('keydown',ev=>{ev.stopPropagation();if(ev.code==='KeyX'&&!ev.ctrlKey&&!ev.altKey&&!ev.metaKey){const h=list.querySelector('.mi:hover');if(h&&h._del){ev.preventDefault();if(h._del())draw();return}}if(ev.key==='Escape')close();if(ev.key==='Enter'){const f=list.querySelector('.mi');if(f)f.click()}});
  document.body.append(box);draw();box.style.left=Math.min(x,innerWidth-box.offsetWidth-8)+'px';box.style.top=Math.min(y,innerHeight-box.offsetHeight-8)+'px';inp.focus();
  setTimeout(()=>addEventListener('pointerdown',out,true),0)}
function ngBody(e,body){body.append(ngPicker(e));
  for(const p of SHELL_PARAMS)body.append(paramRow(e,p)); // Mix + Blend first, like every effect
  const g=ngOf(e);if(!g||!g.inputs.some(i=>!i.hide))return;body.append(el('div','subhead','Inputs'));
  ngSecBody(g,e,body,(inp,only)=>{const p=ngInpParam(inp),label=inp.name;
    const ctx={p,inst:e,label,get:()=>ngInVal(e,inp),base:()=>inp.def,
      set:v=>{e.values[p.id]=v;panelRefresh();dirty=true},begin:pBegin,commit:()=>pCommit(label),
      change:v=>pChange(label,()=>{e.values[p.id]=v}),
      reset:()=>pChange('reset '+label,()=>{e.values[p.id]=structuredClone(inp.def)})};
    if(only)return ctx;
    const kg=p.type==='number'?'fx.'+e.uid+'.'+p.id:null;if(kg)fxKReg(kg,label);
    const r=makeRow(label,inp.tip||'',[ctx],{editKey:e.uid+'.'+p.id,kg});if(e.values[p.id]!==undefined&&JSON.stringify(e.values[p.id])!==JSON.stringify(inp.def))r.classList.add('own');if(p.type==='number'&&(ctx.get()<p.min||ctx.get()>p.hardMax)){
      r.classList.add('ng-range-warning');r.title='Outside the new range. Edit or reset to bring it into range.';
    }
    InlineName.mark(r.querySelector('.plabel').children[1],'input',g.id+'/'+inp.id);return r})}
// ---------- the Nodes panel ----------
var ngHost=el('div','');ngHost.id='nodesHost';ngHost.innerHTML='<div class="ng-view"><div class="ng-world"><svg class="ng-links"></svg></div></div><div class="ng-side"><div class="ng-sh">Inputs</div><div class="ng-ins"></div></div>';
document.getElementById('hold').append(ngHost); // CreateEditors.nodes is set where the canvas script lists its editors (patch_nodes.py)
var ngView=ngHost.querySelector('.ng-view'),ngWorld=ngHost.querySelector('.ng-world'),ngSvg=ngHost.querySelector('.ng-links'),ngIns=ngHost.querySelector('.ng-ins');
var ngCam={x:40,y:120,z:1},ngSel=new Set(),ngCur=null,ngPin=null,ngSide=(()=>{try{return localStorage.getItem('create.proto.nodes.side')!=='0'}catch(e){return true}})(),ngSig='';
// which graph the panel shows (Magnus): the selected layer's Effect Nodes, unless the panel is PINNED to a graph; else the last shown
function ngSelectedEffect(){
  const effects=sel?.effects||[];
  return effects.find(x=>x.uid===P.selected&&x.effect==='effect_nodes')||
    effects.find(x=>x.effect==='effect_nodes');
}
function ngRootTarget(){
  if(ngPin){const g=ngById(ngPin);if(g){const e=sel&&sel.effects.find(x=>x.effect==='effect_nodes'&&x.values.graph===g.id);return {e:e||null,g}}ngPin=null}
  const e=ngSelectedEffect();if(e&&ngOf(e))return {e,g:ngOf(e)};
  const g=!sel&&ngCur&&ngById(ngCur);return g&&!g.outputs?{e:null,g}:null}
function ngShow(){const t=ngTarget();if(t)ngCur=ngRootTarget().g.id;if(window.CreateShowEditor)CreateShowEditor('nodes');ngDraw(true)}
// One edit of a graph = one step in the app's history (history.js). It remembers where the panel was, so undo and redo
// show the graph or group they change. The step swaps with the graph it finds: before <-> after.
function ngAt(){const t=ngTarget();return t&&{id:t.g.id,comp:COMPS[compCur]?.id,sel:layers.filter(isSel).map(L=>L.uid),L:sel?.uid,fx:P.selected,root:ngRootTarget().g.id,path:ngPath.map(x=>({...x}))}}
function ngReveal(at){if(!at||ngTarget()?.g.id===at.id)return;
  if(at.comp)compShow(at.comp);
  const ls=layers.filter(L=>at.sel.includes(L.uid));selList(ls,false);sel=ls.find(L=>L.uid===at.L)||ls.at(-1)||null;if(sel)P.selected=at.fx;
  if(ngPin)ngPin=at.root; // a pinned panel stays pinned, on the graph the step belongs to
  ngCur=at.root;ngPath=at.path.map(x=>({...x}));ngHeadSig=''}
function ngRecord(graph,before,label){
  if(before!==JSON.stringify(graph))ngKeysTouch(graph,before); // a changed value may be keyed (nodekeys.js)
  if(before===JSON.stringify(graph))return;
  const at=ngAt();let state=before;
  AppHistory.push({label,run(){
    ngReveal(at);
    const now=JSON.stringify(graph),restored=JSON.parse(state);state=now;
    for(const key of Object.keys(graph))if(!Object.hasOwn(restored,key))delete graph[key];
    Object.assign(graph,restored);
    ngSel=new Set([...ngSel].filter(id=>ngNode(ngTarget()?.g,id)));
    ngKeysEval(T);ngHeadSig='';ngDraw(true);dirty=true;panelBuild();tlRender(true);
  }});
}
function ngEdit(label,fn){
  const target=ngTarget();
  if(!target)return;
  // the step holds every graph fn changes, adds to NG or takes out of it, not only the one in the panel
  AppHistory.group(label,()=>{const list=[...NG],was=[...new Set([target.g,...NG])].map(g=>[g,JSON.stringify(g)]);
    fn(target.g);
    const now=[...NG];if(now.length!==list.length||now.some((g,i)=>g!==list[i]))AppHistory.push({label,run:k=>{NG.splice(0,NG.length,...(k==='from'?list:now));ngHeadSig=''}});
    for(const [g,before] of was)ngRecord(g,before,label)});
  ngDraw(true);dirty=true;panelBuild();
}
var NG_W=188;
// sockets: kind 'out' (data-n = 'out' or an input id), 'in' (an image input), 'v' (a value row, data-n = param id)
function ngSockPos(n,kind,name){
  if(n.type==='reroute')return [n.x+7,n.y+7];
  const el2=ngWorld.querySelector(`[data-id="${n.id}"] .ng-sock[data-k="${kind}"][data-n="${name}"]`);if(!el2)return [n.x,n.y];
  const r=el2.getBoundingClientRect(),w=ngWorld.getBoundingClientRect();return [(r.left+r.width/2-w.left)/ngCam.z,(r.top+r.height/2-w.top)/ngCam.z]}
function ngApplyCam(){ngGridPaint();ngWorld.style.transform=`translate(${ngCam.x}px,${ngCam.y}px) scale(${ngCam.z})`}
var ngLinks=[],ngHot=null,ngLastG=null; // the drawn links (for hit tests: insert on a noodle, knife), the one lit while a node is dragged over it
var ngSock=(kind,name,cls)=>{const s=el('i','ng-sock '+cls);s.dataset.k=kind;s.dataset.n=name;return s};
// the value fields shown on the nodes: they follow a drag and the playhead. A graph / ramp (wide) redraws only for its own edit or a new picture
var ngFields=[],ngDefField=null;
function ngFieldsRefresh(own){if(!ngHost.isConnected)return;const ver=sel?sel.uid+':'+sel.srcVer:'';
  for(const f of ngFields)if(!f.wide||f===own||f.ver!==ver){f.ver=ver;f.update()}
  if(ngDefField)ngDefField()}
function ngDraw(force,draft){const t=ngTarget();const g=draft||t?.g;
  const sig=g?JSON.stringify([ngView.clientWidth,ngView.clientHeight,g.id,g.nodes.map(n=>n.keys?{...n,values:{...n.values,...Object.fromEntries(Object.keys(n.keys).map(k=>[k,0]))}}:n)/* keyed values follow the playhead in their fields */,g.inputs,g.outputs,g.sections,[...ngSel],t.e&&t.e.uid,t.e&&t.e.values,ngSide,ngHot&&[ngHot.to,ngHot.k]]):'none';if(!force&&sig===ngSig)return;ngSig=sig;
  ngHost.classList.toggle('noside',!ngSide);
  for(const x of [...ngWorld.querySelectorAll('.ng-node,.ng-frame')])x.remove();ngSvg.innerHTML='';ngIns.innerHTML='';ngLinks=[];ngFields=[];ngDefField=null;
  if(!g){ngOutsDraw(null);ngIns.parentElement.querySelector('.ng-details')?.remove();return}
  for(const n of g.nodes.filter(n=>n.type==='frame'))ngWorld.insertBefore(ngFrameEl(g,n),ngSvg);
  for(const n of g.nodes){const T2=ngSpec(n);if(!T2||n.type==='frame')continue;
    if(n.type==='reroute'){const d=el('div','ng-node ng-rr ng-hd'+(ngSel.has(n.id)?' sel':''));d.dataset.id=n.id;d.style.left=n.x+'px';d.style.top=n.y+'px';d.append(ngSock('in','in','in'),ngSock('out','out','out'));ngWorld.append(d);continue}
    const d=el('div','ng-node'+(ngSel.has(n.id)?' sel':'')+(n.type==='in'||n.type==='out'?' io':''));d.dataset.id=n.id;d.style.left=n.x+'px';d.style.top=n.y+'px';
    const hd=el('div','ng-hd');const ic=el('span','ng-ico');ic.innerHTML=cmdIcon(n.type==='blend'?'nodes.add_blend':T2.icon||'effect.'+n.type)||'';
    const nm=el('span','ng-nm');if(n.group&&ngById(n.group))nm.append(ngNameEl('graph',n.group,T2.label));else nm.textContent=T2.label;hd.append(ic,nm);
    if(T2.out&&(n.type!=='in'||ngPicShown(g,n)))hd.append(ngSock('out','out','out'+(ngOutKind(g,n.id).startsWith('value')?' val':'')));
    if(ngIsShown(g,n)){const eye=el('button','ng-eye',cmdIcon('nodes.show'));eye.dataset.tip='End showing this node';eye.onpointerdown=ev=>ev.stopPropagation();eye.onclick=()=>ngShowEnd();nm.after(eye);d.classList.add('shown')}
    d.append(hd);
    if(ngIsIo(n))for(const inp of ngVisibleInputs(g,n)){const r=el('div','ng-in ng-io');const l=el('span');l.textContent=l.title=inp.name;InlineName.mark(l,'input',g.id+'/'+inp.id);
      r.addEventListener('contextmenu',event=>{
        event.preventDefault();
        event.stopPropagation();
        openMenu(event.clientX,event.clientY,[
          {label:'Copy as single input',action:()=>ngEdit('copy input',graph=>
            ngInputView(graph,inp,n.x+ngWOf(n)+48,n.y))},
          ...ngInputMenu(n)
        ]);
      });
      r.append(l,ngSock('out',inp.id,'out'+(inp.type==='layer'?'':' val')));d.append(r)}
    if(ngIsIo(n)){
      const measure=document.createElement('canvas').getContext('2d');
      measure.font=getComputedStyle(ngIns).font||'13px sans-serif';
      d.style.width=Math.ceil(Math.max(113,...ngVisibleInputs(g,n).map(i=>measure.measureText(i.name).width+40)))+'px';
    }
    if(ngIsIo(n)&&!ngTidyInputs(n))d.append(ngNewSockRow('out'));
    if(n.group)ngGroupRows(n,d,hd);
    if(T2.outs)for(const port of T2.outs(n)){const r=el('div','ng-in ng-io'),l=el('span');l.textContent=port.name;r.append(l,ngSock('out',port.id,'out'+(ngOutKind(g,n.id+':'+port.id).startsWith('value')?' val':'')));d.append(r)}
    // Magnus: the main image stream is straight. The first image input sits on the header, level with the image output
    const ngTop=(k,name)=>{const sk=ngSock('in',k,'in');if(name)sk.title=name;hd.prepend(sk)};
    if(n.type==='out'&&g.outputs){
      const main=g.outputs.find(port=>!port.kind.startsWith('value'));
      for(const port of g.outputs){
        if(port===main){ngTop(port.id,port.name);continue}
        const row=el('div','ng-in');
        row.append(ngSock('in',port.id,'in'+(port.kind.startsWith('value')?' val':'')),ngNameEl('output',g.id+'/'+port.id,port.name));
        d.append(row);
      }
      d.append(ngNewSockRow('in'));
    }else for(const [i,k] of T2.ins.entries()){if(i===0){ngTop(k,(T2.inLabel||NODE_IN_LABEL)[k]);continue}const r=el('div','ng-in');r.append(ngSock('in',k,'in'));const lb=(T2.inLabel||NODE_IN_LABEL)[k];if(lb){r.append(n.group?ngNameEl('input',n.group+'/'+k,lb):Object.assign(el('span'),{textContent:lb}))}d.append(r)}
    const child=n.group&&ngById(n.group);let sec=null; // a group's sections fold on the node too
    const params=nodeParams(n),rowOf=p=>p.row?params.filter(q=>q.row===p.row):[p]; // values that share a row (nodetransform.js)
    for(const p of params){const own1=rowOf(p);if(own1[0]!==p)continue;const lr=own1.every(q=>n.vin[q.id]),xf=p.row&&ngXfRow(t.e,n,g,p.row);
      const mk=(q,x)=>{const lr=n.vin[q.id],ctx={p:x?x.p:q,label:x?lbl('param.'+x.p.id):p.ngName||lbl('param.'+q.id),get:x?x.get:()=>ngVal(t.e,n,q.id,g)??q.default,base:x?x.base:()=>q.default,
        set:v=>{if(lr)return;if(x)x.set(v);else n.values[q.id]=v;ngFieldsRefresh(field);dirty=true},begin:()=>{if(!ctx._f)ctx._f=JSON.stringify(g)},
        commit:()=>{if(ctx._f){ngRecord(g,ctx._f,ctx.label);ctx._f=null}ngDraw(true);panelBuild()},
        change:v=>{if(lr)return;ngEdit(ctx.label,()=>{if(x)x.set(v);else n.values[q.id]=v})},
        reset:()=>{if(lr)return;ngEdit('reset '+ctx.label,()=>{if(x)x.set(x.base());else n.values[q.id]=structuredClone(q.default)})}};return ctx};
      const ctxs=xf?xf.fields.map(x=>mk(params.find(q=>q.id===x.pid),x)):[mk(p)],ctx=ctxs[0];
      const n0=live.length,keyOf=q=>ngCanKey(q)&&!n.vin[q.id]&&!draft?ngKeyId(g,n,q.id):null,kgs=own1.map(keyOf),kg=kgs.find(Boolean)||null;own1.forEach((q,i)=>{if(kgs[i])KLABEL[kgs[i]]=q.ngName||lbl('param.'+q.id)});
      const r=makeRow(xf?lbl('param.'+p.row):ctx.label,p.ngTip||'',ctxs,xf?{kgs:xf.fields.map(x=>kgs[own1.findIndex(q=>q.id===x.pid)]),link:xf.link}:kg?{kg}:{}),ups=live.splice(n0),field={wide:r.classList.contains('pwide'),ver:sel?sel.uid+':'+sel.srcVer:'',update:()=>ups.forEach(f=>f())};ngFields.push(field);r.classList.add('ng-p');if(lr)r.classList.add('ng-x');if(lr){r.classList.add('ng-lock');if(p.type==='number'&&!p.one&&ngImgLink(g,n,p.id))r.classList.add('ng-pic');for(const c of r.children)c.inert=true}r.dataset.pid=p.id;
      const own=n.group&&ngById(n.group)?.inputs.find(x=>x.pid===p.id); // a group's value: its name is the group input's
      if(own){let lab=r.querySelector('.plabel');
        if(lr){const plain=lab.cloneNode(true);plain.inert=false;lab.replaceWith(plain);lab=plain} // linked: the name can be changed, the value can't be dragged
        InlineName.mark(lab.children[1],'input',n.group+'/'+own.id)}
      if(T2.off?.(n).includes(p.id))r.classList.add('ng-off');
      if(xf&&!lr)xf.fields.forEach((x,i)=>{if(n.vin[x.pid]){const c=r.querySelectorAll('.nf')[i];r.classList.add('ng-x');c.inert=true;c.classList.add('ng-locked')}});
      if(p.type!=='curves'&&p.type!=='ramp')own1.forEach((q,i)=>{const s=ngSock('v',q.id,'in val');if(own1.length>1){s.style.top=(own1.length>2?100*(i+1)/(own1.length+1):28+44*i)+'%';s.title=lbl('param.'+q.id)}r.append(s)});
      const each=kgs.filter(Boolean),all=(label,fn)=>each.length>1?AppHistory.group(label,()=>each.forEach(fn)):each.forEach(fn);
      r.addEventListener('contextmenu',ev=>{ev.preventDefault();ev.stopPropagation();openMenu(ev.clientX,ev.clientY,[...(kg?[{label:'Add keyframe',kbd:'I',disabled:each.every(k=>keyAt(null,k,T)),action:()=>all('keyframe',k=>keyGroup(null,k,true))},{label:'Delete keyframe',disabled:!each.some(k=>keyAt(null,k,T)),action:()=>all('delete keyframe',k=>keyGroup(null,k,false))},{label:'Clear keyframes',disabled:!each.some(k=>animated(null,k)),action:()=>all('clear keyframes',k=>clearKeys(null,k))},'sep']:[]),
        ...own1.map(q=>{const of=own1.length>1?' '+lbl('param.'+q.id):'';return n.vin[q.id]?{label:'Unlink'+of,action:()=>ngEdit('unlink',()=>{delete n.vin[q.id]})}:{label:'Expose'+of,action:()=>ngEdit('expose',g2=>ngExpose(g2,n,q))}})])});
      if(child&&p.ngSec){if(sec?.id!==p.ngSec){sec=ngSecOnNode(child,n,p.ngSec);d.append(sec.el)}if(sec.add(r,p,ctx,lr))continue}
      d.append(r)}
    d.addEventListener('contextmenu',ev=>{if(ev.defaultPrevented)return;ev.preventDefault();ev.stopPropagation();if(ngEatMenu)return;if(!ngSel.has(n.id)){ngSel=new Set([n.id]);ngDraw(true)}ngNodeMenu(ev.clientX,ev.clientY,n)});
    ngNodeShape(g,n,d);ngWorld.append(d)}
  // links: image links (inp) and value links (vin), from an output socket to an input socket
  ngApplyCam();
  const link=(r,n,kind,k)=>{const [aid,sock]=ngRef(r),a=ngNode(g,aid);if(!a)return;const A=ngSockPos(a,'out',sock),B=ngSockPos(n,kind,k);
    const p=document.createElementNS('http://www.w3.org/2000/svg','path');const route=ngRoute(A,B);p.setAttribute('d',route.path);p.dataset.to=n.id;p.dataset.k=k;if(ngOutKind(g,r)!=='image'&&(kind==='v'||ngOutKind(g,r)!=='any'))p.classList.add('val');
    const L2={from:r,to:n.id,kind,k,path:p,points:route.points,pts:route.points};if(ngHot&&ngHot.to===L2.to&&ngHot.k===k&&ngHot.kind===kind)p.classList.add('hot');ngLinks.push(L2);ngSvg.append(p)};
  for(const n of g.nodes){for(const k in n.inp)link(n.inp[k],n,'in',k);for(const k in n.vin)link(n.vin[k],n,'v',k)}
  ngSideDraw(g);if(g.id!==ngLastG&&ngView.clientWidth){ngLastG=g.id;requestAnimationFrame(ngFrame)}} // a graph shown for the first time is framed
// the Inputs list (Properties order): drag to reorder, double-click renames, the field = the input's default, right-click = menu
function ngSideDraw(g){ngInputDetails(g);ngOutsDraw(g);ngSecList(g,x=>{const r=el('div','ng-inrow'+(x.sec?' in-sec':'')+(x.hide?' hid':''));r.dataset.id=x.id;const nm=el('span','ng-inn');nm.textContent=x.name;InlineName.mark(nm,'input',g.id+'/'+x.id);r.append(nm);
    if(x.type==='layer'){const s=el('span','ng-ins-src');s.textContent=x.mode==='source'?'Layer source':'Layer';r.append(s)}
    r.classList.toggle('cur',ngPickedInput===x.id);
    r.addEventListener('click',()=>{ngPickedInput=x.id;ngInputDetails(g)});
    r.addEventListener('contextmenu',ev=>{ev.preventDefault();openMenu(ev.clientX,ev.clientY,[
      ...(x.type==='layer'?[{label:'Layer as in comp',checked:x.mode!=='source',action:()=>ngEdit('layer input',()=>{x.mode='comp'})},{label:'Layer source',checked:x.mode==='source',action:()=>ngEdit('layer input',()=>{x.mode='source'})},'sep']:[]),
      {label:'Add as input node',action:()=>ngEdit('add input node',graph=>{
        const bounds=ngView.getBoundingClientRect();
        ngInputView(graph,x,(bounds.width/2-ngCam.x)/ngCam.z-56,(bounds.height/2-ngCam.y)/ngCam.z);
      })},
      {label:'Rename…',action:()=>InlineName.open('input',g.id+'/'+x.id,{el:nm})},
      {label:'Hide in Properties',checked:!!x.hide,action:()=>ngEdit('hide input',()=>{if(x.hide)delete x.hide;else x.hide=true})},
      {label:'New section',action:()=>ngNewSection(x.id)},
      {label:'Delete input',action:()=>ngEdit('delete input',g2=>ngInputDelete(g2,x.id))}])});
    // drag the row: sort the list, or carry it out onto the canvas = an input node there
    r.addEventListener('pointerdown',ev=>{if(ev.target.closest('.ng-indef,input,button'))return;
      sortDrag(ev,{key:x.id,items:()=>[...ngIns.children].filter(n=>n.dataset.id).map(n=>({key:n.dataset.id,els:[n]})),box:()=>ngIns.parentNode,
        drop:order=>ngEdit('reorder inputs',g2=>ngSecOrder(g2,order)),
        out:{label:x.name,over:e2=>ngView.contains(document.elementFromPoint(e2.clientX,e2.clientY)),
          drop:e2=>{const [wx,wy]=ngWorldAt(e2);ngEdit('place input',graph=>ngInputView(graph,graph.inputs.find(q=>q.id===x.id),wx-56,wy-24))}}})});
    ngIns.append(r)})}
function ngInputDelete(g,id){const old=ngInput(g,id);for(const {node} of ngGroupUsers(g)){delete node.inp[id];delete node.vin[old.pid];delete node.values[old.pid]}for(const node of g.nodes)if(node.onlyInput===id)delete node.onlyInput;g.inputs=g.inputs.filter(x=>x.id!==id);for(const n of g.nodes){for(const k in n.vin)if(ngIsIo(ngRefNode(g,n.vin[k])||{})&&ngRef(n.vin[k])[1]===id)delete n.vin[k];for(const k in n.inp)if(ngIsIo(ngRefNode(g,n.inp[k])||{})&&ngRef(n.inp[k])[1]===id)delete n.inp[k]}}
// expose a value = a new input (named and ranged after the value) on the Inputs node (a full one if there is one), linked to it
function ngInputsNode(g,near){let io=g.nodes.find(n=>ngIsIo(n)&&!ngTidyInputs(n))||g.nodes.find(ngIsIo);if(!io)io=ngNewNode(g,'in',(near?near.x:0)-260,near?near.y:0);return io}
function ngNewInput(g,o){if(o.p?.row){o={...o,p:{...o.p}};delete o.p.row} // a field out of a shared row stands alone as an input
  g.iN=(g.iN||0)+1;const inp={id:'i'+g.iN,pid:'i_'+g.id+'_'+g.iN,...o};let nm=inp.name,k=2;while(g.inputs.some(x=>x.name===nm))nm=inp.name+' '+k++;inp.name=nm;g.inputs.push(inp);ngPickedInput=inp.id;return inp}
function ngPlaceOutlet(graph,node,kind,key,input,point){
  const view=ngInputView(graph,input,point[0]-112,point[1]-32);
  const map=kind==='v'?node.vin:node.inp;
  map[key]=view.id+':'+input.id;
  ngDraw(true);
  const y=node.y+ngPortOffset(node,kind,key)-ngPortOffset(view,'out',input.id);
  if(Math.abs(view.y-y)*ngCam.z<16)view.y=y;
}
function ngExpose(g,n,p,point){const inp=ngNewInput(g,{name:lbl('param.'+p.id),type:p.type,p:{...p},def:ngVal(null,n,p.id,g)});
  if(point)ngPlaceOutlet(g,n,'v',p.id,inp,point);
  else n.vin[p.id]=ngInputsNode(g,n).id+':'+inp.id;
  return inp;
}
function ngNodeMenu(x,y,node){
  const items=node?.group?[...ngGroupActions(node),'sep']:node&&ngIsIo(node)?[...ngInputMenu(node),'sep']:[];
  if(node&&ngTarget()?.g.outputs&&!ngIsIo(node)&&node.type!=='out')items.push({label:'Separate from group',action:ngSeparate});
  for(const id of ['nodes.pull_out','nodes.arrange','nodes.add_frame']){
    const command=COMMANDS.find(c=>c.id===id);
    if(command)items.push({label:command.name,action:command.run});
  }
  openMenu(x,y,items);
}
ngView.addEventListener('dblclick',event=>{
  if(event.target.closest('.ng-node,.ng-fhd')||!ngTarget())return;
  const point=ngWorldAt(event);
  const link=ngLinkAt(ngTarget().g,point,{type:'reroute'});
  if(link)ngEdit('add reroute',graph=>{
    ngSel.clear();
    ngRerouteAt(graph,link,point);
  });
});
// pointer: drag a node by its header (moves every selected node), drag from a socket to link, wheel zooms, MMB pans
ngView.addEventListener('pointerdown',ev=>{if(ngDragging)return;const t=ngTarget();if(!t)return;const g=t.g;
  if(ev.button===1){ev.preventDefault();const x0=ev.clientX,y0=ev.clientY,c0={...ngCam};const mv=e2=>{ngCam.x=c0.x+e2.clientX-x0;ngCam.y=c0.y+e2.clientY-y0;ngApplyCam()};
    const up=()=>{removeEventListener('pointermove',mv);removeEventListener('pointerup',up)};addEventListener('pointermove',mv);addEventListener('pointerup',up);return}
  if(ev.button===2&&(ev.ctrlKey||ev.shiftKey)){ngCutLine(ev,g,ev.ctrlKey?'cut':'reroute');return} // nodetools.js (Magnus: approved keys)
  if(ev.button!==0)return;
  const sock=ev.target.closest('.ng-sock')||(!ev.target.closest('input,button,.nf,.dd,.ng-rr')&&ngSnapSocket(ev,g,()=>true)?.socket);if(sock){ngSockDrag(ev,g,sock);return}
  if(ngFramePointer(ev,g))return; // nodetools.js: a frame's title moves it with its nodes, its corner resizes it
  const nd=ev.target.closest('.ng-node');
  if(nd&&ev.target.closest('.ng-hd')){ev.preventDefault();const id=nd.dataset.id;if(ev.ctrlKey||ev.shiftKey){ngSel.has(id)?ngSel.delete(id):ngSel.add(id)}else if(!ngSel.has(id))ngSel=new Set([id]);
    ngDraw(true);
    if(!ngSel.has(id))return;
    const moving=g.nodes.filter(n=>ngSel.has(n.id)&&n.type!=='frame');
    const start=moving.map(n=>[n.x,n.y]),before=JSON.stringify(g);
    const one=moving.length===1&&ngCanInsert(g,moving[0])?moving[0]:null;
    const apply=ngMovePlan(ngNode(g,id),moving);
    let moved=false;
    ngGesture(ev,g,event=>{
      const dx=event.clientX-ev.clientX,dy=event.clientY-ev.clientY;
      if(!moved&&Math.hypot(dx,dy)<3)return;
      moved=true;
      apply(dx/ngCam.z,dy/ngCam.z);
      ngPlacementPreview(g,event.altKey?null:one,ngWorldAt(event));
    },ok=>{
      const hot=ngHot;
      ngClearPreview();
      if(!ok)moving.forEach((node,i)=>{[node.x,node.y]=start[i]});
      else if(moved){
        if(hot)ngInsert(g,one,hot);
        ngRecord(g,before,hot?'insert node':'move nodes');
        dirty=true;
        panelBuild();
      }
      ngDraw(true);
    });
    return;
  }
  if(!nd)ngBoxSelect(ev,g)});
var ngWorldAt=e2=>{const w=ngWorld.getBoundingClientRect();return [(e2.clientX-w.left)/ngCam.z,(e2.clientY-w.top)/ngCam.z]};
// drag from a socket. From an output: link it to an input or a value row. From a linked input: pick that link up. From a free
// input: drag back to an output, or drop on the board to search for a source.
function ngSockDrag(ev,g,sock){
  ev.preventDefault();
  ev.stopPropagation();
  const node=ngNode(g,sock.closest('[data-id]').dataset.id);
  const {k:kind,n:key}=sock.dataset;
  const output=(n,name)=>name==='out'?n.id:n.id+':'+name;
  const map=kind==='out'?null:kind==='v'?node.vin:node.inp;
  const from=map?map[key]:output(node,key);
  // Leave the original link intact during preview. Cancel, invalid drops and
  // autosave during a drag must never serialize a half-completed edit.
  const original=map&&from&&ngLinks.find(link=>link.to===node.id&&link.kind===kind&&link.k===key);
  if(original)original.path.classList.add('detached');
  const anchor=original?original.pts[0]:ngSockPos(node,kind,key);
  const path=document.createElementNS(svgNS,'path');
  path.classList.add('live');
  ngSvg.append(path);
  let target=null,highlight=null;
  const accepts=(other,data)=>{
    if(from)return data.k!=='out'&&ngLinkOk(g,from,other,data.k,data.n);
    return data.k==='out'&&ngLinkOk(g,output(other,data.n),node,kind,key);
  };
  function preview(event){
    target?.socket.classList.remove('target');
    target=ngSnapSocket(event,g,accepts);
    target?.socket.classList.add('target');
    highlight?.path.classList.remove('hot');
    highlight=!target&&!original&&from&&!event.altKey?ngLinkAt(g,ngWorldAt(event),{type:'reroute'},from):null;
    highlight?.path.classList.add('hot');
    const point=target?.point||ngWorldAt(event);
    path.setAttribute('d',from?ngRoute(anchor,point).path:ngRoute(point,anchor).path);
  }
  ngGesture(ev,g,event=>{if(Math.hypot(event.clientX-ev.clientX,event.clientY-ev.clientY)>=4)preview(event)},(ok,event)=>{
    if(ok&&Math.hypot(event.clientX-ev.clientX,event.clientY-ev.clientY)>=4)preview(event);
    path.remove();
    highlight?.path.classList.remove('hot');
    target?.socket.classList.remove('target');
    if(original)original.path.classList.remove('detached');
    if(!ok||Math.hypot(event.clientX-ev.clientX,event.clientY-ev.clientY)<4)return;
    if(target){
      const {socket,node:other}=target;
      const data=socket.dataset;
      ngEdit('link',()=>{
        if(original)delete map[key];
        const [to,toKind,toKey,source]=from?[other,data.k,data.n,from]:[node,kind,key,output(other,data.n)];
        const [ref,name]=ngMakePorts(ngTarget().g,source,to,toKind,toKey);
        (toKind==='v'?to.vin:to.inp)[name]=ref;
      });
      return;
    }
    const hit=document.elementFromPoint(event.clientX,event.clientY);
    if(!hit?.closest('.ng-view')||hit.closest('.ng-node,.ng-frame'))return;
    if(key===NG_NEW)return;
    if(original){ngEdit('unlink',()=>{delete map[key]});return}
    const point=ngWorldAt(event);
    ngAddSearch(event,{g,node,kind,key,from,point});
  });
}
var ngImgLink=(g,n,pid,d=0)=>!!n.vin?.[pid]&&ngOutKind(g,n.vin[pid],d+1)==='image';
// what kind of thing flows out of a socket: 'image', 'value:<type>' (number, enum, bool…) or 'any' (an empty reroute)
function ngOutKind(g,r,d=0){const [id,s]=ngRef(r),n=ngNode(g,id);if(!n||d>64)return 'any';
  if(ngIsIo(n)){if(s==='out')return 'image';const inp=ngInput(g,s);return !inp?'any':inp.type==='layer'?'image':'value:'+inp.type}
  if(n.group)return ngOutsOf(ngById(n.group)).find(x=>x.id===s)?.kind||'any';
  if(n.type==='reroute')return n.inp.in?ngOutKind(g,n.inp.in,d+1):'any';
  // a node that makes a number makes a picture once a picture sits on one of its numbers
  const T2=NODE_TYPES[n.type],kind=T2?.kind?.(g,n,s,d)||'image';
  return kind.startsWith('value')&&(T2.draw||RENDERERS[n.type])&&nodeParams(n).some(p=>p.type==='number'&&ngImgLink(g,n,p.id,d))?'image':kind}
// may a go into b? Everything into everything (Magnus): only a curve and a gradient are not numbers
var ngNoNumber=k=>['value:curves','value:ramp','value:text','value:file'].includes(k);
var ngKindFit=(a,b)=>a==='any'||b==='any'||a===b||!ngNoNumber(a)&&!ngNoNumber(b);
// the closer fit, for what links by itself (link selected nodes, drop on a cable) and for what a list shows first
var ngKindNear=(a,b)=>{const c=k=>['value:number','value:bool','value:color'].includes(k);return a==='any'||b==='any'||a===b||c(a)&&(c(b)||b==='image')};
const NG_NEW='+'; // the empty socket that makes a new input or output (nodeedit.js)
function ngInKind(n,k,nm){if(nm===NG_NEW)return 'any';if(n.type==='reroute')return 'any';if(n.type==='out'&&nm!=='in')return ngGraphOfNode(n)?.outputs?.find(x=>x.id===nm)?.kind||'image';if(k==='in')return 'image';const p=nodeParams(n).find(q=>q.id===nm);return p?'value:'+p.type:'any'}
function ngLinkOk(g,r,n,k,nm){
  if(!ngRefNode(g,r))return false;
  const a=ngOutKind(g,r),b=ngInKind(n,k,nm);if(!ngKindFit(a,b))return false;
  const up=(x,seen=new Set())=>{if(!x||seen.has(x.id))return false;if(x===n)return true;seen.add(x.id);return [...Object.values(x.inp),...Object.values(x.vin)].some(q=>up(ngRefNode(g,q),seen))};
  if(up(ngRefNode(g,r)))return false;
  // An unconnected reroute can already feed several typed sockets.
  if(n.type==='reroute'&&a!=='any'){
    const seen=new Set();
    const compatible=source=>{
      if(seen.has(source.id))return true;
      seen.add(source.id);
      for(const consumer of ngConsumers(g,source.id)){
        if(consumer.type==='reroute'){
          if(!compatible(consumer))return false;
          continue;
        }
        for(const [kind,map] of [['in',consumer.inp],['v',consumer.vin]]){
          for(const [name,ref] of Object.entries(map)){
            if(ref===source.id&&!ngKindFit(a,ngInKind(consumer,kind,name)))return false;
          }
        }
      }
      return true;
    };
    return compatible(n);
  }
  return true;
}
ngView.addEventListener('wheel',ev=>{ev.preventDefault();if(ngDragging)return;if(ev.ctrlKey){ngCam.x-=ev.deltaY;ngApplyCam();return} // Ctrl+wheel = sideways (every panel)
  const r=ngView.getBoundingClientRect(),mx=ev.clientX-r.left,my=ev.clientY-r.top,k=ev.deltaY<0?1.1:1/1.1,z=Math.min(3,Math.max(.2,ngCam.z*k));
  ngCam.x=mx-(mx-ngCam.x)*z/ngCam.z;ngCam.y=my-(my-ngCam.y)*z/ngCam.z;ngCam.z=z;ngApplyCam()},{passive:false});
ngView.addEventListener('contextmenu',ev=>{if(ev.target.closest('.ng-node,.ng-frame'))return;ev.preventDefault();if(ngEatMenu||!ngTarget())return;ngNodeMenu(ev.clientX,ev.clientY)});
var ngEatMenu=false;
function ngFrame(){const t=ngTarget();if(!t||!t.g.nodes.length)return;const ns=[...ngWorld.querySelectorAll('.ng-node,.ng-frame')];if(!ns.length)return;
  let x0=1e9,y0=1e9,x1=-1e9,y1=-1e9;for(const d of ns){const n=ngNode(t.g,d.dataset.id);if(!n)continue;x0=Math.min(x0,n.x);y0=Math.min(y0,n.y);x1=Math.max(x1,n.x+d.offsetWidth);y1=Math.max(y1,n.y+d.offsetHeight)}
  const W=ngView.clientWidth,H=ngView.clientHeight,m=40,z=Math.min(1.5,Math.max(.2,Math.min((W-2*m)/(x1-x0),(H-2*m)/(y1-y0))));ngCam={z,x:(W-(x1-x0)*z)/2-x0*z,y:(H-(y1-y0)*z)/2-y0*z};ngApplyCam()}
// adding nodes: search only (Magnus). Over the Nodes panel an effect picked in search becomes a node at the pointer.
// With a node selected the new one goes right after it; put on a noodle it goes into that noodle (nodetools.js).
function ngAddNode(type,num){const t=ngTarget();if(!t){toast('No Effect Nodes');return}
  const vr=ngView.getBoundingClientRect();if(ngView.isConnected&&vr.width&&lastPtr[0]>=vr.left&&lastPtr[0]<=vr.right&&lastPtr[1]>=vr.top&&lastPtr[1]<=vr.bottom){ngGrabNew(t.g,type,num);return} // pointer over the panel: the node follows it (Magnus)
  const r=ngView.getBoundingClientRect(),px=Math.min(Math.max(lastPtr[0],r.left+40),r.right-NG_W),py=Math.min(Math.max(lastPtr[1],r.top+40),r.bottom-80);
  ngEdit('add node',g=>{const n=ngNewNode(g,type,Math.round((px-r.left-ngCam.x)/ngCam.z),Math.round((py-r.top-ngCam.y)/ngCam.z));ngSel=new Set([n.id]);const mp=EFFECTS[type]&&EFFECTS[type].main&&nodeParams(n).find(q=>q.id===EFFECTS[type].main);if(mp&&num!=null)n.values[mp.id]=clamp(num,mp.min,mp.hardMax); // "blur 80" in search
    if(type==='frame'||type==='in')return;
    const prev=g.nodes.find(x=>x.id!==n.id&&ngSelPrev.has(x.id)&&NODE_TYPES[x.type].out&&ngOutKind(g,x.id)==='image');
    if(prev&&NODE_TYPES[type].ins.length){const k=NODE_TYPES[type].ins[0];
      for(const o of g.nodes)if(o!==n)for(const kk in o.inp)if(o.inp[kk]===prev.id)o.inp[kk]=n.id;
      n.inp[k]=prev.id;n.x=ngGridUp(prev.x+ngWOf(prev)+60);ngDraw(true);n.y=ngFeedY(g,prev.id,n,'in',k);ngMakeRoom(g,n);return}
    ngDraw(true);const hot=ngCanInsert(g,n)&&ngLinkAt(g,[n.x+20,n.y+12],n);if(hot)ngInsert(g,n,hot)})}
var ngSelPrev=new Set(),ngSearchOver=false;
addEventListener('keydown',e=>{if((e.ctrlKey||e.metaKey)&&e.code==='Space'&&!e.repeat){const at=document.elementFromPoint(lastPtr[0],lastPtr[1]);ngSearchOver=!!(at&&at.closest('#nodesHost'));ngSelPrev=new Set(ngSel)}},true);
function ngSearchHook(it){if(!ngSearchOver||it.kind!=='effect'||!NODE_TYPES[it.id])return false;ngAddNode(it.id,it.num);return true}
COMMANDS.push({id:'nodes.add_blend',name:'Add Blend node',aliases:['blend','merge','mix','combine','node','nodes'],run:()=>{ngSelPrev=new Set(ngSel);ngAddNode('blend')}},
  {id:'nodes.show',name:'Show Effect Nodes',aliases:['nodes','graph','effect nodes','node editor'],run:ngShow});
// keys over the Nodes panel: X removes selected nodes (Input/Output stay) and joins the chain around them, F = frame all nodes, N = the Inputs side panel
addEventListener('keydown',e=>{const at=document.elementFromPoint(lastPtr[0],lastPtr[1]);if(!at||!at.closest('#nodesHost'))return;
  if(e.target.closest&&e.target.closest('input,textarea,[contenteditable]'))return;const plain=!e.ctrlKey&&!e.metaKey&&!e.altKey&&!e.shiftKey;
  if(ngDragging||srch)return;
  if(plain&&e.code==='KeyX'){e.preventDefault();e.stopImmediatePropagation();ngDeletePicked();return}
  if(plain&&e.code==='KeyF'){e.preventDefault();e.stopImmediatePropagation();ngFrame();return}
},true);
function toggleNodeInputs(){
  ngSide=!ngSide;
  try{localStorage.setItem('create.proto.nodes.side',ngSide?'1':'0')}catch{}
  ngDraw(true);
}
requestAnimationFrame(function ngLoop(){requestAnimationFrame(ngLoop);if(ngDragging||!ngHost.isConnected||document.body.classList.contains('scrubbing'))return;const a=document.activeElement;if(a&&ngHost.contains(a)&&a.matches('input'))return;ngDraw(false);if(ngPicNew){ngPicNew=false;ngFieldsRefresh()}}); // never rebuild under a drag or typing
// a value of any effect instance as the keys see it (an input that was never changed reads its default)
function fxVal(e,pid){if(e.effect==='effect_nodes'&&e.values[pid]===undefined){const g=ngOf(e),inp=g&&g.inputs.find(x=>x.pid===pid);if(inp)return inp.def}return e.values[pid]}
