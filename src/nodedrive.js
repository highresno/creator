// ---------- drivers and expressions on the values inside a graph (Magnus 2026-12-22) ----------
// The same drivers (layers.js) and expressions (expr.js) as on a layer. The graph's key holder (nodekeys.js) stands in for the
// layer: uid 'ng:<graph>', and a node is one of its "effects": the value's address is {u:'ng:<graph>', k:'fx.<node>.<param>'}.
// They are stored on the node, n.drv = {param: address} and n.exp = {param: {src, on}}, so copies and groups carry them.
// A driver writes n.values, like a key does. An expression is worked out when the value is read (ngVal), for the layer that is
// drawn: thisLayer is that layer, so one shared graph can behave differently on each. ngRaw reads without expressions.
// node("Blur")("Radius") = a value in the same graph, nodes("Nodes 1").node("Blur")("Radius") from anywhere.
var ngNoEx=false,ngRaw=fn=>{const was=ngNoEx;ngNoEx=true;try{return fn()}finally{ngNoEx=was}};
var ngAddr=(g,n,pid)=>({u:'ng:'+g.id,k:'fx.'+n.id+'.'+pid});
// a rendered copy of a node knows where it came from (_src, ngUnpack)
var ngHome=(g,n)=>{const [a,b]=n._src?n._src.split(':'):[g?.id??ngGraphOfNode(n)?.id,n.id];return a&&b?[ngKeyHolder(a),'fx.'+b+'.']:null};
// a node as the effect the driver and expression code expects
function ngInst(h,id){const n=ngNode(ngById(h.ng),id);return n?{uid:n.id,effect:n.type,values:n.values,name:ngNodeName(n),n}:undefined}
var ngNodeName=n=>n.name||ngSpec(n)?.label||'Node';
// {param: x} on every node under one name, read and written like the field of a layer
function ngOnNodes(h,field){const all={};for(const n of ngById(h.ng)?.nodes||[])for(const p in n[field])all['fx.'+n.id+'.'+p]=n[field][p];
  const put=(k,x)=>{const f=fxKG(k),n=f&&ngNode(ngById(h.ng),f.uid);if(!n)return;if(x)(n[field]=n[field]||{})[f.pid]=x;else if(n[field]){delete n[field][f.pid];if(!Object.keys(n[field]).length)delete n[field]}};
  return Object.keys(all).length?new Proxy(all,{set(o,k,x){o[k]=x;put(k,x);return true},deleteProperty(o,k){delete o[k];put(k,null);return true}}):null}
function ngPutOnNodes(h,field,all){for(const n of ngById(h.ng)?.nodes||[])delete n[field];for(const k in all||{}){const f=fxKG(k),n=f&&ngNode(ngById(h.ng),f.uid);if(n)(n[field]=n[field]||{})[f.pid]=structuredClone(all[k])}}
// layers + the graphs that have drivers
var drvHolders=()=>[...layers,...NG.filter(g=>g.nodes.some(n=>n.drv)).map(g=>ngKeyHolder(g.id))];
var exHolders=()=>NG.filter(g=>g.nodes.some(n=>n.exp)).map(g=>ngKeyHolder(g.id));
// the layer an expression in a graph speaks for: the one being drawn, else the selected one if it uses the graph, else the first that does
var ngExLayer=h=>{const us=ngKeyUsers(h.ng);return us.includes(sel)?sel:us[0]||null};
var ngHostOf=e=>e?layers.find(L=>(L.effects||[]).includes(e))||null:null;
// what ngVal gives for a value with an expression
function ngExVal(e,n,pid,g){const at=ngHome(g,n);if(!at)return undefined;const [h,pre]=at,k=pre+pid;if(!exOn(h,k))return undefined;
  try{return exVals(h,k,T,ngHostOf(e)||ngExLayer(h))[0]}catch(err){if(!(err instanceof XlErr))throw err;return undefined}}
// a value without its expression (drvGet of a node)
function ngDrvGet(h,k){const f=fxKG(k),g=ngById(h.ng),n=f&&ngNode(g,f.uid);return n?ngRaw(()=>ngVal(null,n,f.pid,g))??nodeParams(n).find(p=>p.id===f.pid)?.default:undefined}
function ngDrvSet(h,k,v){const f=fxKG(k),n=f&&ngNode(ngById(h.ng),f.uid),p=n&&nodeParams(n).find(p=>p.id===f.pid);if(p&&!n.vin[f.pid])n.values[f.pid]=clamp(v,p.min??-Infinity,p.hardMax??Infinity)}
// everything the code in a graph can say on top of what it can on a layer
function ngExNode(gid,E){const g=ngById(gid),h=ngKeyHolder(gid);return n=>{n=xlVal(n);const x=g?.nodes.find(x=>ngNodeName(x)===n)||g?.nodes.find(x=>x.id===n)||g?.nodes.find(x=>ngNodeName(x).toLowerCase()===String(n).toLowerCase());
  if(!x)throw new XlErr('No node '+n);return m=>{m=xlVal(m);const p=nodeParams(x).filter(p=>p.type==='number').find(p=>p.id===m||exParLabel(p).toLowerCase()===String(m).toLowerCase());
    if(!p)throw new XlErr(ngNodeName(x)+' has no '+m);const k='fx.'+x.id+'.'+p.id;KLABEL[k]=exParLabel(p);return exRef(h,k,E,E.L===h&&E.g===k)}}}
function ngExNodes(E){return n=>{n=xlVal(n);const g=NG.find(g=>g.name===n);if(!g)throw new XlErr('No Nodes '+n);return new XlBag(g.name,{name:g.name,node:ngExNode(g.id,E)})}}
// the address of a node's value as code
function ngExText(a,L){const f=fxKG(a.k),g=ngById(a.u.slice(3)),n=ngNode(g,f.uid),p=nodeParams(n).find(p=>p.id===f.pid),name=ngNodeName(n),dup=g.nodes.filter(x=>ngNodeName(x)===name).length>1;
  return (L.ng===g.id?'':'nodes('+JSON.stringify(g.name)+').')+'node('+JSON.stringify(dup?n.id:name)+')('+JSON.stringify(exParLabel(p))+')'}
// a timeline row 'ng.<graph>.<node>.<param>' -> who holds its expression, and the group's name there
var exOwn=(L,g)=>{if(!g.startsWith('ng.'))return [L,g];const [h,k]=ngKeyOwn(L,g);return [h,'fx.'+k]};
// values moved to another graph or got new names: what pointed at them follows. ids = old node id -> new (none: the same).
// only = just the drivers
function ngAddrMove(list,from,to,ids,only){const fix=o=>{for(const k in o)if(o[k].u==='ng:'+from){const f=fxKG(o[k].k),id=ids?ids.get(f.uid):f.uid;if(id)o[k]={u:'ng:'+to,k:'fx.'+id+'.'+f.pid}}};
  for(const n of list){if(n.drv)fix(n.drv);if(ids&&!only)for(const k in n.exp){let s=n.exp[k].src;for(const [a,b] of ids)s=s.split('node("'+a+'")').join('node("'+b+'\0")');s=s.split('\0').join('');if(s!==n.exp[k].src)n.exp[k]={...n.exp[k],src:s}}}}
// nodes that MOVE to another graph: also what points at them from layers and other graphs follows
function ngDrvFollow(from,to,ids,copies){const was=layers.filter(L=>L.drv).map(L=>({L,from:drvState(L)}));for(const o of was)o.L.drv=structuredClone(o.L.drv);
  ngAddrMove([...layers,...NG.flatMap(g=>g.nodes)],from,to,ids,true);ngAddrMove(copies.filter(c=>!NG.some(g=>g.nodes.includes(c))),from,to,ids);
  pushMulti(was.map(o=>({...o,to:drvState(o.L)})),'group nodes')}
