// A group is a project graph. Its input IDs and output keys survive renaming,
// sorting and single-user copies. Only the instance owns parameter values.
NODE_TYPES.group={label:'Group',ins:[],out:false,icon:'nodes.add_inputs'};
var ngPath=[];
// A whole Nodes can stand inside another one, like a group (Magnus 2026-12-22). It is the same graph, so an edit
// lands everywhere. Its layer picture is then an ordinary image input ('src') and its result one image output ('in').
var ngOutsOf=g=>g?.outputs||(g?[{id:'in',kind:'image',name:'Image'}]:[]);
function ngSpec(n){
  if(n.type!=='group')return NODE_TYPES[n.type]?.spec?.(n)||NODE_TYPES[n.type]; // spec = its sockets depend on the node (Repeat)
  const child=ngById(n.group);
  if(!child)return NODE_TYPES.group;
  const images=child.inputs.filter(x=>x.type==='layer');
  return {...NODE_TYPES.group,label:child.name,ins:[...(child.outputs?[]:['src']),...images.map(x=>x.id)],
    inLabel:{src:'Image',...Object.fromEntries(images.map(x=>[x.id,x.name]))},
    params:()=>child.inputs.filter(x=>x.type!=='layer').map(ngInpParam)};
}
// every output of a node as link references
var ngOutRefs=(g,n)=>ngIsIo(n)?[...(ngPicShown(g,n)?[n.id]:[]),...ngVisibleInputs(g,n).map(i=>n.id+':'+i.id)]:n.group?ngOutsOf(ngById(n.group)).map(o=>n.id+':'+o.id):ngSpec(n)?.outs?ngSpec(n).outs(n).map(o=>n.id+':'+o.id):ngSpec(n)?.out?[n.id]:[];
function ngGroupUsers(g){
  return NG.flatMap(parent=>parent.nodes.filter(n=>n.group===g.id).map(node=>({parent,node})));
}
function ngContains(g,id,seen=new Set()){
  if(!g||seen.has(g.id))return false;
  seen.add(g.id);
  return g.id===id||g.nodes.some(n=>n.group&&ngContains(ngById(n.group),id,seen));
}
function ngGroupNode(g,child,x,y){
  if(ngContains(child,g.id))throw Error('Recursive node group');
  const n=ngNewNode(g,'group',x,y);
  n.group=child.id;
  for(const p of nodeParams(n))n.values[p.id]=structuredClone(p.default);
  return n;
}
function ngEnter(n){
  const parent=ngTarget()?.g,child=ngById(n.group);
  if(!child||!parent||!parent.nodes.includes(n)||ngContains(child,parent.id))return;
  ngPath.push({parent:parent.id,node:n.id,child:child.id});
  ngSel.clear();ngHeadSig='';ngDraw(true);
}
function ngLeave(i=ngPath.length-1){
  const step=ngPath[i];if(!step)return;
  ngPath.length=i;ngSel=new Set([step.node]);ngHeadSig='';ngDraw(true);
}
function ngTarget(){
  const root=ngRootTarget();
  let g=root?.g;
  for(let i=0;i<ngPath.length;i++){
    const step=ngPath[i],child=ngById(step.child);
    if(!child||g?.id!==step.parent||ngNode(g,step.node)?.group!==child.id){
      ngPath.length=i;ngSel.clear();break;
    }
    g=child;
  }
  return ngPath.length?{g,e:null}:root;
}
function ngEachWire(nodes,fn){
  for(const n of nodes)for(const map of [n.inp,n.vin])
    for(const [key,ref] of Object.entries(map))if(ref)fn(n,map,key,ref);
}
function ngMakeGroup(){
  const g=ngTarget()?.g;if(!g)return;
  const members=ngZonePairs(g,g.nodes.filter(n=>ngSel.has(n.id)&&!['in','out'].includes(n.type)));
  if(!members.length)return toast('Select nodes to group');
  const inside=new Set(members);
  // A path leaving and returning to this selection would form a cycle.
  if(members.some(n=>ngConsumers(g,n.id).some(c=>!inside.has(c)&&
    [...ngDownstream(g,c)].some(x=>inside.has(x)))))return toast('Include the nodes between your selections');
  const x=Math.min(...members.map(n=>n.x)),y=Math.min(...members.map(n=>n.y));
  const right=Math.max(...members.map(n=>n.x+ngWOf(n)));
  const child={id:'g'+(++ngN),name:ngFreeName('Group'),outputs:[],nodes:structuredClone(members),inputs:[],nN:g.nN,iN:0};
  const io=ngNewNode(child,'in',x-256,y),out=ngNewNode(child,'out',right+96,y);
  const incoming=new Map(),outgoing=new Map();
  ngEachWire(child.nodes,(n,map,key,ref)=>{
    if(inside.has(ngRefNode(g,ref)))return;
    // One input per source and kind of socket: a colour can feed a picture and a value at the same time.
    const image=map===n.inp&&(n.type!=='reroute'||!ngOutKind(g,ref).startsWith('value')),port=(image?'in ':'v ')+ref;
    if(!incoming.has(port)){
      const src=ngRefNode(g,ref);
      const p=image?{id:'layer',type:'layer'}:nodeParams(n).find(p=>p.id===key)||{...ngMNum('value',0),type:ngOutKind(g,ref).slice(6)};
      const name=(ngIsIo(src)&&ngInput(g,ngRef(ref)[1])?.name)||(
        p.type==='layer'?'Image':lbl('param.'+p.id));
      incoming.set(port,ngNewInput(child,{name:name||'Input',type:p.type,p:{...p},def:n.values[key]??p.default??null}));
    }
    map[key]=io.id+':'+incoming.get(port).id;
  });
  function expose(ref){
    if(!outgoing.has(ref)){
      const id='o'+(outgoing.size+1),kind=ngOutKind(g,ref);
      child.outputs.push({id,kind,name:(kind==='image'?'Image':'Value')+' '+(outgoing.size+1)});
      out.inp[id]=ref;outgoing.set(ref,id);
    }
    return outgoing.get(ref);
  }
  const remaining=g.nodes.filter(n=>!inside.has(n));
  ngEachWire(remaining,(n,map,key,ref)=>{if(inside.has(ngRefNode(g,ref)))expose(ref)});
  if(!outgoing.size)for(const n of members){
    if(ngConsumers(g,n.id).length)continue;
    for(const ref of ngOutRefs(g,n))expose(ref);
  }
  let instance;
  ngEdit('group nodes',()=>{
    ngLib('group nodes',child);ngDrvFollow(g.id,child.id,new Map(members.map(n=>[n.id,n.id])),child.nodes);
    instance=ngGroupNode(g,child,x,y);
    for(const [port,input] of incoming){
      const ref=port.slice(port.indexOf(' ')+1);
      if(input.type==='layer')instance.inp[input.id]=ref;
      else instance.vin[input.pid]=ref;
    }
    ngEachWire(remaining,(n,map,key,ref)=>{
      if(outgoing.has(ref))map[key]=instance.id+':'+outgoing.get(ref);
    });
    g.nodes=[...remaining,instance];
  });
  ngEnter(instance);
}
// an input's own value on the value it drives inside: through the same conversion as a link
function ngCarry(input,v,node,key){const p=nodeParams(node).find(p=>p.id===key);return p?ngConv(ngFlow(v,ngInpP(input)),p):v}
// Inline by reference substitution, shared by rendering and Unpack.
// Prefix render IDs so two instances never write into the same GPU target.
function ngUnpack(g,n,render=false,extra=[]){
  const child=ngById(n.group);if(!child)return;
  const body=child.nodes.filter(x=>!['out','in'].includes(x.type));
  const copies=structuredClone([...body,...extra]),ids=new Map();
  const dx=n.x-Math.min(n.x,...body.map(x=>x.x)),dy=n.y-Math.min(n.y,...body.map(x=>x.y));
  for(const c of copies){
    const id=render?n.id+'_'+c.id:'n'+(++g.nN);
    if(render){c._src=child.id+':'+c.id;c._in=[...(n._in||[]),n._src||g.id+':'+n.id]}
    ids.set(c.id,id);c.id=id;c.x+=dx;c.y+=dy;
  }
  if(!render)ngAddrMove(copies,child.id,g.id,ids);
  const resolve=ref=>{
    const [id,s]=ngRef(ref);
    if(s==='out'&&ngNode(child,id)?.type==='in')return n.inp.src; // a Nodes used as a group: its layer picture
    if(ids.has(id))return ids.get(id)+(s==='out'?'':':'+s);
    const input=ngInput(child,s);
    return input&&(input.type==='layer'?n.inp[s]:n.vin[input.pid]);
  };
  ngEachWire(copies,(c,map,key,ref)=>{
    const next=resolve(ref);
    if(next)map[key]=next;
    else{
      const input=ngInput(child,ngRef(ref)[1]);
      if(input&&input.type!=='layer')c.values[key]=ngCarry(input,n.values[input.pid]??input.def,c,key);
      delete map[key];
    }
  });
  const out=child.nodes.find(c=>c.type==='out');
  ngEachWire(g.nodes,(c,map,key,ref)=>{
    const [id,s]=ngRef(ref);if(id!==n.id)return;
    const next=n.muted?Object.values(n.inp)[0]:resolve(out?.inp[s]);
    if(next)map[key]=next;else delete map[key];
  });
  g.nodes.splice(g.nodes.indexOf(n),1,...copies);
  return copies;
}
// view: also carry the node that is shown in the viewer (nodeutils.js); g.view = the node to look at
function ngExpanded(graph,view=false){
  const shown=view&&graph&&ngShown?.root===graph.id?ngShown:null;
  const pics=view&&graph?ngPicProbes(graph):[];
  if(!shown&&!pics.length&&!graph?.nodes.some(n=>n.group))return graph;
  const g={...graph,nodes:structuredClone(graph.nodes)};
  const probe=shown&&{id:'view',type:'reroute',x:0,y:0,values:{},inp:{in:shown.ref},vin:{}},at=shown?.path.join('_');
  if(probe)pics.push({at,node:probe}); // hidden reroutes after a node: the one in the viewer, and one for each small picture (nodelook.js)
  const here=at=>pics.filter(p=>p.at===at).map(p=>structuredClone(p.node));
  g.nodes.push(...here(''));
  function expand(n,stack){
    if(!n.group||stack.includes(n.group)||!ngById(n.group))return;
    for(const c of ngUnpack(g,n,true,here(n.id)))expand(c,[...stack,n.group]);
  }
  for(const n of [...g.nodes])expand(n,[g.id]);
  const seen=shown&&g.nodes.find(n=>n.id===(at?at+'_':'')+'view');
  if(seen?.inp.in&&ngRefNode(g,seen.inp.in))g.view=seen.id;
  return g;
}
function ngSingleUser(n){ngEdit('make single user',()=>{n.group=ngClone(ngById(n.group)).id})}
function ngGroupActions(n){
  return [{label:'Edit group',kbd:'Tab',action:()=>ngEnter(n)},
    {label:'Rename…',action:()=>InlineName.open('graph',n.group,{within:`.ng-node[data-id="${n.id}"]`})},...InlineName.numberItem('graph'),
    {label:'Make single user',disabled:ngUsers(ngById(n.group))<2,action:()=>ngSingleUser(n)},
    {label:'Ungroup',kbd:'Ctrl+Alt+G',action:ngUngroup},
    ...(ngSel.size>1&&ngSel.has(n.id)?[{cmd:'nodes.insert_group'}]:[]),
    {label:'Save to library',action:()=>ngLibrarySave(ngById(n.group))}];
}

// Only offer automatic insertion when a compatible path exists from one
// boundary port to another. Other outputs and other branches stay untouched.
function ngGroupRoute(n,kind){
  const group=ngById(n.group);
  if(!group)return null;
  const output=ngOutsOf(group).find(p=>p.kind===kind);
  const input=!group.outputs&&kind==='image'?{id:'src'}:group.inputs.find(p=>(p.type==='layer'?'image':'value:'+p.type)===kind);
  if(!input||!output)return null;
  return {field:kind==='image'?'inp':'vin',key:kind==='image'?input.id:input.pid,ref:n.id+':'+output.id};
}
