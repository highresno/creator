// ---------- keyframes on the values inside a graph (Magnus 2026-12-22) ----------
// A key inside a graph sits in COMP time and belongs to the graph: every layer that uses it animates the same, at the same
// moment, and moving a clip does not move it. The keys are stored on the node: n.keys = {pid: [{f, v:{v}}]}, the shape of
// L.keys, so copies, groups and graph duplicates carry them.
// Like on a layer (evalAnim), the value at the playhead is written into n.values, so nothing else has to know about keys.
// A value's key group is 'ng.<graph>.<node>.<pid>'. Everything that takes (layer, group) sends such a group to the graph's own
// KEY HOLDER (ngKeyHolder), which stands in for a layer: it has uid and keys, so the timeline's move, scale, delete and undo
// work on it as on any layer, and a key selected under one layer is selected under all of them.
var ngHolders=new Map();
function ngKeyHolder(id){let h=ngHolders.get(id);if(h)return h;
  h={ng:id,uid:'ng:'+id,get name(){return ngById(id)?.name||'Nodes'},
    get drv(){return ngOnNodes(h,'drv')},set drv(all){ngPutOnNodes(h,'drv',all)},get exp(){return ngOnNodes(h,'exp')},set exp(all){ngPutOnNodes(h,'exp',all)}, // nodedrive.js
    get keys(){const g=ngById(id),all={};if(g)for(const n of g.nodes)for(const pid in n.keys)all[n.id+'.'+pid]=n.keys[pid];
      return Object.keys(all).length?new Proxy(all,{set(o,k,a){o[k]=a;ngKeyPut(id,k,a);return true},deleteProperty(o,k){delete o[k];ngKeyPut(id,k,null);return true}}):null},
    set keys(all){const g=ngById(id);if(!g)return;for(const n of g.nodes)delete n.keys;for(const k in all||{})ngKeyPut(id,k,all[k])}};
  ngHolders.set(id,h);return h}
function ngKeyAddr(id,k){const i=k.indexOf('.'),g=ngById(id),n=g&&ngNode(g,k.slice(0,i));return n?{g,n,pid:k.slice(i+1)}:null}
function ngKeyPut(id,k,a){const at=ngKeyAddr(id,k);if(!at)return;const {n,pid}=at;
  if(a)(n.keys=n.keys||{})[pid]=a;else if(n.keys){delete n.keys[pid];if(!Object.keys(n.keys).length)delete n.keys}}
var ngKeyId=(g,n,pid)=>'ng.'+g.id+'.'+n.id+'.'+pid;
// [layer, group] -> [who holds the keys, the group's name there]
function ngKeyOwn(L,g){if(typeof g!=='string'||!g.startsWith('ng.'))return [L,g];const i=g.indexOf('.',3);return [ngKeyHolder(g.slice(3,i)),g.slice(i+1)]}
function ngKeySet(h,k,f){const at=ngKeyAddr(h.ng,k);if(!at)return;const {g,n,pid}=at,v={v:structuredClone(ngRaw(()=>ngVal(null,n,pid,g))??nodeParams(n).find(p=>p.id===pid)?.default)};
  const a=(n.keys=n.keys||{})[pid]=n.keys[pid]||[],old=a.find(x=>x.f===f);if(old)old.v=v;else{a.push({f,v});a.sort((x,y)=>x.f-y.f)}}
function ngKeysEval(f){for(const g of NG)for(const n of g.nodes)for(const pid in n.keys)if(n.keys[pid].length)n.values[pid]=keyValue(n.keys[pid],f).v}
// An edit in a graph, seen by the keys: a keyed value changed on one of its keys changes that key; with auto key on it makes
// one; with auto key off, I keys it (keyNote).
function ngKeysTouch(graph,before){
  const was=JSON.parse(before);
  for(const n of graph.nodes){const o=was.nodes.find(x=>x.id===n.id);if(!o||o.type!==n.type||!n.values)continue;
    for(const p of nodeParams(n)){const a=n.keys?.[p.id]||[];
      if(!canKey(p)||n.vin?.[p.id]||JSON.stringify(o.values?.[p.id]??p.default)===JSON.stringify(n.values[p.id]??p.default))continue;
      if(JSON.stringify(o.keys?.[p.id])!==JSON.stringify(n.keys?.[p.id]))continue; // the edit was about the keys
      const h=ngKeyHolder(graph.id),k=n.id+'.'+p.id;
      if(a.length&&(autoKeyOn||a.some(x=>x.f===T)))ngKeySet(h,k,T);
      else if(!autoKeyOn)keyNoteAdd(h,k)}}}
// the graphs an effect draws: its own, then the groups inside it, each once
function ngGraphsOf(e){const out=new Set(),go=g=>{if(!g||out.has(g))return;out.add(g);for(const n of g.nodes)if(n.group)go(ngById(n.group))};go(ngOf(e));return [...out]}
// the timeline rows of a Nodes effect: every keyed value in its graphs
function ngKeyRows(e){if(e.effect!=='effect_nodes')return [];const out=[];
  for(const g of ngGraphsOf(e))for(const n of g.nodes)if(n.keys||n.exp)for(const p of nodeParams(n))if(n.keys?.[p.id]?.length||n.exp?.[p.id]){const id=ngKeyId(g,n,p.id);KLABEL[id]=p.ngName||lbl('param.'+p.id);out.push(id)}
  return out}
function ngKeyRow(g){const [h,k]=ngKeyOwn(null,g),at=ngKeyAddr(h.ng,k),p=at&&nodeParams(at.n).find(q=>q.id===at.pid);return p?{...at,p,h,k}:null}
var ngKeyUsers=id=>layers.filter(L=>(L.effects||[]).some(e=>e.effect==='effect_nodes'&&ngGraphsOf(e).some(g=>g.id===id)));
// the mark on a row whose keys are shared
function ngKeyMark(g){const [h]=ngKeyOwn(null,g),r=ngKeyRow(g),n=ngKeyUsers(h.ng).length,m=el('span','tl-ico tl-ng');m.innerHTML=cmdIcon('effect.effect_nodes');
  m.dataset.tip=(r?ngNodeName(r.n)+' · '+KLABEL[g]:'Value')+' in '+(ngById(h.ng)?.name||'Nodes')+', shared by '+n+(n===1?' layer':' layers');return m}
var ngCtxN=n=>({uid:n.id,effect:n.type,values:n.values,vin:n.vin}); // what a curve or a ramp needs to know of its node
// the value field on the row: the same value as on the node
function ngKeyFields(id){const r=ngKeyRow(id);if(!r)return [];const {g,n,p,pid}=r;let from=null;
  const ctx={p:{...p,field:true},n:ngCtxN(n),label:KLABEL[id],kg:id,ng:ngAddr(g,n,pid),get:()=>ngRaw(()=>ngVal(null,n,pid,g))??p.default,base:()=>p.default,
    begin:()=>{if(!from)from=JSON.stringify(g)},set:v=>{n.values[pid]=v;dirty=true;panelRefresh()},
    commit:()=>{if(!from)return;const was=from;from=null;ngRecord(g,was,ctx.label);tlRender(true)},
    change:v=>{ctx.begin();ctx.set(v);ctx.commit()},reset:()=>ctx.change(structuredClone(p.default))};
  if(p.type!=='number')return [tlControl(ctx)];const stop=e=>e.stopPropagation();
  const vf=valueFields([ctx]);for(const c of vf.cs)c.el.classList.add('tl-val');vf.el.addEventListener('pointerdown',stop);
  const up=()=>{vf.update();for(const c of vf.cs)c.el.classList.toggle('k',keyAt(null,id,T))};up();tlLive.push(up);return [vf.el]}
