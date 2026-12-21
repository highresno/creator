// ---------- Effect Nodes tools (Magnus 2026-12-21, grill "Improve Effect Nodes from Encoder", borrowed from his Encoder) ----------
// Node types Inputs, Math, Reroute, Frame; drop a node on a noodle = it goes in (the noodle lights up); inserting pushes what
// comes after to the right so nothing overlaps; Arrange nodes tidies the whole graph; X joins the chain around what it
// deletes; Pull out of chain takes a node out without deleting it; frames; reroutes; Ctrl+right drag cuts links and
// Shift+right drag puts reroutes on the links it crosses (approved keys); the graph picker at the top of the Nodes panel
// (New, Duplicate, Pin); a preview inside the panel for a graph that no shown layer uses; layer inputs.
var svgNS='http://www.w3.org/2000/svg';
// ---------- node types ----------
var NG_MATH_OPS=['add','subtract','multiply','divide','power','logarithm','sqrt','absolute','exponent','minimum','maximum','less_than','greater_than','sign','round','floor','ceil','fraction','modulo','snap','sine','cosine','tangent'];
var ngMNum=(id,def)=>({id,type:'number',unit:'',default:def,min:-10000,lo:0,softMax:1,hardMax:10000,curve:'linear',step:0.001,drag:0.004,snap:0.05,decimals:3,ruler:false});
var NG_MATH_PARAMS=[{id:'math_op',type:'enum',default:'add',options:NG_MATH_OPS},ngMNum('math_a',0.5),ngMNum('math_b',0.5),{id:'math_clamp',type:'bool',default:false}];
Object.assign(NODE_TYPES,{
  inputs:{label:'Inputs',ins:[],out:false,icon:'nodes.add_inputs'},
  math:{label:'Math',ins:['in'],out:true,params:()=>NG_MATH_PARAMS,inLabel:{in:'Image'},icon:'nodes.add_math'},
  reroute:{label:'Reroute',ins:['in'],out:true},
  frame:{label:'Frame',ins:[],out:false},
});
Object.assign(LABELS,{'param.math_op':'Operation','param.math_a':'A','param.math_b':'B','param.math_clamp':'Clamp'});
for(const o of NG_MATH_OPS)LABELS['enum.math_op.'+o]=o.replace('_',' ').replace(/^./,c=>c.toUpperCase());
// Blender's Math: on two numbers, or (an image in Image) per pixel on display values, black = 0, white = 1
function ngMathVal(op,a,b,c){a=+a||0;b=+b||0;const f={add:a+b,subtract:a-b,multiply:a*b,divide:b?a/b:0,power:Math.pow(a,b),logarithm:a>0&&b>0&&b!==1?Math.log(a)/Math.log(b):0,
  sqrt:a>0?Math.sqrt(a):0,absolute:Math.abs(a),exponent:Math.exp(a),minimum:Math.min(a,b),maximum:Math.max(a,b),less_than:a<b?1:0,greater_than:a>b?1:0,sign:Math.sign(a),
  round:Math.round(a),floor:Math.floor(a),ceil:Math.ceil(a),fraction:a-Math.floor(a),modulo:b?a%b:0,snap:b?Math.floor(a/b)*b:a,sine:Math.sin(a),cosine:Math.cos(a),tangent:Math.tan(a)}[op];
  let v=isFinite(f)?f:0;if(c)v=Math.min(1,Math.max(0,v));return v}
FX_FS.ng_math=`uniform sampler2D u_t;uniform int u_op;uniform float u_b;uniform int u_c;
  float m(float a,float b){
    if(u_op==0)return a+b;if(u_op==1)return a-b;if(u_op==2)return a*b;if(u_op==3)return b!=0.?a/b:0.;if(u_op==4)return pow(max(a,0.),b);
    if(u_op==5)return (a>0.&&b>0.&&b!=1.)?log(a)/log(b):0.;if(u_op==6)return a>0.?sqrt(a):0.;if(u_op==7)return abs(a);if(u_op==8)return exp(a);
    if(u_op==9)return min(a,b);if(u_op==10)return max(a,b);if(u_op==11)return a<b?1.:0.;if(u_op==12)return a>b?1.:0.;if(u_op==13)return sign(a);
    if(u_op==14)return floor(a+.5);if(u_op==15)return floor(a);if(u_op==16)return ceil(a);if(u_op==17)return fract(a);if(u_op==18)return b!=0.?a-b*trunc(a/b):0.;
    if(u_op==19)return b!=0.?floor(a/b)*b:a;if(u_op==20)return sin(a);if(u_op==21)return cos(a);return tan(a);}
  void main(){vec4 c=texture(u_t,uv);vec3 d=c.a>0.?toSrgb(clamp(c.rgb/c.a,0.,1.)):vec3(0);vec3 r=vec3(m(d.r,u_b),m(d.g,u_b),m(d.b,u_b));if(u_c==1)r=clamp(r,0.,1.);o=vec4(toLin(max(r,0.))*c.a,c.a);}`;
function ngMathImg(A,e,g,n,w,h){const d=target('ng_'+g.id+'_'+n.id,w,h);
  pass('ng_math',d,{u_t:A.tex,u_op:{i:Math.max(0,NG_MATH_OPS.indexOf(ngVal(e,n,'math_op',g)))},u_b:+ngVal(e,n,'math_b',g)||0,u_c:{i:ngVal(e,n,'math_clamp',g)?1:0}});return d}
// ---------- layer inputs: another layer as an image, as it sits in the comp (effects + transform) or its source 1:1 ----------
// same comp time as the frame being rendered (Magnus). The layer still renders unless you turn its eye off.
// Only Comp inputs need the other layer's rendered effect chain.
// var, not const/let: the canvas paints once while the page loads, before this file has run (TDZ broke the whole page)
var fxRevisions=new WeakMap();
var renderRevision=0;
var cycleWarning=false;
function renderLayerEffects(zoom){
  if(!fxRevisions)fxRevisions=new WeakMap();renderRevision=renderRevision||0;
  const done=new Set(),visiting=new Set(),cyclic=new Set();
  const lookup=new Map(layers.map(layer=>[layer.uid,layer]));
  function visit(layer){
    if(!layer || done.has(layer) || layer.kind==='Adjustment' || layer.kind==='Empty')return;
    if(visiting.has(layer)){
      const path=[...visiting];
      for(const member of path.slice(path.indexOf(layer)))cyclic.add(member);
      return;
    }
    visiting.add(layer);
    for(const effect of layer.preview||layer.effects){
      if(!effect.enabled||!kmFxOn(layer,effect)||effect.values.amount===0)continue;
      const graph=ngOf(effect);
      if(!graph)continue;
      for(const input of graph.inputs){
        if(input.type==='layer' && input.mode!=='source')visit(lookup.get(ngInVal(effect,input)));
      }
    }
    visiting.delete(layer);
    const oldKey=layer.fxKey;
    if(cyclic.has(layer)){
      layer.fxOut=null;
      layer.fxKey='';
    }else runEffects(layer,zoom);
    if(oldKey!==layer.fxKey || !fxRevisions.has(layer))fxRevisions.set(layer,++renderRevision);
    done.add(layer);
  }
  layers.forEach(visit);
  if(cyclic.size&&!cycleWarning)toast('Circular layer inputs. Effects bypassed on affected layers.');
  cycleWarning=cyclic.size>0;
}
var NG_HOST=null; // the layer a graph renders for when that is not the layer holding the effect (the preview)
var ngHostOf=e=>NG_HOST||layers.find(L=>(L.effects||[]).includes(e))||null;
var ngWorldM=X=>lyMul(lyPM(X),lyLocal(X));
FX_FS.ng_layer='uniform sampler2D u_t;uniform vec4 u_m0;uniform vec4 u_m1;void main(){vec2 q=vec2(u_m0.x*uv.x+u_m0.z*uv.y+u_m1.x,u_m0.y*uv.x+u_m0.w*uv.y+u_m1.y);if(q.x<0.||q.y<0.||q.x>1.||q.y>1.){o=vec4(0);return;}vec4 c=texture(u_t,q);o=vec4(toLin(c.rgb)*c.a,c.a);}';
function ngLayerImg(e,inp,w,h,key){const O=lyByUid(ngInVal(e,inp)),L=ngHostOf(e);if(!O||!L||O===L)return null;
  const src=inp.mode==='source'||!O.fxOut?{tex:O.tex,g:[0,0]}:{tex:O.fxOut.tex,g:O.fxGrow||[0,0]};if(!src.tex)return null;
  const r=FXR.rect,sx=L.w/(r[2]-r[0]),sy=L.h/(r[3]-r[1]),A=[sx,0,0,sy,-r[0]*sx,-r[1]*sy]; // buffer uv -> this layer's px
  const M=inp.mode==='source'?LY_I:lyMul(lyInv(ngWorldM(O)),ngWorldM(L)); // this layer's px -> the other layer's px (through the comp)
  const ow=O.w+2*src.g[0],oh=O.h+2*src.g[1],B=[1/ow,0,0,1/oh,src.g[0]/ow,src.g[1]/oh],T2=lyMul(B,lyMul(M,A));
  const d=target(key,w,h);pass('ng_layer',d,{u_t:src.tex,u_m0:[T2[0],T2[1],T2[2],T2[3]],u_m1:[T2[4],T2[5],0,0]});return d}
// what a layer input depends on, for the effect's render key: the other layer's place, source and effects, and this layer's place
function ngLayerSig(e,g){const ls=g.inputs.filter(x=>x.type==='layer');if(!ls.length)return 0;const L=ngHostOf(e);
  return [L?ngWorldM(L):0,...ls.map(x=>{const O=lyByUid(ngInVal(e,x));return [x.mode,O?[O.uid,ngWorldM(O),O.srcVer,x.mode==='source'||!fxRevisions?0:fxRevisions.get(O)]:0]})]}
// the layer field in Properties: a searchable list of the comp's layers, or drag a clip from the timeline onto it (Magnus)
CONTROLS.layer=function(ctx){const b=el('button','dd ng-lf');b.innerHTML=`<span></span>${ICON.chev}`;b._ngctx=ctx;b.setAttribute('aria-label',ctx.label||'Layer');
  const host=()=>ctx.inst?layers.find(L=>(L.effects||[]).includes(ctx.inst)):null;
  const update=()=>{const O=lyByUid(ctx.get());b.firstChild.textContent=O?O.name:'None'};
  b.addEventListener('click',()=>{const r=b.getBoundingClientRect(),hL=host();ngSearchMenu(r.left,r.bottom+4,r.width,'Search layers',q=>[...(q?[]:[{label:'None',cur:!ctx.get(),act:()=>ctx.change(null)}]),
    ...layers.filter(L=>L!==hL&&(!q||String(L.name).toLowerCase().includes(q))).map(L=>({label:L.name,cur:ctx.get()===L.uid,act:()=>ctx.change(L.uid)}))])});
  return {el:b,update}};
// drag a clip out of the timeline onto a layer field: once the pointer leaves the timeline the clip move is cancelled, the
// selection goes back to what it was (so Properties keeps showing the field) and a chip with the layer's name follows the pointer
var ngTl=null;
addEventListener('pointerdown',e=>{ngTl=null;if(e.button!==0||!document.querySelector('.ng-lf'))return;const b=e.target.closest&&e.target.closest('.tl-bar[data-uid]');if(!b)return;
  const L=lyByUid(b.dataset.uid);if(L)ngTl={L,prev:[...selSet],prevSel:sel,s:{in:L.in,out:L.out,track:L.track},on:false}},true);
addEventListener('pointermove',e=>{const d=ngTl;if(!d)return;const tl=document.getElementById('timelineHost'),at=document.elementFromPoint(e.clientX,e.clientY);
  if(!d.on){if(!at||(tl&&tl.contains(at)))return;d.on=true;if(opCancel){const c=opCancel;opCancel=null;try{c()}catch(x){}}Object.assign(d.L,d.s);
    selList(d.prev.length?d.prev:d.prevSel?[d.prevSel]:[],false);if(d.prevSel)sel=d.prevSel;panelBuild();if(typeof tlRender==='function')tlRender(true);
    d.chip=el('div','ng-chip');d.chip.textContent=d.L.name;document.body.append(d.chip);document.body.classList.add('ng-dragging')}
  d.chip.style.left=e.clientX+12+'px';d.chip.style.top=e.clientY+12+'px';const lf=at&&at.closest&&at.closest('.ng-lf');
  document.querySelectorAll('.ng-lf.drop').forEach(x=>x!==lf&&x.classList.remove('drop'));if(lf)lf.classList.add('drop')},true);
addEventListener('pointerup',e=>{const d=ngTl;ngTl=null;if(!d||!d.on)return;e.stopPropagation();d.chip.remove();document.body.classList.remove('ng-dragging');
  document.querySelectorAll('.ng-lf.drop').forEach(x=>x.classList.remove('drop'));const at=document.elementFromPoint(e.clientX,e.clientY),lf=at&&at.closest&&at.closest('.ng-lf');
  Object.assign(d.L,d.s);if(lf&&lf._ngctx){const h=lf._ngctx.inst&&layers.find(L=>(L.effects||[]).includes(lf._ngctx.inst));if(h===d.L)toast('A layer cannot be its own input');else lf._ngctx.change(d.L.uid)}
  if(typeof tlRender==='function')tlRender(true)},true);
// ---------- insert on a noodle, make room, arrange, pull out ----------
var ngEl=n=>ngWorld.querySelector(`[data-id="${n.id}"]`);
var ngWOf=n=>{const d=ngEl(n);return d?d.offsetWidth:n.type==='reroute'?14:NG_W};
var ngHOf=n=>{const d=ngEl(n);return d?d.offsetHeight:80};
var ngRefs=n=>[...Object.values(n.inp||{}),...Object.values(n.vin||{})];
var ngConsumers=(g,id)=>g.nodes.filter(o=>ngRefs(o).some(r=>ngRef(r)[0]===id));
function ngDownstream(g,n){const out=new Set(),q=[n.id];while(q.length){const id=q.pop();for(const o of ngConsumers(g,id))if(!out.has(o)&&o!==n){out.add(o);q.push(o.id)}}return out}
// a node can go into a noodle when it is free (no links yet) and can take what flows in it
function ngCanInsert(g,n){if(!n||['in','out','inputs','frame'].includes(n.type))return false;if(ngRefs(n).length||ngConsumers(g,n.id).length)return false;
  return n.type==='reroute'||n.type==='math'||!!(NODE_TYPES[n.type].ins.length&&NODE_TYPES[n.type].out)}
function ngFits(g,n,L2){const k=ngOutKind(g,L2.from);if(n.type==='reroute')return true;if(k==='image'||(k==='any'&&L2.kind==='in'))return NODE_TYPES[n.type].ins.length>0;return n.type==='math'&&(k==='value:number'||k==='any')}
function ngSegDist(p,a,b){const dx=b[0]-a[0],dy=b[1]-a[1],l=dx*dx+dy*dy||1e-9,t=Math.max(0,Math.min(1,((p[0]-a[0])*dx+(p[1]-a[1])*dy)/l));return Math.hypot(p[0]-a[0]-t*dx,p[1]-a[1]-t*dy)}
function ngLinkAt(g,p,n){let best=null,bd=14/ngCam.z;for(const L2 of ngLinks){if(L2.to===n.id||ngRef(L2.from)[0]===n.id||!ngFits(g,n,L2))continue;
  for(let i=1;i<L2.pts.length;i++){const d=ngSegDist(p,L2.pts[i-1],L2.pts[i]);if(d<bd){bd=d;best=L2}}}return best}
function ngInsert(g,n,L2){const to=ngNode(g,L2.to);if(!to)return;const k=ngOutKind(g,L2.from);
  if(n.type==='reroute')n.inp.in=L2.from;else if(k==='image'||L2.kind==='in')n.inp[NODE_TYPES[n.type].ins[0]]=L2.from;else n.vin.math_a=L2.from;
  (L2.kind==='v'?to.vin:to.inp)[L2.k]=n.id;
  const src=ngRefNode(g,L2.from);
  if(!src)return;
  if(n.type==='reroute'){
    const start=L2.pts[0],end=L2.pts.at(-1);
    if(Math.abs(start[1]-end[1])<0.25)n.y=start[1]-7;
    return;
  }
  const numeric=k==='value:number';
  n.x=ngGridUp(Math.max(n.x,src.x+ngWOf(src)+48));
  n.y=ngFeedY(g,L2.from,n,numeric?'v':'in',numeric?'math_a':NODE_TYPES[n.type].ins[0]);
  ngMakeRoom(g,n);
}
// what comes after n moves right until it clears n (the live auto-align when inserting)
function ngMakeRoom(g,n){const D=[...ngDownstream(g,n)].filter(o=>o.type!=='frame');if(!D.length)return;const need=n.x+ngWOf(n)+60-Math.min(...D.map(o=>o.x));if(need>0)for(const o of D)o.x+=ngGridUp(need)}
// take a node out: what fed it is joined to what it fed (same kind only), then it has no links (X and Pull out of chain)
function ngDetach(g,n){const T2=NODE_TYPES[n.type]||{},img=n.type==='reroute'?n.inp.in:T2.ins&&T2.ins.length?n.inp[T2.ins[0]]:null,val=n.type==='reroute'?n.inp.in:n.type==='math'?n.vin.math_a:null;
  for(const o of g.nodes){if(o===n)continue;for(const kind of ['in','v']){const map=kind==='v'?o.vin:o.inp;for(const k in map){if(ngRef(map[k])[0]!==n.id)continue;const s=kind==='v'?val:img;
    delete map[k];if(s&&ngLinkOk(g,s,o,kind,k))map[k]=s}}}
  n.inp={};n.vin={}}
function ngPullOut(){if(!ngSel.size)return;ngEdit('pull out of chain',g=>{for(const id of ngSel){const n=ngNode(g,id);if(!n||['in','out','frame'].includes(n.type))continue;ngDetach(g,n);n.y+=ngHOf(n)+40}})}
// Arrange nodes: columns by how far a node is from the end of its chain, each column as wide as its widest node; in a column the
// nodes sit at the height of what feeds them (so a chain is a straight line) and never overlap. Frames keep their nodes.
function ngArrange(){ngEdit('arrange nodes',g=>{const ns=g.nodes.filter(n=>n.type!=='frame');if(!ns.length)return;const fr=g.nodes.filter(n=>n.type==='frame').map(f=>[f,ngFrameKids(g,f)]);
  const depth={},dep=(n,seen)=>{if(depth[n.id]!=null)return depth[n.id];if(seen.has(n.id))return 0;seen.add(n.id);const c=ngConsumers(g,n.id);return depth[n.id]=c.length?1+Math.max(...c.map(o=>dep(o,seen))):0};
  ns.forEach(n=>dep(n,new Set()));const maxD=Math.max(...ns.map(n=>depth[n.id])),cols=[];for(const n of ns)(cols[depth[n.id]]=cols[depth[n.id]]||[]).push(n);
  let x=Math.min(...ns.map(n=>n.x));
  for(let d=maxD;d>=0;d--){const col=cols[d]||[];if(!col.length)continue;
    const key=node=>{
      for(const [kind,map] of [['in',node.inp],['v',node.vin]]){
        for(const [port,ref] of Object.entries(map)){
          const source=ngRefNode(g,ref);
          if(source&&depth[source.id]>d)return ngFeedY(g,ref,node,kind,port);
        }
      }
      return ngOrigin(node.type,node.y);
    };
    const ys=new Map(col.map(n=>[n,key(n)]));
    col.sort((a,b)=>ys.get(a)-ys.get(b));
    let floor=-Infinity;
    for(const node of col){
      node.x=ngOrigin(node.type,x);
      node.y=Math.max(ys.get(node),floor);
      floor=ngGridUp(node.y+ngHOf(node)+40);
    }
    x=ngGridUp(Math.max(...col.map(node=>node.x+ngWOf(node)))+72);
  }
  for(const [f,kids] of fr)ngFrameFit(f,kids)})}
// ---------- frames: a named box behind nodes. Its title moves it with the nodes inside, its corner resizes it ----------
function ngFrameEl(g,n){const d=el('div','ng-frame'+(ngSel.has(n.id)?' sel':''));d.dataset.id=n.id;Object.assign(d.style,{left:n.x+'px',top:n.y+'px',width:(n.w||360)+'px',height:(n.h||220)+'px'});
  const hd=el('div','ng-fhd'),nm=el('span');nm.textContent=n.label||'Frame';hd.append(nm);d.append(hd,el('div','ng-fz'));
  nm.addEventListener('dblclick',ev=>{ev.stopPropagation();const f=el('input','ng-ren');f.value=nm.textContent;nm.replaceWith(f);f.focus();f.select();let done=false;
    const end=ok=>{if(done)return;done=true;if(ok&&f.value.trim())ngEdit('rename frame',()=>{n.label=f.value.trim()});else ngDraw(true)};
    f.addEventListener('keydown',e2=>{e2.stopPropagation();if(e2.key==='Enter')end(true);if(e2.key==='Escape')end(false)});f.addEventListener('blur',()=>end(true));f.addEventListener('pointerdown',e2=>e2.stopPropagation())});
  d.addEventListener('contextmenu',ev=>{ev.preventDefault();ev.stopPropagation();if(ngEatMenu)return;openMenu(ev.clientX,ev.clientY,[{label:'Fit to nodes',action:()=>ngEdit('fit frame',()=>ngFrameFit(n,ngFrameKids(g,n)))},{label:'Delete frame',action:()=>ngEdit('delete frame',g2=>{g2.nodes=g2.nodes.filter(x=>x!==n)})}])});
  return d}
function ngFrameKids(g,f){const w=f.w||360,h=f.h||220;return g.nodes.filter(n=>n.type!=='frame'&&n.x>=f.x&&n.y>=f.y&&n.x+ngWOf(n)<=f.x+w&&n.y+Math.min(ngHOf(n),40)<=f.y+h)}
function ngFrameFit(f,kids){if(!kids.length)return;const x0=Math.min(...kids.map(n=>n.x)),y0=Math.min(...kids.map(n=>n.y)),x1=Math.max(...kids.map(n=>n.x+ngWOf(n))),y1=Math.max(...kids.map(n=>n.y+ngHOf(n)));
  f.x=x0-24;f.y=y0-44;f.w=x1-x0+48;f.h=y1-y0+68}
function ngFramePointer(ev,g){const fe=ev.target.closest('.ng-frame');if(!fe||ev.target.closest('.ng-node'))return false;const f=ngNode(g,fe.dataset.id);if(!f)return false;
  const z=ev.target.closest('.ng-fz'),hd=ev.target.closest('.ng-fhd');if(!z&&!hd)return false;ev.preventDefault();
  if(ev.ctrlKey||ev.shiftKey){ngSel.has(f.id)?ngSel.delete(f.id):ngSel.add(f.id)}else ngSel=new Set([f.id]);
  const s0=JSON.stringify(g),x0=ev.clientX,y0=ev.clientY,f0={x:f.x,y:f.y,w:f.w||360,h:f.h||220},kids=z?[]:ngFrameKids(g,f),k0=kids.map(n=>[n.x,n.y]);let moved=false;
  const mv=e2=>{const dx=(e2.clientX-x0)/ngCam.z,dy=(e2.clientY-y0)/ngCam.z;if(!moved&&Math.hypot(dx,dy)<3)return;moved=true;
    if(z){
      f.w=Math.max(128,ngGrid(f0.w+dx));
      f.h=Math.max(80,ngGrid(f0.h+dy));
    }else{
      f.x=ngGrid(f0.x+dx);
      f.y=ngGrid(f0.y+dy);
      kids.forEach((n,i)=>{n.x=k0[i][0]+f.x-f0.x;n.y=k0[i][1]+f.y-f0.y});
    }
    ngDraw(true)};
  ngGesture(ev,g,mv,ok=>{
    if(!ok)Object.assign(g,JSON.parse(s0));
    else if(moved)ngRecord(g,s0,z?'resize frame':'move frame');
    ngDraw(true);
  });
  return true;
}
function ngAddFrame(){const t=ngTarget();if(!t)return;ngEdit('add frame',g=>{const kids=g.nodes.filter(n=>ngSel.has(n.id)&&n.type!=='frame');
  const r=ngView.getBoundingClientRect(),f=ngNewNode(g,'frame',Math.round((lastPtr[0]-r.left-ngCam.x)/ngCam.z),Math.round((lastPtr[1]-r.top-ngCam.y)/ngCam.z));f.w=360;f.h=220;f.label='Frame';
  g.nodes.splice(g.nodes.indexOf(f),1);g.nodes.unshift(f);if(kids.length)ngFrameFit(f,kids);ngSel=new Set([f.id])})}
// ---------- Ctrl+right drag = knife (cuts the links it crosses), Shift+right drag = a reroute on each link it crosses ----------
function ngSegX(a,b,c,d){const r=[b[0]-a[0],b[1]-a[1]],s=[d[0]-c[0],d[1]-c[1]],den=r[0]*s[1]-r[1]*s[0];if(Math.abs(den)<1e-9)return null;
  const t=((c[0]-a[0])*s[1]-(c[1]-a[1])*s[0])/den,u=((c[0]-a[0])*r[1]-(c[1]-a[1])*r[0])/den;return t>=0&&t<=1&&u>=0&&u<=1?[a[0]+t*r[0],a[1]+t*r[1]]:null}
function ngCutLine(ev,g,mode){ev.preventDefault();ev.stopPropagation();ngEatMenu=true;const a=ngWorldAt(ev);let b=a;
  const ln=document.createElementNS(svgNS,'path');ln.classList.add('cut');ngSvg.append(ln);
  const mv=e2=>{b=ngWorldAt(e2);if(!ln.isConnected)ngSvg.append(ln);ln.setAttribute('d',`M${a[0]},${a[1]} L${b[0]},${b[1]}`)};
  const end=ok=>{ln.remove();setTimeout(()=>{ngEatMenu=false},400);if(!ok)return;
    const hits=[];for(const L2 of ngLinks)for(let i=1;i<L2.pts.length;i++){const x=ngSegX(a,b,L2.pts[i-1],L2.pts[i]);if(x){hits.push([L2,x]);break}}if(!hits.length)return;
    if(mode==='cut')ngEdit('cut links',g2=>{for(const [L2] of hits){const n=ngNode(g2,L2.to);if(n)delete (L2.kind==='v'?n.vin:n.inp)[L2.k]}});
    else ngEdit('add reroutes',graph=>{
      ngSel.clear();
      for(const [link,point] of hits)ngRerouteAt(graph,link,point);
    });
  };
  ngGesture(ev,g,mv,end);
}
ngHost.addEventListener('contextmenu',ev=>{if(ngEatMenu){ev.preventDefault();ev.stopPropagation()}},true); // no menu after a knife / reroute line
// ---------- the graph picker at the top of the Nodes panel (Magnus: like Blender's data block, also with no layer) ----------
var ngHead=el('div','ng-head'),ngHeadSig='';document.getElementById('hold').append(ngHead);
function ngHeadPick(g){const t=ngTarget();if(ngPin)ngPin=g.id;else if(t&&t.e)pChange('use Effect Nodes',()=>{t.e.values.graph=g.id},true);ngCur=g.id;ngHeadSig='';ngDraw(true);panelBuild()}
// New Effect Nodes (Magnus): the new graph goes on every selected layer as an Effect Nodes effect (one undo step); no layer = just the graph
function ngNewOnLayers(){const g=ngNew(),ls=(selSet&&selSet.size?[...selSet]:sel?[sel]:[]).filter(L=>L&&Array.isArray(L.effects));
  if(ls.length){const mods=[];let mine=null;for(const L of ls){const from={fx:JSON.stringify(L.effects)},inst=newInstance('effect_nodes');inst.values.graph=g.id;L.effects=[...L.effects,inst];mods.push({L,from,to:{fx:JSON.stringify(L.effects)}});if(L===sel)mine=inst}
    pushMulti(mods,'new Effect Nodes');if(mine){P.selected=mine.uid;sel.fxExp=mine.uid}dirty=true;panelBuild();if(typeof tlRender==='function')tlRender(true)}
  if(ngPin)ngPin=g.id;ngCur=g.id;ngHeadSig='';ngDraw(true)}
function ngPinToggle(){const t=ngTarget();ngPin=ngPin?null:t?t.g.id:null;ngHeadSig='';ngDraw(true)}
(function ngPlace(){requestAnimationFrame(ngPlace);const a=ngHost.closest('.area'),head=a&&a.querySelector('.ahead'),hold=document.getElementById('hold');
  if(head){if(ngHead.parentElement!==head){head.append(ngHead);head.classList.add('ng-hashead')}}else if(ngHead.parentElement!==hold)hold.append(ngHead);
  if(!head)return;const t=ngTarget(),sig=JSON.stringify([t&&t.g.id,t&&t.g.name,t&&t.e&&t.e.uid,ngPin,t?ngUsers(t.g):0,NG.length]);if(sig===ngHeadSig)return;ngHeadSig=sig;
  ngHead.innerHTML='';ngHead.append(ngPickerEl({g:()=>t&&t.g,pick:ngHeadPick,newG:ngNewOnLayers,users:()=>t&&t.e?ngUsers(t.g):0,
    single:()=>{if(t&&t.e){const c=ngClone(t.g);pChange('make single user',()=>{t.e.values.graph=c.id},true);ngHeadSig=''}},pin:ngPinToggle}))})();
// ---------- preview (Magnus): a graph that the shown layer does not use runs on the selected layer (or a test image) here only ----------
var ngPrevCv=ngHost.querySelector('.ng-prev'),ngPrevSig='',ngP8=null,ngTestTex=null;
function ngTestTexture(){if(ngTestTex)return ngTestTex;const c=document.createElement('canvas');c.width=512;c.height=288;const x=c.getContext('2d');
  const gr=x.createLinearGradient(0,0,512,0);gr.addColorStop(0,'#000');gr.addColorStop(1,'#fff');x.fillStyle=gr;x.fillRect(0,0,512,96); // tokens-ok: content (the test image)
  ['#e5484d','#f5d90a','#30a46c','#0091ff','#8e4ec6','#ffffff'].forEach((cl,i)=>{x.fillStyle=cl;x.fillRect(i*512/6,96,512/6+1,96)}); // tokens-ok: content
  for(let i=0;i<16;i++)for(let j=0;j<3;j++){x.fillStyle=(i+j)%2?'#202020':'#c8c8c8';x.fillRect(i*32,192+j*32,32,32)} // tokens-ok: content
  const t=gl.createTexture();gl.bindTexture(gl.TEXTURE_2D,t);gl.texImage2D(gl.TEXTURE_2D,0,gl.RGBA,gl.RGBA,gl.UNSIGNED_BYTE,c);
  gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_MIN_FILTER,gl.LINEAR);gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_WRAP_S,gl.CLAMP_TO_EDGE);gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_WRAP_T,gl.CLAMP_TO_EDGE);
  return ngTestTex={tex:t,w:512,h:288}}
function ngPreviewTick(){if(!ngPrevCv)return;const t=ngTarget(),show=!!(t&&!t.e);if(ngPrevCv.hidden===show)ngPrevCv.hidden=!show;if(!show){ngPrevSig='';return}
  const L=sel&&sel.tex&&sel.w?sel:null,sig=JSON.stringify([t.g.nodes,t.g.inputs,L&&L.uid,L&&L.srcVer,T]);if(sig===ngPrevSig)return;ngPrevSig=sig;try{ngPreviewDraw(t.g,L)}catch(err){console.warn('preview',err)}}
function ngPreviewDraw(g,L){if(!fxInit())return;const src=L?{tex:L.tex,w:L.w,h:L.h}:ngTestTexture(),W=Math.max(1,Math.round(Math.min(320,src.w))),H=Math.max(1,Math.round(W*src.h/src.w));
  gl.disable(gl.BLEND);gl.bindBuffer(gl.ARRAY_BUFFER,fxTri);gl.enableVertexAttribArray(0);gl.vertexAttribPointer(0,2,gl.FLOAT,false,0,0);
  const r0=FXR.rect;FXR.rect=[0,0,1,1];NG_HOST=L;let out;
  try{const a=target('ngp_a',W,H);pass('decode',a,{u_t:src.tex,u_rect:[0,0,1,1]});out=ngRender(a,{effect:'effect_nodes',uid:'ngprev',values:{graph:g.id,amount:100,blend:'normal'}},W,H,'ngp_o',W/src.w)}
  finally{NG_HOST=null;FXR.rect=r0}
  if(!ngP8||ngP8.w!==W||ngP8.h!==H){freeTarget(ngP8);ngP8=makeTarget(W,H,true)}
  pass('encode',ngP8,{u_t:out.tex});const px=new Uint8Array(W*H*4);gl.bindFramebuffer(gl.FRAMEBUFFER,ngP8.fb);gl.readPixels(0,0,W,H,gl.RGBA,gl.UNSIGNED_BYTE,px);gl.bindFramebuffer(gl.FRAMEBUFFER,null);
  ngPrevCv.width=W;ngPrevCv.height=H;ngPrevCv.getContext('2d').putImageData(new ImageData(new Uint8ClampedArray(px.buffer),W,H),0,0);dirty=true}
// ---------- commands (search; no new keys) ----------
var ngCmd=(id,name,aliases,run)=>COMMANDS.push({id,name,aliases:[...aliases,'node','nodes'],panels:['nodes'],run});
ngCmd('nodes.add_math','Add Math node',['math','add','subtract','multiply','divide','power','calculate','operation','value'],()=>{ngSelPrev=new Set(ngSel);ngAddNode('math')});
ngCmd('nodes.add_reroute','Add Reroute',['reroute','route','dot','knot','elbow'],()=>{ngSelPrev=new Set();ngAddNode('reroute')});
ngCmd('nodes.add_frame','Add Frame',['frame','box','organize','comment','group'],ngAddFrame);
ngCmd('nodes.add_inputs','Add Inputs node',['inputs','input','group input','exposed','expose'],()=>{ngSelPrev=new Set();ngAddNode('inputs')});
ngCmd('nodes.add_layer_input','Add layer input',['layer','matte','track matte','image input','input'],()=>ngEdit('layer input',g=>{ngInputsNode(g,g.nodes.find(n=>n.type==='in'));ngNewInput(g,{name:'Layer',type:'layer',p:{id:'layer',type:'layer'},def:null,mode:'comp'})}));
ngCmd('nodes.arrange','Arrange nodes',['arrange','align','tidy','clean up','layout','auto','straighten','organize'],ngArrange);
ngCmd('nodes.pull_out','Pull out of chain',['pull','detach','extract','disconnect','remove from chain','take out'],ngPullOut);
ngCmd('nodes.new_graph','New Effect Nodes',['new','graph','node graph','create','data block','effect nodes'],ngNewOnLayers);
ngCmd('nodes.duplicate_graph','Duplicate Effect Nodes',['duplicate','copy','graph','node graph','effect nodes'],()=>{const t=ngTarget();if(t)ngHeadPick(ngClone(t.g))});
ngCmd('nodes.pin','Pin Effect Nodes',['pin','lock','keep','graph','node graph','effect nodes'],ngPinToggle);
