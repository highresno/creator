// ---------- Effect Nodes (Magnus 2026-12-21, thread "Plan Effect Nodes and layer values") ----------
// An effect you put on a layer. It points at a node GRAPH (like a Blender data block): at the top of the effect a searchable
// dropdown picks an existing graph or makes a new one, with the number of layers using it beside the name (click the number
// = a copy only for this layer). A graph is built in the Nodes panel: Input, effects, Blend nodes, Output, with branches.
// A value inside a node can be EXPOSED (right-click > Expose): it then shows in Properties, in the graph's Inputs order and
// with its own name. Exposed values are per layer: untouched they follow the graph's value, changed they are the layer's own
// (hover + Backspace goes back). Everything not exposed is edited inside the graph and applies to every layer that uses it.
// Graphs are never deleted by themselves (only by hand in the dropdown). Saved in this browser like the project.
var NG=(()=>{try{const a=JSON.parse(localStorage.getItem('create.proto.nodes.v1')||'[]');return Array.isArray(a)?a:[]}catch(e){return []}})();
var ngN=NG.reduce((m,g)=>Math.max(m,+String(g.id).slice(1)||0),0),ngLast='';
setInterval(()=>{let s;try{s=JSON.stringify(NG)}catch(e){return}if(s!==ngLast){try{localStorage.setItem('create.proto.nodes.v1',s);ngLast=s}catch(e){}}},1000);
EFFECTS.effect_nodes={version:1,category:'utility',kind:'graph',main:null,ownShell:true,body:(e,b)=>ngBody(e,b),aliases:['nodes','node','graph','effect nodes','node group','group','chain','tree'],params:[]};
LABELS['effect.effect_nodes']='Effect Nodes';LABELS['category.utility']='Utility';
// node types: what a node does and which values it has (the effect's own params + the shell's Amount/Blend)
var NODE_TYPES={
  in:{label:'Input',ins:[],out:true},
  out:{label:'Output',ins:['in'],out:false},
  gaussian_blur:{label:'Gaussian Blur',ins:['in'],out:true,params:()=>paramsOf('gaussian_blur')},
  blend:{label:'Blend',ins:['a','b'],out:true,params:()=>SHELL_PARAMS},
};
var NODE_IN_LABEL={in:'',a:'Base',b:'Top'};
var ngById=id=>NG.find(g=>g.id===id);
var ngOf=e=>e&&e.effect==='effect_nodes'?ngById(e.values.graph):null;
var ngNode=(g,id)=>g&&g.nodes.find(n=>n.id===id);
var nodeParams=n=>{const t=NODE_TYPES[n.type];return t&&t.params?t.params():[]};
function ngNewNode(g,type,x,y){const n={id:'n'+(g.nN=(g.nN||0)+1),type,x,y,values:{},inp:{}};for(const p of nodeParams(n))n.values[p.id]=p.default;g.nodes.push(n);return n}
function ngNew(name){const g={id:'g'+(++ngN),name:name||('Nodes '+ngN),nodes:[],exposed:[],nN:0};
  const a=ngNewNode(g,'in',0,0),b=ngNewNode(g,'out',320,0);b.inp.in=a.id;NG.push(g);return g}
function ngClone(g){const c=JSON.parse(JSON.stringify(g));c.id='g'+(++ngN);let n=2,base=g.name.replace(/ \d+$/,'');while(NG.some(x=>x.name===base+' '+n))n++;c.name=base+' '+n;NG.push(c);return c}
// every Effect Nodes instance in every comp (for the user count and "used by")
function ngInstances(){const out=[];const comps=typeof COMPS!=='undefined'?COMPS.map((c,i)=>i===compCur?layers:(c.data?c.data.layers:[])):[layers];
  for(const ls of comps)for(const L of ls)for(const e of L.effects||[])if(e.effect==='effect_nodes')out.push({L,e});return out}
var ngUsers=g=>ngInstances().filter(x=>x.e.values.graph===g.id).length;
// exposed values: param id on the layer's instance = 'x_<node>_<param>'
var ngXid=(nid,pid)=>'x_'+nid+'_'+pid;
function ngExposedParams(e){const g=ngOf(e);if(!g)return [];
  return g.exposed.map(x=>{const n=ngNode(g,x.nid),p=n&&nodeParams(n).find(q=>q.id===x.pid);if(!p)return null;
    const id=ngXid(x.nid,x.pid);LABELS['param.'+id]=x.name;return {...p,id,ngNode:n.id,ngPid:p.id,ngName:x.name}}).filter(Boolean)}
// the params of ANY effect instance (Effect Nodes adds its exposed values): used by the timeline rows and keys
function fxParams(e){return e.effect==='effect_nodes'?[...ngExposedParams(e),...SHELL_PARAMS]:paramsOf(e.effect)}
function ngVal(e,n,pid){const x=e&&ngXid(n.id,pid);return x&&e.values[x]!==undefined?e.values[x]:n.values[pid]}
// ---------- render: walk the graph from Output; every node renders once into its own target ----------
function ngRender(inT,e,w,h,outKey,res){const g=ngOf(e),v=e.values,amount=(v.amount??100)/100;if(!g||amount<=0)return inT;
  const outN=g.nodes.find(n=>n.type==='out');if(!outN)return inT;const memo={},busy=new Set();
  const ev=id=>{if(!id)return null;if(memo[id])return memo[id];const n=ngNode(g,id);if(!n||busy.has(id))return null;busy.add(id);let r=null;
    if(n.type==='in')r=inT;
    else if(n.type==='out')r=ev(n.inp.in);
    else if(n.type==='blend'){const A=ev(n.inp.a),B=ev(n.inp.b);if(A&&B){const d=target('ng_'+g.id+'_'+n.id,w,h);pass('shell',d,{u_in:A.tex,u_b:B.tex,u_amount:(ngVal(e,n,'amount')??100)/100,u_blend:{i:BLEND_INDEX[ngVal(e,n,'blend')]||0}});r=d}else r=A||B}
    else if(RENDERERS[n.type]){const src=ev(n.inp.in);if(src){const vals={};for(const p of nodeParams(n))vals[p.id]=ngVal(e,n,p.id);r=RENDERERS[n.type](src,{effect:n.type,values:vals},w,h,'ng_'+g.id+'_'+n.id,res)}}
    busy.delete(id);return memo[id]=r};
  const r=ev(outN.id);if(!r||r===inT)return inT;
  const out=target(outKey,w,h);pass('shell',out,{u_in:inT.tex,u_b:r.tex,u_amount:amount,u_blend:{i:BLEND_INDEX[v.blend]||0}});return out}
RENDERERS.effect_nodes=ngRender;
var ngKey=e=>{const g=ngOf(e);return g?JSON.stringify([g.nodes,g.exposed]):''};
// a new Effect Nodes gets a new graph (Input → Output) the first time it is added (Magnus: or pick one in the dropdown)
function ngAttach(inst){if(inst.effect==='effect_nodes'&&!ngById(inst.values.graph)){const g=ngNew();inst.values.graph=g.id}}
// ---------- Properties: the graph dropdown, then Mix + Blend, then the exposed values ----------
function ngPicker(e){const g=ngOf(e),row=el('div','ngpick');
  const b=el('button','ngsel');b.innerHTML=`<span class="ngn"></span>${ICON.chev}`;b.querySelector('.ngn').textContent=g?g.name:'None';b.dataset.tip='Node graph';b.setAttribute('aria-label','Node graph');
  b.addEventListener('mousedown',ev=>ev.stopPropagation());b.addEventListener('click',ev=>{ev.stopPropagation();const r=b.getBoundingClientRect();ngDrop(e,r.left,r.bottom+4,r.width)});row.append(b);
  if(g){const n=ngUsers(g);if(n>1){const u=el('button','ngusers');u.textContent=n;u.dataset.tip='Users: make a copy only for this layer';u.setAttribute('aria-label','Make single user');
      u.addEventListener('mousedown',ev=>ev.stopPropagation());u.addEventListener('click',ev=>{ev.stopPropagation();const c=ngClone(g);pChange('make single user',()=>{e.values.graph=c.id},true);ngShow()});row.append(u)}}
  return row}
// the searchable dropdown (Blender's data-block menu): type to filter, pick a graph, New, or right-click a graph to delete it
function ngDrop(e,x,y,w){closeMenu();const box=el('div','menu c-menu ngdrop');box.style.minWidth=Math.max(220,w)+'px';
  const inp=el('input','ngq');inp.spellcheck=false;inp.placeholder='Search';inp.setAttribute('aria-label','Search graphs');const list=el('div','ngl');box.append(inp,list);
  const close=()=>{box.remove();removeEventListener('pointerdown',out,true)};const out=ev=>{if(!box.contains(ev.target))close()};
  const draw=()=>{list.innerHTML='';const q=inp.value.trim().toLowerCase();
    const add=(label,act,cur,ctx)=>{const it=el('button','mi'+(cur?' cur':''));it.innerHTML=`<span></span>${cur?ICON.check:''}`;it.firstChild.textContent=label;it.addEventListener('click',()=>{close();act()});if(ctx)it.addEventListener('contextmenu',ctx);list.append(it)};
    add('New',()=>{const g=ngNew();pChange('new node graph',()=>{e.values.graph=g.id},true);ngShow()});
    for(const g of NG.filter(g=>!q||g.name.toLowerCase().includes(q))){const n=ngUsers(g);
      add(g.name+(n?'  ·  '+n:''),()=>pChange('use node graph',()=>{e.values.graph=g.id},true),e.values.graph===g.id,ev=>{ev.preventDefault();ev.stopPropagation();close();
        openMenu(ev.clientX,ev.clientY,[{label:'Delete graph',action:()=>{if(ngUsers(g)){toast('Used by '+ngUsers(g)+' layers');return}NG.splice(NG.indexOf(g),1);panelBuild()}}])})}};
  inp.addEventListener('input',draw);inp.addEventListener('keydown',ev=>{ev.stopPropagation();if(ev.key==='Escape')close();if(ev.key==='Enter'){const f=list.querySelector('.mi:nth-child(2)')||list.querySelector('.mi');if(f)f.click()}});
  document.body.append(box);box.style.left=Math.min(x,innerWidth-box.offsetWidth-8)+'px';box.style.top=Math.min(y,innerHeight-box.offsetHeight-8)+'px';draw();inp.focus();
  setTimeout(()=>addEventListener('pointerdown',out,true),0)}
function ngBody(e,body){body.append(ngPicker(e));
  for(const p of SHELL_PARAMS)body.append(paramRow(e,p)); // Mix + Blend first, like every effect
  const xs=ngExposedParams(e);if(xs.length)body.append(el('div','subhead','Inputs'));
  for(const p of xs){const g=ngOf(e),n=ngNode(g,p.ngNode),label=p.ngName;
    const ctx={p,inst:e,label,get:()=>ngVal(e,n,p.ngPid),base:()=>n.values[p.ngPid],
      set:v=>{e.values[p.id]=v;panelRefresh();dirty=true},begin:pBegin,commit:()=>pCommit(label),
      change:v=>pChange(label,()=>{e.values[p.id]=v}),
      reset:()=>pChange('reset '+label,()=>{delete e.values[p.id]})};
    const kg=p.type==='number'?'fx.'+e.uid+'.'+p.id:null;if(kg)fxKReg(kg,label);
    const r=makeRow(label,'',[ctx],{editKey:e.uid+'.'+p.id,kg});if(e.values[p.id]!==undefined)r.classList.add('own');body.append(r)}}
// ---------- the Nodes panel ----------
var ngHost=el('div','');ngHost.id='nodesHost';ngHost.innerHTML='<div class="ng-view"><div class="ng-world"><svg class="ng-links"></svg></div></div><div class="ng-side"><div class="ng-sh">Inputs</div><div class="ng-ins"></div></div>';
document.getElementById('hold').append(ngHost); // CreateEditors.nodes is set where the canvas script lists its editors (patch_nodes.py)
var ngView=ngHost.querySelector('.ng-view'),ngWorld=ngHost.querySelector('.ng-world'),ngSvg=ngHost.querySelector('.ng-links'),ngIns=ngHost.querySelector('.ng-ins');
var ngCam={x:40,y:120,z:1},ngSel=new Set(),ngCur=null,ngSide=(()=>{try{return localStorage.getItem('create.proto.nodes.side')!=='0'}catch(e){return true}})(),ngUndo=[],ngRedo=[],ngSig='';
// which graph the panel shows: the Effect Nodes picked on the active layer, else the first on it, else the last shown
function ngTarget(){const e=sel&&(sel.effects.find(x=>x.uid===P.selected&&x.effect==='effect_nodes')||sel.effects.find(x=>x.effect==='effect_nodes'));if(e&&ngOf(e))return {e,g:ngOf(e)};
  const g=ngCur&&ngById(ngCur);return g?{e:null,g}:null}
function ngShow(){const t=ngTarget();if(t)ngCur=t.g.id;if(window.CreateShowEditor)CreateShowEditor('nodes');ngDraw(true)}
function ngEdit(label,fn){const t=ngTarget();if(!t)return;ngUndo.push({id:t.g.id,s:JSON.stringify(t.g),label});ngRedo.length=0;fn(t.g);ngDraw(true);dirty=true;panelBuild()}
function ngUndoDo(from,to){const u=from.pop();if(!u)return;const g=ngById(u.id);if(!g)return;to.push({id:g.id,s:JSON.stringify(g),label:u.label});Object.assign(g,JSON.parse(u.s));ngDraw(true);dirty=true;panelBuild();toast((from===ngUndo?'Undo ':'Redo ')+u.label)}
var NG_W=188;
function ngSockPos(n,kind,name){const el2=ngWorld.querySelector(`.ng-node[data-id="${n.id}"] .ng-sock[data-k="${kind}"][data-n="${name}"]`);if(!el2)return [n.x,n.y];
  const r=el2.getBoundingClientRect(),w=ngWorld.getBoundingClientRect();return [(r.left+r.width/2-w.left)/ngCam.z,(r.top+r.height/2-w.top)/ngCam.z]}
var ngCurve=(a,b)=>{const dx=Math.max(40,Math.abs(b[0]-a[0])/2);return `M${a[0]},${a[1]} C${a[0]+dx},${a[1]} ${b[0]-dx},${b[1]} ${b[0]},${b[1]}`};
function ngApplyCam(){ngWorld.style.transform=`translate(${ngCam.x}px,${ngCam.y}px) scale(${ngCam.z})`}
function ngDraw(force){const t=ngTarget();const g=t&&t.g;
  const sig=g?JSON.stringify([g.id,g.nodes,g.exposed,[...ngSel],t.e&&t.e.uid,t.e&&t.e.values,ngSide]):'none';if(!force&&sig===ngSig)return;ngSig=sig;
  ngHost.classList.toggle('noside',!ngSide);
  for(const x of [...ngWorld.querySelectorAll('.ng-node')])x.remove();ngSvg.innerHTML='';ngIns.innerHTML='';
  if(!g)return;
  for(const n of g.nodes){const T2=NODE_TYPES[n.type];if(!T2)continue;
    const d=el('div','ng-node'+(ngSel.has(n.id)?' sel':'')+(n.type==='in'||n.type==='out'?' io':''));d.dataset.id=n.id;d.style.left=n.x+'px';d.style.top=n.y+'px';
    const hd=el('div','ng-hd');const ic=el('span','ng-ico');ic.innerHTML=cmdIcon(n.type==='blend'?'nodes.add_blend':n.type==='in'||n.type==='out'?'nodes.':'effect.'+n.type)||'';
    const nm=el('span','ng-nm');nm.textContent=T2.label;hd.append(ic,nm);
    if(T2.out){const s=el('i','ng-sock out');s.dataset.k='out';s.dataset.n='out';hd.append(s)}
    d.append(hd);
    for(const k of T2.ins){const r=el('div','ng-in');const s=el('i','ng-sock in');s.dataset.k='in';s.dataset.n=k;r.append(s);if(NODE_IN_LABEL[k]){const l=el('span');l.textContent=NODE_IN_LABEL[k];r.append(l)}d.append(r)}
    for(const p of nodeParams(n)){const ex=g.exposed.find(x=>x.nid===n.id&&x.pid===p.id);
      const ctx={p,label:lbl('param.'+p.id),get:()=>n.values[p.id],base:()=>p.default,set:v=>{n.values[p.id]=v;dirty=true},begin:()=>{if(!ctx._f)ctx._f=JSON.stringify(g)},
        commit:()=>{if(ctx._f){ngUndo.push({id:g.id,s:ctx._f,label:ctx.label});ngRedo.length=0;ctx._f=null}ngDraw(true);panelBuild()},change:v=>ngEdit(ctx.label,()=>{n.values[p.id]=v}),reset:()=>ngEdit('reset '+ctx.label,()=>{n.values[p.id]=p.default})};
      const r=makeRow(lbl('param.'+p.id),'',[ctx],{});r.classList.add('ng-p');if(ex)r.classList.add('ng-x');r.dataset.pid=p.id;
      r.addEventListener('contextmenu',ev=>{ev.preventDefault();ev.stopPropagation();openMenu(ev.clientX,ev.clientY,[ex?{label:'Unexpose',action:()=>ngEdit('unexpose',g2=>{g2.exposed=g2.exposed.filter(x=>x!==ex)})}:{label:'Expose',action:()=>ngEdit('expose',g2=>{g2.exposed.push({nid:n.id,pid:p.id,name:lbl('param.'+p.id)})})}])});
      d.append(r)}
    ngWorld.append(d)}
  // links: from a node's output to an input
  for(const n of g.nodes)for(const k in n.inp){const a=ngNode(g,n.inp[k]);if(!a)continue;const p=document.createElementNS('http://www.w3.org/2000/svg','path');
    p.setAttribute('d',ngCurve(ngSockPos(a,'out','out'),ngSockPos(n,'in',k)));p.dataset.to=n.id;p.dataset.k=k;ngSvg.append(p)}
  // Inputs (exposed values), in Properties order: drag to reorder, double-click renames inline, right-click unexposes
  g.exposed.forEach((x,i)=>{const n=ngNode(g,x.nid);if(!n)return;const r=el('div','ng-inrow');r.draggable=true;const nm=el('span','ng-inn');nm.textContent=x.name;const src=el('span','ng-ins-src');src.textContent=NODE_TYPES[n.type].label;r.append(nm,src);
    r.addEventListener('dblclick',()=>{const f=el('input','ng-ren');f.value=x.name;nm.replaceWith(f);f.focus();f.select();const done=ok=>{if(ok&&f.value.trim()&&f.value.trim()!==x.name)ngEdit('rename input',()=>{x.name=f.value.trim()});else ngDraw(true)};
      f.addEventListener('keydown',ev=>{ev.stopPropagation();if(ev.key==='Enter')f.blur();if(ev.key==='Escape'){f.onblur=null;done(false)}});f.onblur=()=>done(true)});
    r.addEventListener('contextmenu',ev=>{ev.preventDefault();openMenu(ev.clientX,ev.clientY,[{label:'Unexpose',action:()=>ngEdit('unexpose',g2=>{g2.exposed.splice(i,1)})}])});
    r.addEventListener('dragstart',ev=>{ev.dataTransfer.setData('text/x-ng-in',String(i))});r.addEventListener('dragover',ev=>ev.preventDefault());
    r.addEventListener('drop',ev=>{ev.preventDefault();const from=+ev.dataTransfer.getData('text/x-ng-in');if(from===i||isNaN(from))return;ngEdit('reorder inputs',g2=>{const [m]=g2.exposed.splice(from,1);g2.exposed.splice(i,0,m)})});
    ngIns.append(r)});
  ngApplyCam()}
// pointer: drag a node by its header (moves every selected node), drag from a socket to link, wheel zooms, MMB pans
ngView.addEventListener('pointerdown',ev=>{const t=ngTarget();if(!t)return;const g=t.g;
  if(ev.button===1){ev.preventDefault();const x0=ev.clientX,y0=ev.clientY,c0={...ngCam};const mv=e2=>{ngCam.x=c0.x+e2.clientX-x0;ngCam.y=c0.y+e2.clientY-y0;ngApplyCam()};
    const up=()=>{removeEventListener('pointermove',mv);removeEventListener('pointerup',up)};addEventListener('pointermove',mv);addEventListener('pointerup',up);return}
  if(ev.button!==0)return;
  const sock=ev.target.closest('.ng-sock');
  if(sock){ev.preventDefault();ev.stopPropagation();const nd=sock.closest('.ng-node'),n=ngNode(g,nd.dataset.id);
    let fromN,fromOut=true;if(sock.dataset.k==='in'){const src=n.inp[sock.dataset.n];if(!src)return;fromN=ngNode(g,src);ngEdit('unlink',()=>{delete n.inp[sock.dataset.n]})}else fromN=n; // drag an input's link off = pick it up
    const p=document.createElementNS('http://www.w3.org/2000/svg','path');p.classList.add('live');ngSvg.append(p);const a=ngSockPos(fromN,'out','out');
    const wp=e2=>{const w=ngWorld.getBoundingClientRect();return [(e2.clientX-w.left)/ngCam.z,(e2.clientY-w.top)/ngCam.z]};
    const mv=e2=>p.setAttribute('d',ngCurve(a,wp(e2)));
    const end=(ok,e2)=>{removeEventListener('pointermove',mv,true);removeEventListener('pointerup',up,true);opCancel=null;p.remove();if(!ok)return;
      const hit=document.elementFromPoint(e2.clientX,e2.clientY),s=hit&&hit.closest('.ng-sock.in'),tn=s&&ngNode(g,s.closest('.ng-node').dataset.id);
      if(tn&&tn!==fromN)ngEdit('link',()=>{tn.inp[s.dataset.n]=fromN.id});else ngDraw(true)};
    const up=e2=>end(true,e2);opCancel=()=>end(false);addEventListener('pointermove',mv,true);addEventListener('pointerup',up,true);return}
  const nd=ev.target.closest('.ng-node');
  if(nd&&ev.target.closest('.ng-hd')){ev.preventDefault();const id=nd.dataset.id;if(ev.ctrlKey||ev.shiftKey){ngSel.has(id)?ngSel.delete(id):ngSel.add(id)}else if(!ngSel.has(id))ngSel=new Set([id]);
    const moving=g.nodes.filter(n=>ngSel.has(n.id)),p0=moving.map(n=>[n.x,n.y]),x0=ev.clientX,y0=ev.clientY,s0=JSON.stringify(g);let moved=false;
    const mv=e2=>{const dx=(e2.clientX-x0)/ngCam.z,dy=(e2.clientY-y0)/ngCam.z;if(!moved&&Math.hypot(dx,dy)<3)return;moved=true;moving.forEach((n,i)=>{n.x=Math.round(p0[i][0]+dx);n.y=Math.round(p0[i][1]+dy)});ngDraw(true)};
    const end=ok=>{removeEventListener('pointermove',mv,true);removeEventListener('pointerup',up,true);opCancel=null;
      if(!ok){moving.forEach((n,i)=>{n.x=p0[i][0];n.y=p0[i][1]})}else if(moved){ngUndo.push({id:g.id,s:s0,label:'move nodes'});ngRedo.length=0}ngDraw(true)};
    const up=()=>end(true);opCancel=()=>end(false);addEventListener('pointermove',mv,true);addEventListener('pointerup',up,true);ngDraw(true);return}
  if(!nd){ngSel.clear();ngDraw(true)}});
ngView.addEventListener('wheel',ev=>{ev.preventDefault();if(ev.ctrlKey){ngCam.x-=ev.deltaY;ngApplyCam();return} // Ctrl+wheel = sideways (every panel)
  const r=ngView.getBoundingClientRect(),mx=ev.clientX-r.left,my=ev.clientY-r.top,k=ev.deltaY<0?1.1:1/1.1,z=Math.min(3,Math.max(.2,ngCam.z*k));
  ngCam.x=mx-(mx-ngCam.x)*z/ngCam.z;ngCam.y=my-(my-ngCam.y)*z/ngCam.z;ngCam.z=z;ngApplyCam()},{passive:false});
ngView.addEventListener('contextmenu',ev=>{if(ev.target.closest('.ng-node'))return;ev.preventDefault()}); // the empty board has nothing to offer: nodes are added with search
function ngFrame(){const t=ngTarget();if(!t||!t.g.nodes.length)return;const ns=[...ngWorld.querySelectorAll('.ng-node')];if(!ns.length)return;
  let x0=1e9,y0=1e9,x1=-1e9,y1=-1e9;for(const d of ns){const n=ngNode(t.g,d.dataset.id);x0=Math.min(x0,n.x);y0=Math.min(y0,n.y);x1=Math.max(x1,n.x+d.offsetWidth);y1=Math.max(y1,n.y+d.offsetHeight)}
  const W=ngView.clientWidth,H=ngView.clientHeight,m=40,z=Math.min(1.5,Math.max(.2,Math.min((W-2*m)/(x1-x0),(H-2*m)/(y1-y0))));ngCam={z,x:(W-(x1-x0)*z)/2-x0*z,y:(H-(y1-y0)*z)/2-y0*z};ngApplyCam()}
// adding nodes: search only (Magnus). Over the Nodes panel an effect picked in search becomes a node; Blend is a command.
function ngAddNode(type,num){const t=ngTarget();if(!t){toast('No Effect Nodes on this layer');return}
  const r=ngView.getBoundingClientRect(),px=Math.min(Math.max(lastPtr[0],r.left+40),r.right-NG_W),py=Math.min(Math.max(lastPtr[1],r.top+40),r.bottom-80);
  ngEdit('add node',g=>{const n=ngNewNode(g,type,Math.round((px-r.left-ngCam.x)/ngCam.z),Math.round((py-r.top-ngCam.y)/ngCam.z));ngSel=new Set([n.id]);const mp=EFFECTS[type]&&EFFECTS[type].main&&nodeParams(n).find(q=>q.id===EFFECTS[type].main);if(mp&&num!=null)n.values[mp.id]=clamp(num,mp.min,mp.hardMax); // "blur 80" in search
    // with a node selected the new one goes right after it: it takes over its links, sits to its right, and what came after moves right
    const prev=g.nodes.find(x=>x.id!==n.id&&ngSelPrev.has(x.id)&&NODE_TYPES[x.type].out);if(prev&&NODE_TYPES[type].ins.length){const k=NODE_TYPES[type].ins[0],step=NG_W+60;
      for(const o of g.nodes)if(o!==n)for(const kk in o.inp)if(o.inp[kk]===prev.id)o.inp[kk]=n.id;
      n.inp[k]=prev.id;n.x=prev.x+step;n.y=prev.y;for(const o of g.nodes)if(o!==n&&o!==prev&&o.x>=prev.x+step/2)o.x+=step}})}
var ngSelPrev=new Set(),ngSearchOver=false;
addEventListener('keydown',e=>{if((e.ctrlKey||e.metaKey)&&e.code==='Space'&&!e.repeat){const at=document.elementFromPoint(lastPtr[0],lastPtr[1]);ngSearchOver=!!(at&&at.closest('#nodesHost'));ngSelPrev=new Set(ngSel)}},true);
function ngSearchHook(it){if(!ngSearchOver||it.kind!=='effect'||!NODE_TYPES[it.id])return false;ngAddNode(it.id,it.num);return true}
COMMANDS.push({id:'nodes.add_blend',name:'Add Blend node',aliases:['blend','merge','mix','combine','node','nodes'],run:()=>{ngSelPrev=new Set(ngSel);ngAddNode('blend')}},
  {id:'nodes.add_gaussian_blur',name:'Add Gaussian Blur node',aliases:['blur','gaussian','node','nodes'],run:()=>{ngSelPrev=new Set(ngSel);ngAddNode('gaussian_blur')}},
  {id:'nodes.show',name:'Show Effect Nodes',aliases:['nodes','graph','effect nodes','node editor'],run:ngShow});
// keys over the Nodes panel: X / Delete removes selected nodes (Input/Output stay), Ctrl+Z / Ctrl+Shift+Z its own undo,
// F = frame all nodes, N = the Inputs side panel
addEventListener('keydown',e=>{const at=document.elementFromPoint(lastPtr[0],lastPtr[1]);if(!at||!at.closest('#nodesHost'))return;
  if(e.target.closest&&e.target.closest('input,textarea,[contenteditable]'))return;const plain=!e.ctrlKey&&!e.metaKey&&!e.altKey&&!e.shiftKey;
  if((e.ctrlKey||e.metaKey)&&e.code==='KeyZ'){e.preventDefault();e.stopImmediatePropagation();e.shiftKey?ngUndoDo(ngRedo,ngUndo):ngUndoDo(ngUndo,ngRedo);return}
  if(plain&&(e.code==='KeyX'||e.code==='Delete')){e.preventDefault();e.stopImmediatePropagation();if(!ngSel.size)return;
    ngEdit('delete nodes',g=>{const gone=new Set(g.nodes.filter(n=>ngSel.has(n.id)&&n.type!=='in'&&n.type!=='out').map(n=>n.id));
      for(const n of g.nodes)if(gone.has(n.id)){const src=n.inp[NODE_TYPES[n.type].ins[0]];for(const o of g.nodes)for(const k in o.inp)if(o.inp[k]===n.id){if(src)o.inp[k]=src;else delete o.inp[k]}} // reconnect around it
      g.nodes=g.nodes.filter(n=>!gone.has(n.id));g.exposed=g.exposed.filter(x=>!gone.has(x.nid));ngSel.clear()});return}
  if(plain&&e.code==='KeyF'){e.preventDefault();e.stopImmediatePropagation();ngFrame();return}
  if(plain&&e.code==='KeyN'){e.preventDefault();e.stopImmediatePropagation();ngSide=!ngSide;try{localStorage.setItem('create.proto.nodes.side',ngSide?'1':'0')}catch(x){}ngDraw(true);return}},true);
(function ngLoop(){requestAnimationFrame(ngLoop);if(!ngHost.isConnected||document.body.classList.contains('scrubbing'))return;const a=document.activeElement;if(a&&ngHost.contains(a)&&a.matches('input'))return;ngDraw(false)})(); // never rebuild under a drag or typing
// a value of any effect instance as the keys see it (an exposed value that was never changed reads the graph's value)
function fxVal(e,pid){if(e.effect==='effect_nodes'&&e.values[pid]===undefined){const p=ngExposedParams(e).find(x=>x.id===pid);if(p)return ngVal(e,ngNode(ngOf(e),p.ngNode),p.ngPid)}return e.values[pid]}
// the area header names the graph and the layer it is shown for (like the viewer's comp picker sits there)
var ngHead=el('div','ng-head');ngHead.innerHTML='<b></b><span></span>';document.getElementById('hold').append(ngHead);
(function ngPlace(){requestAnimationFrame(ngPlace);const a=ngHost.closest('.area'),head=a&&a.querySelector('.ahead');
  if(head){const asp=head.querySelector('.asp');if(asp&&ngHead.nextElementSibling!==asp)asp.before(ngHead)}else if(ngHead.parentElement!==document.getElementById('hold'))document.getElementById('hold').append(ngHead);
  const t=ngTarget(),b=ngHead.firstChild,s=ngHead.lastChild,nb=t?t.g.name:'',ns=t&&t.e&&sel?sel.name:'';if(b.textContent!==nb)b.textContent=nb;if(s.textContent!==ns)s.textContent=ns})();
// how far a graph reaches past the layer: its blur nodes with Transparent edges, added up (the buffer grows by that)
FX_GROW.effect_nodes=(v,e)=>{const g=ngOf(e);let x=0,y=0;if(g)for(const n of g.nodes)if(FX_GROW[n.type]){const vals={};for(const p of nodeParams(n))vals[p.id]=ngVal(e,n,p.id);const r=FX_GROW[n.type](vals);x+=r[0];y+=r[1]}return [x,y]};
