// ---------- nodes in and out of a group that exists, and the library of groups for every project (Magnus 2026-12-22) ----------
var ngUp=(g,n,seen=new Set())=>{for(const r of ngRefs(n)){const a=ngRefNode(g,r);if(a&&!seen.has(a)){seen.add(a);ngUp(g,a,seen)}}return seen};
var ngBox=ns=>({x:Math.min(...ns.map(n=>n.x)),y:Math.min(...ns.map(n=>n.y)),r:Math.max(...ns.map(n=>n.x+ngWOf(n)))});
// copies of nodes in another graph, with new ids. map(ref) = the reference there, for links between the copies
function ngCopyInto(to,nodes,from){
  const ids=new Map(),copies=structuredClone(nodes);
  for(const c of copies){const id='n'+(to.nN=(to.nN||0)+1);ids.set(c.id,id);c.id=id}
  ngDrvFollow(from.id,to.id,ids,copies);
  return {copies,has:ref=>ids.has(ngRef(ref)[0]),map:ref=>{const [id,s]=ngRef(ref);return ids.get(id)+(s==='out'?'':':'+s)}};
}
// Insert into group: the other selected nodes move into the selected group. What linked them to the group becomes links
// inside it, what linked them to the rest becomes inputs and outputs. A socket that is freed is used again.
function ngInsertIntoGroup(){
  const g=ngTarget()?.g;if(!g||ngDragging)return;
  const inst=[...ngSel].reverse().map(id=>ngNode(g,id)).find(n=>n?.group),child=inst&&ngById(inst.group);
  const members=ngZonePairs(g,ngPicked(g).filter(n=>n!==inst&&!['in','out'].includes(n.type))),inside=new Set(members);
  if(!child||!members.length)return toast('Select nodes and the group they go into');
  if(members.some(n=>n.group&&ngContains(ngById(n.group),child.id)))return toast('A group cannot contain itself');
  const all=new Set([inst,...members]);
  if(g.nodes.some(o=>!all.has(o)&&[...ngUp(g,o)].some(x=>all.has(x))&&[...all].some(x=>ngUp(g,x).has(o))))return toast('Include the nodes between your selections');
  const sole=ngUsers(child)===1,out=child.nodes.find(n=>n.type==='out');
  const outside=[];ngEachWire(g.nodes,(n,map,key,ref)=>{if(!all.has(n)&&inside.has(ngRefNode(g,ref))&&!outside.includes(ref))outside.push(ref)});
  const used=id=>g.nodes.some(n=>!all.has(n)&&ngRefs(n).includes(inst.id+':'+id));
  const freeOut=sole?ngOutsOf(child).filter(o=>!used(o.id)):[];
  if(!child.outputs&&outside.length>freeOut.length)return toast('Nodes has one output');
  ngEdit('insert into group',()=>{
    const body=child.nodes.filter(n=>!ngIsIo(n)&&n.type!=='out'),box=body.length?ngBox(body):{x:0,y:0,r:0};
    const {copies,has,map:to}=ngCopyInto(child,members,g);
    for(const c of copies){c.x=c.x<inst.x?box.x-(inst.x-c.x):box.r+Math.max(40,c.x-inst.x-ngWOf(inst));c.y=box.y+c.y-inst.y}
    // the sockets of the group a member feeds: inside, the member itself
    const freeIn=[];
    const swap=(test,ref)=>ngEachWire(child.nodes,(n,map,key,r)=>{if(test(r))map[key]=ref});
    const isSrc=r=>{const [id,s]=ngRef(r);return s==='out'&&ngNode(child,id)?.type==='in'};
    const isInput=id=>r=>ngRef(r)[1]===id&&ngIsIo(ngRefNode(child,r)||{});
    for(const input of [...(child.outputs?[]:[{id:'src',type:'layer'}]),...child.inputs]){
      const map=input.type==='layer'?inst.inp:inst.vin,key=input.type==='layer'?input.id:input.pid,ref=map[key];
      if(!ref||!has(ref))continue;
      swap(input.id==='src'?isSrc:isInput(input.id),to(ref));delete map[key];
      if(sole||input.id==='src')freeIn.push(input);
    }
    const inner=Object.fromEntries(ngOutsOf(child).map(o=>[o.id,out?.inp[o.id]])),made=new Map();
    child.nodes.push(...copies);
    ngEachWire(copies,(c,map,key,ref)=>{
      if(has(ref)){map[key]=to(ref);return}
      if(ngRef(ref)[0]===inst.id){const r=inner[ngRef(ref)[1]];if(r)map[key]=r;else delete map[key];return}
      const image=map===c.inp&&!ngOutKind(g,ref).startsWith('value'),k=(image?'in ':'v ')+ref;
      if(!made.has(k)){
        const i=image?freeIn.findIndex(x=>x.type==='layer'):-1,p=!image&&(nodeParams(c).find(q=>q.id===key)||ngMNum('value',0));
        const input=i>=0?freeIn.splice(i,1)[0]:ngNewInput(child,image?{name:'Image',type:'layer',p:{id:'layer',type:'layer'},def:null,mode:'comp'}:
          {name:p.ngName||lbl('param.'+p.id)||'Value',type:p.type,p:{...p},def:structuredClone(c.values[key]??p.default??null)});
        if(image)inst.inp[input.id]=ref;else{inst.vin[input.pid]=ref;inst.values[input.pid]=structuredClone(input.def)}
        made.set(k,input.id==='src'?child.nodes.find(n=>n.type==='in').id:ngInputsNode(child).id+':'+input.id);
      }
      map[key]=made.get(k);
    });
    for(const ref of outside){
      const kind=ngOutKind(g,ref),i=freeOut.findIndex(o=>o.kind===kind),port=i>=0?freeOut.splice(i,1)[0]:ngOutputAdd(child,kind);
      out.inp[port.id]=to(ref);
      ngEachWire(g.nodes,(n,map,key,r)=>{if(!all.has(n)&&r===ref)map[key]=inst.id+':'+port.id});
    }
    if(child.outputs)for(const o of freeOut)if(child.outputs.length>1)ngOutputDelete(child,o.id);
    for(const x of freeIn)if(x.id!=='src')ngInputDelete(child,x.id);
    const box2=ngBox(child.nodes.filter(n=>!ngIsIo(n)&&n.type!=='out'));
    for(const n of child.nodes)if(ngIsIo(n)&&!n.onlyInput)n.x=Math.min(n.x,box2.x-256);else if(n.type==='out')n.x=Math.max(n.x,box2.r+96);
    g.nodes=g.nodes.filter(n=>!inside.has(n));ngSel=new Set([inst.id]);
  });
}
// Separate from group: the selected nodes move out, beside the group, in every place the group is used, so no picture changes.
function ngSeparate(){
  const g=ngTarget()?.g;if(!g||ngDragging)return;
  const users=g.outputs?ngGroupUsers(g):[],members=ngZonePairs(g,ngPicked(g).filter(n=>!['in','out'].includes(n.type))),inside=new Set(members);
  if(!users.length)return toast('Open a group first');
  if(!members.length)return toast('Select nodes to separate');
  const rest=n=>n&&!inside.has(n)&&!ngIsIo(n)&&n.type!=='out',fed=n=>[...ngUp(g,n)].some(rest);
  if(g.nodes.some(n=>rest(n)&&[...ngUp(g,n)].some(m=>inside.has(m)&&fed(m))))return toast('Nodes between others cannot be separated');
  let back=null;
  ngEdit('separate from group',()=>{
    const out=g.nodes.find(n=>n.type==='out'),before=new Set(g.inputs.filter(i=>g.nodes.some(n=>ngRefs(n).some(r=>ngRef(r)[1]===i.id))).map(i=>i.id));
    const outs=new Map(),ins=new Map(),gone=new Map();
    for(const [o,ref] of Object.entries(out.inp))if(inside.has(ngRefNode(g,ref)))gone.set(o,ref);
    ngEachWire(members,(n,map,key,ref)=>{ // what they take from the rest = an output
      if(!rest(ngRefNode(g,ref))||outs.has(ref))return;
      const have=Object.keys(out.inp).find(o=>out.inp[o]===ref),id=have||ngOutputAdd(g,ngOutKind(g,ref)==='any'?'image':ngOutKind(g,ref)).id;
      out.inp[id]=ref;outs.set(ref,id);
    });
    ngEachWire(g.nodes.filter(rest),(n,map,key,ref)=>{ // what they give the rest = an input
      if(!inside.has(ngRefNode(g,ref)))return;
      const image=map===n.inp&&!ngOutKind(g,ref).startsWith('value'),k=(image?'in ':'v ')+ref;
      if(!ins.has(k)){const p=!image&&(nodeParams(n).find(q=>q.id===key)||ngMNum('value',0));
        ins.set(k,ngNewInput(g,image?{name:'Image',type:'layer',p:{id:'layer',type:'layer'},def:null,mode:'comp'}:{name:p.ngName||lbl('param.'+p.id)||'Value',type:p.type,p:{...p},def:structuredClone(n.values[key]??p.default??null)}))}
      map[key]=ngInputsNode(g).id+':'+ins.get(k).id;
    });
    const box=ngBox(members),after=members.some(fed)||!ins.size&&g.nodes.some(rest);
    for(const {parent,node:inst} of users){
      const {copies,has,map:to}=ngCopyInto(parent,members,g);
      for(const c of copies){c.x=after?inst.x+ngWOf(inst)+64+c.x-box.x:inst.x-64-(box.r-c.x);c.y=inst.y+c.y-box.y}
      ngEachWire(copies,(c,map,key,ref)=>{
        if(has(ref)){map[key]=to(ref);return}
        if(outs.has(ref)){map[key]=inst.id+':'+outs.get(ref);return}
        const input=ngInput(g,ngRef(ref)[1]),link=input&&(input.type==='layer'?inst.inp[input.id]:inst.vin[input.pid]);
        if(link)map[key]=link;else{delete map[key];if(input&&input.type!=='layer'){const to=v=>structuredClone(ngCarry(input,v,c,key));c.values[key]=to(inst.values[input.pid]??input.def);if(inst.keys?.[input.pid])(c.keys=c.keys||{})[key]=inst.keys[input.pid].map(k=>({...structuredClone(k),v:{v:to(k.v.v)}}))}}
      });
      ngEachWire(parent.nodes,(n,map,key,ref)=>{const [id,s]=ngRef(ref);if(id===inst.id&&gone.has(s))map[key]=to(gone.get(s))});
      for(const [k,input] of ins){const ref=to(k.slice(k.indexOf(' ')+1));if(input.type==='layer')inst.inp[input.id]=ref;else{inst.vin[input.pid]=ref;inst.values[input.pid]=structuredClone(input.def)}}
      parent.nodes.push(...copies);
      const step=ngPath.at(-1);if(!step||step.parent===parent.id&&step.node===inst.id)back={parent,ids:copies.map(c=>c.id)};
    }
    for(const o of gone.keys())ngOutputDelete(g,o);
    g.nodes=g.nodes.filter(n=>!inside.has(n));
    for(const id of before)if(!g.nodes.some(n=>ngRefs(n).some(r=>ngRef(r)[1]===id)))ngInputDelete(g,id);
    ngSel.clear();
  });
  if(ngPath.length){ngLeave();if(back)ngSel=new Set(back.ids);ngDraw(true)}
}
// ---------- the library: groups and Nodes kept in the app, for every project ----------
// An entry = {id, name, graphs}: the graph first, then the groups inside it. A graph remembers its entry (g.lib), so saving
// it again updates the entry. Adding one copies it into the project; what the project then does to it stays in the project.
var NG_LIB_KEY='create.proto.nodes.library.v1';
var ngLibrary=()=>{try{return JSON.parse(localStorage.getItem(NG_LIB_KEY))||[]}catch(e){return []}};
function ngLibraryPut(list){try{localStorage.setItem(NG_LIB_KEY,JSON.stringify(list));return true}catch(e){toast('The library is full');return false}}
var ngLibraryTarget=()=>{const g=ngTarget()?.g,n=g&&ngSel.size===1&&ngNode(g,[...ngSel][0]);return n?.group?ngById(n.group):g};
function ngLibrarySave(g=ngLibraryTarget()){
  if(!g)return toast('Open or select a group');
  const list=ngLibrary(),graphs=[],go=x=>{if(x&&!graphs.includes(x)){graphs.push(x);for(const n of x.nodes)if(n.group)go(ngById(n.group))}};go(g);
  const old=list.find(e=>e.id===g.lib);
  if(!old)g.lib='l'+Date.now().toString(36)+Math.random().toString(36).slice(2,6);
  const entry={id:g.lib,name:g.name,graphs:structuredClone(graphs)};
  if(ngLibraryPut(old?list.map(e=>e===old?entry:e):[...list,entry]))toast((old?'Updated in library: ':'Saved to library: ')+g.name);
}
// the entries that are not in this project already
var ngLibraryRest=()=>ngLibrary().filter(e=>!NG.some(g=>g.lib===e.id));
function ngLibraryLoad(entry,put=g=>NG.push(g)){
  const graphs=structuredClone(entry.graphs),ids=new Map(graphs.map(g=>[g.id,'g'+(++ngN)]));
  for(const g of graphs){
    g.id=ids.get(g.id);if(NG.some(x=>x.name===g.name))g.name=ngFreeName(g.name.replace(/ \d+$/,''));
    for(const n of g.nodes)if(n.group)n.group=ids.get(n.group);
    for(const [a,b] of ids)ngAddrMove(g.nodes,a,b);
    ngMigrate(g);put(g);
  }
  graphs[0].lib=entry.id;return graphs[0];
}
function ngLibraryDrop(e){
  if(!confirm('Remove “'+e.name+'” from the library?')||!ngLibraryPut(ngLibrary().filter(x=>x.id!==e.id)))return false;
  toast('Removed from library: '+e.name);return true;
}
function ngLibraryRemove(){
  const list=ngLibrary();if(!list.length)return toast('The library is empty');
  ngListSearch(list.map(e=>({kind:'command',id:'nodes.library.'+e.id,name:e.name,caption:e.graphs[0].outputs?'Group':'Nodes',aliases:[],icon:cmdIcon('nodes.group')||'',
    run:()=>ngLibraryDrop(e)})),'Remove from library');
}
ngCmd('nodes.insert_group','Insert into group',['insert','add','move','group','into'],ngInsertIntoGroup);
ngCmd('nodes.separate','Separate from group',['separate','extract','move out','group'],ngSeparate);
ngCmd('nodes.library_save','Save to library',['library','asset','save','group','reuse','project'],()=>ngLibrarySave());
ngCmd('nodes.library_remove','Remove from library',['library','asset','delete','group'],ngLibraryRemove);
