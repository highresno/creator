// ---------- Nodes that work like Geometry Nodes (Magnus 2026-12-22, thread "Match Nodes to Geometry Nodes") ----------
// The outputs of a group (add, delete, sort), the empty socket that makes a new input or output, duplicate / copy / paste,
// fold, hide unused sockets, select all, ungroup, swap node type, link and select linked, double-click to enter and leave.
// ---------- the outputs of a group. Their ids survive renaming and sorting; every parent links to them by id ----------
function ngOutputAdd(g,kind='image'){
  const base=kind==='image'?'Image':'Value';
  let n=1,k=1;
  while(g.outputs.some(o=>o.name===base+' '+n))n++;
  while(g.outputs.some(o=>o.id==='o'+k))k++;
  const port={id:'o'+k,kind,name:base+' '+n};
  g.outputs.push(port);
  return port;
}
function ngOutputDelete(g,id){
  g.outputs=g.outputs.filter(o=>o.id!==id);
  for(const n of g.nodes)if(n.type==='out')delete n.inp[id];
  for(const {parent,node} of ngGroupUsers(g))
    ngEachWire(parent.nodes,(n,map,key,ref)=>{if(ref===node.id+':'+id)delete map[key]});
}
var ngOutsHead=el('div','ng-sh'),ngOuts=el('div','ng-outs');
ngOutsHead.textContent='Outputs';
ngIns.after(ngOutsHead,ngOuts);
function ngOutsDraw(g){
  ngOutsHead.hidden=ngOuts.hidden=!g?.outputs;
  ngOuts.innerHTML='';
  for(const port of g?.outputs||[]){
    const row=el('div','ng-inrow'),name=ngNameEl('output',g.id+'/'+port.id,port.name);
    row.dataset.id=port.id;name.classList.add('ng-inn');row.append(name);
    row.addEventListener('contextmenu',ev=>{
      ev.preventDefault();
      openMenu(ev.clientX,ev.clientY,[
        {label:'Rename…',action:()=>InlineName.open('output',g.id+'/'+port.id,{within:'.ng-outs'})},
        {label:'Delete output',action:()=>ngEdit('delete output',g2=>ngOutputDelete(g2,port.id))}
      ]);
    });
    row.addEventListener('pointerdown',ev=>{
      if(ev.target.closest('input,button'))return;
      sortDrag(ev,{key:port.id,items:()=>[...ngOuts.children].map(n=>({key:n.dataset.id,els:[n]})),box:()=>ngOuts.parentNode,
        drop:order=>ngEdit('reorder outputs',g2=>{g2.outputs=sortApply(g2.outputs,o=>o.id,order)})});
    });
    ngOuts.append(row);
  }
}
// ---------- the empty socket at the end of Inputs and of a group's Output (Blender's Group Input / Group Output) ----------
var ngIsNew=ref=>String(ref).endsWith(':'+NG_NEW);
// A link that starts or ends in an empty socket makes the input or output first. Returns [ref, socket name].
function ngMakePorts(g,ref,node,kind,key){
  if(ngIsNew(ref)){
    const view=ngNode(g,ngRef(ref)[0]),p=kind==='v'&&nodeParams(node).find(q=>q.id===key);
    const number=!p&&ngInKind(node,kind,key).startsWith('value')?ngMNum('value',0):null,q=p||number;
    const input=ngNewInput(g,q?{name:p?p.ngName||lbl('param.'+p.id):'Value',type:q.type,p:{...q},def:structuredClone(p?ngVal(null,node,key,g):0)}:
      {name:'Image',type:'layer',p:{id:'layer',type:'layer'},def:null,mode:'comp'});
    ref=view.id+':'+input.id;
  }
  if(ngZoneType(node)&&key===NG_NEW)key=ngZoneAdd(g,node,ngOutKind(g,ref)).id;
  if(node.type==='out'&&key===NG_NEW)key=ngOutputAdd(g,ngOutKind(g,ref)==='any'?'image':ngOutKind(g,ref)).id;
  return [ref,key];
}
// ---------- a folded node (only its title) and a node without its unused sockets ----------
function ngNodeShape(g,n,d){
  if(!n.fold&&!n.tidy)return;
  const used=new Set();
  ngEachWire(g.nodes,(o,map,key,ref)=>{if(ngRef(ref)[0]===n.id)used.add(ngRef(ref)[1])});
  const linked=s=>s.dataset.k==='out'?used.has(s.dataset.n):!!(s.dataset.k==='v'?n.vin:n.inp)[s.dataset.n];
  if(!n.fold){
    for(const s of d.querySelectorAll('.ng-in .ng-sock,.prow>.ng-sock'))if(!linked(s))([...s.parentElement.querySelectorAll('.ng-sock')].some(linked)?s:s.parentElement).remove(); // a pair stays while one of the two is linked
    for(const row of d.querySelectorAll('.prow'))if(!row.querySelector('.ng-sock'))row.remove();
    return;
  }
  const hd=d.querySelector('.ng-hd'),socks=[...d.querySelectorAll('.ng-sock')].filter(s=>s.dataset.n!==NG_NEW);
  const first=k=>socks.find(s=>s.dataset.k===k);
  const show=socks.filter(s=>linked(s)||s===first('in')||s===first('out'));
  for(const row of [...d.children])if(row!==hd)row.remove();
  for(const side of [show.filter(s=>s.dataset.k!=='out'),show.filter(s=>s.dataset.k==='out')])
    side.forEach((s,i)=>{s.style.top=100*(i+1)/(side.length+1)+'%';hd.append(s)});
  d.classList.add('fold');
}
var ngPicked=g=>g.nodes.filter(n=>ngSel.has(n.id));
// A toggle on several nodes gives them all the SAME state (Magnus): on for all when one is off, else off for all.
function ngToggle(label,types,is,set){
  if(ngDragging||!ngSel.size)return;
  ngEdit(label,g=>{
    const list=ngPicked(g).filter(types),on=!list.every(is);
    for(const n of list)if(is(n)!==on)set(n,on);
  });
}
var ngFlag=key=>[n=>!!n[key],(n,on)=>{if(on)n[key]=true;else delete n[key]}];
var ngFold=()=>ngToggle('fold nodes',n=>!['frame','reroute'].includes(n.type),...ngFlag('fold'));
function ngHideUnused(){
  const [tidy,setTidy]=ngFlag('tidy');
  ngToggle('hide unused sockets',n=>!['frame','reroute','out'].includes(n.type),n=>ngIsIo(n)?ngTidyInputs(n):tidy(n),
    (n,on)=>ngIsIo(n)?ngTidyInputsSet(n,on):setTidy(n,on));
}
function ngSelectAll(){const g=ngTarget()?.g;if(g){ngSel=new Set(g.nodes.map(n=>n.id));ngDraw(true)}}
function ngSelectLinked(){
  const g=ngTarget()?.g;if(!g)return;
  const queue=[...ngSel],seen=new Set(queue);
  while(queue.length){
    const id=queue.pop(),n=ngNode(g,id);if(!n)continue;
    for(const o of [...ngConsumers(g,id).map(c=>c.id),...ngRefs(n).map(r=>ngRef(r)[0])])if(!seen.has(o)){seen.add(o);queue.push(o)}
  }
  ngSel=seen;ngDraw(true);
}
// Link the picked nodes from left to right: the first output that fits the next node's first free socket (Blender's J)
var ngInSocks=n=>[...(n.type==='out'?ngGraphOfNode(n)?.outputs?.map(o=>o.id)||['in']:ngSpec(n)?.ins||[]).map(k=>['in',k]),
  ...nodeParams(n).map(p=>['v',p.id])];
function ngLinkPicked(){
  const g=ngTarget()?.g;if(!g)return;
  if(ngPicked(g).length<2)return toast('Select two or more nodes');
  ngEdit('link nodes',g2=>{
    const list=ngPicked(g2).filter(n=>n.type!=='frame').sort((a,b)=>a.x-b.x);
    for(let i=1;i<list.length;i++){
      const to=list[i],free=ngInSocks(to).filter(([k,key])=>!(k==='v'?to.vin:to.inp)[key]);
      hit:for(const ref of ngOutRefs(g2,list[i-1]))for(const [k,key] of free)
        if(ngKindNear(ngOutKind(g2,ref),ngInKind(to,k,key))&&ngLinkOk(g2,ref,to,k,key)){(k==='v'?to.vin:to.inp)[key]=ref;break hit}
    }
  });
}
// ---------- duplicate, copy, cut, paste. Links between the copied nodes stay, links to the rest are dropped (Blender) ----------
var ngClip=null;
function ngTakePicked(g){
  const ids=new Set(ngZonePairs(g,ngPicked(g).filter(n=>n.type!=='out')).map(n=>n.id));
  for(const f of g.nodes)if(ids.has(f.id)&&f.type==='frame')for(const kid of ngFrameKids(g,f))if(kid.type!=='out')ids.add(kid.id);
  const nodes=structuredClone(g.nodes.filter(n=>ids.has(n.id)));
  ngEachWire(nodes,(n,map,key,ref)=>{if(!ids.has(ngRef(ref)[0]))delete map[key]});
  const used=new Set(nodes.filter(ngIsIo).flatMap(n=>n.onlyInput?[n.onlyInput]:g.inputs.map(i=>i.id)));
  return nodes.length?{graph:g.id,nodes,inputs:structuredClone(g.inputs.filter(i=>used.has(i.id)))}:null;
}
function ngPutNodes(g,take,dx=0,dy=0){
  const ids=new Map(),ports=new Map(),out=[];
  if(take.graph!==g.id)for(const input of take.inputs){ // the same input here (name and type), else a new one
    const {id,pid,...rest}=input,same=g.inputs.find(i=>i.name===input.name&&i.type===input.type);
    ports.set(id,(same||ngNewInput(g,rest)).id);
  }
  for(const source of take.nodes){
    const child=source.group&&ngById(source.group);
    if(source.group&&(!child||ngContains(child,g.id))){toast('A group cannot contain itself');continue}
    const n=structuredClone(source);
    n.id='n'+(g.nN=(g.nN||0)+1);n.x+=dx;n.y+=dy;ids.set(source.id,n.id);
    if(n.onlyInput&&ports.has(n.onlyInput))n.onlyInput=ports.get(n.onlyInput);
    out.push(n);
  }
  ngEachWire(out,(n,map,key,ref)=>{
    const [id,s]=ngRef(ref),to=ids.get(id),from=take.nodes.find(o=>o.id===id);
    if(!to){delete map[key];return}
    map[key]=s==='out'?to:to+':'+(ngIsIo(from)&&ports.get(s)||s);
  });
  ngAddrMove(out,take.graph,g.id,ids);
  g.nodes=[...out.filter(n=>n.type==='frame'),...g.nodes,...out.filter(n=>n.type!=='frame')];
  return out;
}
function ngDuplicate(){
  const g=ngTarget()?.g,take=g&&!ngDragging&&ngTakePicked(g);
  if(take)ngPlace(g,{label:'duplicate nodes',create:draft=>ngPutNodes(draft,take)});
}
function ngCopy(){const g=ngTarget()?.g,take=g&&ngTakePicked(g);if(take)ngClip=take;return !!take}
function ngCut(){if(!ngDragging&&ngCopy())ngDeletePicked('cut nodes')}
function ngPaste(){
  const g=ngTarget()?.g;if(!g||!ngClip||ngDragging)return;
  const x=Math.min(...ngClip.nodes.map(n=>n.x)),y=Math.min(...ngClip.nodes.map(n=>n.y));
  ngPlace(g,{label:'paste nodes',create:(draft,at)=>ngPutNodes(draft,ngClip,at[0]-24-x,at[1]-14-y)});
}
// X: delete and join what is left of the chain (Magnus). Output stays, and one Inputs node
function ngDeletePicked(label='delete nodes'){
  if(!ngSel.size)return;
  ngEdit(label,g=>{
    const list=ngZonePairs(g,ngPicked(g).filter(n=>n.type!=='out')),io=g.nodes.filter(ngIsIo);
    const last=io.every(n=>list.includes(n))&&(io.find(n=>!ngTidyInputs(n))||io[0]);
    const gone=new Set(list.filter(n=>n!==last).map(n=>n.id));
    for(const n of list)if(n.type==='repeat_out')ngZoneDissolve(g,n);
    for(const id of gone)ngDetach(g,ngNode(g,id));
    g.nodes=g.nodes.filter(n=>!gone.has(n.id));ngSel.clear();
  });
}
function ngUngroup(){
  const g=ngTarget()?.g;if(!g||ngDragging||!ngPicked(g).some(n=>n.group))return;
  ngEdit('ungroup',g2=>{const out=[];for(const n of ngPicked(g2).filter(n=>n.group))out.push(...(ngUnpack(g2,n)||[]).map(c=>c.id));ngSel=new Set(out)});
}
// ---------- swap: another type in the same place. Links and values that fit the new type stay ----------
function ngSwap(g,n,type,child){
  const old={...n,outs:ngOutRefs(g,n),ins:ngInSocks(n).filter(([k])=>k==='in').map(([,k])=>n.inp[k])};
  for(const key of ['group','muted','fold','tidy'])if(key==='group'||!old[key])delete n[key];
  n.type=type;if(child)n.group=child.id;
  n.values={};n.inp={};n.vin={};delete n.keys;delete n.items;
  for(const p of nodeParams(n)){
    const same=old.values[p.id]!==undefined&&ngSameParam(old,p);
    n.values[p.id]=structuredClone(same?old.values[p.id]:p.default);
    if(same&&old.keys?.[p.id])(n.keys=n.keys||{})[p.id]=old.keys[p.id];
    if(old.vin[p.id]&&ngLinkOk(g,old.vin[p.id],n,'v',p.id))n.vin[p.id]=old.vin[p.id];
  }
  const images=old.ins.filter(Boolean);
  for(const [k,key] of ngInSocks(n))if(k==='in'&&images.length&&ngLinkOk(g,images[0],n,k,key))n.inp[key]=images.shift();
  const outs=ngOutRefs(g,n);
  ngEachWire(g.nodes,(o,map,key,ref)=>{
    if(ngRef(ref)[0]!==n.id)return;
    delete map[key];
    const next=outs[old.outs.indexOf(ref)]||outs[0];
    if(next&&ngLinkOk(g,next,o,map===o.vin?'v':'in',key))map[key]=next;
  });
}
function ngSameParam(old,p){
  const q=nodeParams({type:old.type,group:old.group,values:old.values}).find(x=>x.id===p.id);
  return !!q&&q.type===p.type&&(p.type!=='enum'||p.options.includes(old.values[p.id]));
}
function ngSwapSearch(){
  const g=ngTarget()?.g;if(!g||ngDragging)return;
  const can=n=>!['in','out','frame','reroute'].includes(n.type)&&!ngZoneType(n);
  if(!ngPicked(g).some(can))return toast('Select a node to swap');
  const items=[],add=(name,caption,icon,type,child)=>items.push({kind:'command',id:'nodes.swap.'+(child?.id||type),name,caption,aliases:EFFECTS[type]?.aliases||[type],
    icon:cmdIcon(icon)||'',run:()=>{if(ngTarget()?.g===g)ngEdit('swap node',g2=>{for(const n of ngPicked(g2).filter(can))ngSwap(g2,n,type,child)})}});
  for(const [type,spec] of Object.entries(NODE_TYPES))if(can({type})&&type!=='group')add(spec.label,'Node',type==='blend'?'nodes.add_blend':spec.icon||'effect.'+type,type);
  for(const child of NG)if(!ngContains(child,g.id))add(child.name,child.outputs?'Group':'Nodes',child.outputs?'nodes.group':'effect.effect_nodes','group',child);
  ngListSearch(items,'Swap to');
}
// ---------- an empty group from Shift+A: an image straight through, ready to fill ----------
function ngEmptyGroup(){
  const child={id:'g'+(++ngN),name:ngFreeName('Group'),outputs:[],nodes:[],inputs:[],nN:0,iN:0};
  const io=ngNewNode(child,'in',0,0),out=ngNewNode(child,'out',416,0);
  const input=ngNewInput(child,{name:'Image',type:'layer',p:{id:'layer',type:'layer'},def:null,mode:'comp'});
  out.inp[ngOutputAdd(child).id]=io.id+':'+input.id;
  NG.push(child);
  return child;
}
// ---------- double-click: a group = go in, the empty board = go out (Blender 5). A name renames, a cable gets a reroute ----------
// Counted here from two presses: the first press redraws the node, so the browser does not always send its own double-click.
var ngPress=null;
ngView.addEventListener('pointerdown',ev=>{
  const p=ngPress,now=performance.now();
  ngPress=ev.button?null:{t:now,x:ev.clientX,y:ev.clientY,g:ngTarget()?.g,
    twice:!!p&&!p.twice&&p.g===ngTarget()?.g&&now-p.t<400&&Math.hypot(ev.clientX-p.x,ev.clientY-p.y)<5};
},true);
ngView.addEventListener('pointerup',ev=>{
  if(!ngPress?.twice||ev.button||Math.hypot(ev.clientX-ngPress.x,ev.clientY-ngPress.y)>4)return;
  if(ev.ctrlKey||ev.shiftKey||ev.altKey||ngDragging)return;
  const at=document.elementFromPoint(ev.clientX,ev.clientY),t=ngTarget();
  if(!t||!at||at.closest('[data-rn],input,button,.prow,.ng-sock,.ng-side'))return;
  const node=at.closest('.ng-node'),n=node&&ngNode(t.g,node.dataset.id);
  if(n){if(n.group)ngEnter(n);else return}
  else if(ngPath.length&&!at.closest('.ng-frame')&&!ngLinkAt(t.g,ngWorldAt(ev),{type:'reroute'}))ngLeave();
  else return;
  ngPress.done=true;
});
// the browser's own double-click that follows must not act in the graph that just opened
ngView.addEventListener('dblclick',ev=>{if(ngPress?.done){ngPress=null;ev.stopImmediatePropagation()}},true);
ngCmd('nodes.link_picked','Link selected nodes',['link','connect','join','wire'],ngLinkPicked);
ngCmd('nodes.select_linked','Select linked nodes',['select','linked','connected','chain'],ngSelectLinked);
