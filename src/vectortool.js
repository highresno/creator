// ---------- Vector shapes 3/3: Pen, Direct selection, Rectangle, Ellipse, Polygon, Star, and the handles on a picked shape ----------
// V (Selection) moves a whole shape, A (Direct selection) picks single points and handles (Magnus 2026-12-22). Drawing goes into the
// selected Vector layer or the active mask; with a normal layer selected it starts a mask on it; with nothing it makes a Vector layer.
// Everything below thinks in SCREEN px for what the pointer can reach, and in the host's own px for what is stored.

// host px -> comp px. On a 3D layer it is a view in perspective: {h: 9 numbers} (c3H), so always go through vcAp, vcMul, vcInv and vcBy, never the numbers
const vcFlat=H=>lyMul(lyPM(H),lyLocal(exReady&&H.exp?exView(H):H)); // without 3D: how a mask lies on the layer it follows
const vcW=H=>c3On(H)?{h:c3H(H)}:vcFlat(H);
const vcAp=(m,x,y)=>{if(!m.h)return lyApply(m,x,y);const h=m.h,w=h[2]*x+h[5]*y+h[8],k=m.inv?w:Math.max(w,C3_NEAR);return [(h[0]*x+h[3]*y+h[6])/k,(h[1]*x+h[4]*y+h[7])/k]};
const vcMul=(m,n)=>m.h?{h:[0,1,2].flatMap(c=>[0,1,2].map(r=>m.h[r]*n[c*2]+m.h[3+r]*n[c*2+1]+(c===2?m.h[6+r]:0)))}:lyMul(m,n);
const vcInv=m=>m.h?{h:c3Inv3(m.h)||[1,0,0,0,1,0,0,0,1],inv:true}:lyInv(m);
const vcBy=(im,x,y,dx,dy)=>{const a=vcAp(im,x,y),b=vcAp(im,x+dx,y+dy);return [b[0]-a[0],b[1]-a[1]]}; // a move on the screen as a move in the shape
const vcArea=(im,x,y)=>{const a=vcBy(im,x,y,1,0),b=vcBy(im,x,y,0,1);return Math.sqrt(Math.abs(a[0]*b[1]-a[1]*b[0]))||1}; // how many of the shape's px one comp px is there
const vcZ=(H,W=vcW(H))=>cam.zoom*(W.h?c3Mag(H):Math.hypot(W[0],W[1])||1e-6); // screen px per host px
const vcSM=(H,e)=>vcMul(vcW(H),vcMat(e.values)); // a shape's px -> comp px
const vcVec=(m,x,y)=>[m[0]*x+m[2]*y,m[1]*x+m[3]*y];
const vcScr=()=>{const c=shown(performance.now()),[ox,oy]=originOf(c);return (x,y)=>[ox+x*c.zoom,oy+y*c.zoom]};
const VC_R=8; // css px within which a point is hit

// ---------- picked points: shape uid -> their numbers ----------
let vcSel=new Map(),vcSelH=null;
const vcSelOf=(H,e)=>{if(vcSelH!==H)return new Set();const s=vcSel.get(e.uid);if(!s)return new Set();const n=vcDots(e.values).p.length;return new Set([...s].filter(i=>i<n))};
const vcSelCount=H=>vcShapes(H).reduce((n,e)=>n+vcSelOf(H,e).size,0);
function vcSelSet(H,map){vcSelH=H;vcSel=map;dirty=true;if(H&&H.mask)panelBuild()}

// ---------- the handles (gizmo) stand on the picked shapes or points: a stand-in the move / scale / rotate code takes for a layer ----------
function vcGiz(H,uids,pts){const one=!pts&&uids.length===1,at=uid=>vcShape(H,uid);
  const g={giz:true,H,uid:'giz',name:'shape',parent:'*',_pm:()=>vcW(H),ax:0,ay:0,op:1,tw:undefined,others:()=>[],get d3(){return c3On(H)},set d3(v){}};
  if(one){const v=()=>at(uids[0]).values;g.box=vpBox(vpFlat(vcBase(v()),.5).l)||[0,0,0,0];
    const f=(k,id,q)=>Object.defineProperty(g,k,{enumerable:true,get:()=>v()[id]/q,set:x=>{v()[id]=x*q}});f('px','sh_x',1);f('py','sh_y',1);f('sx','sh_sx',100);f('sy','sh_sy',100);f('rot','sh_rot',1)}
  else{ // several: one box around them all, turned and scaled around its middle
    const items=pts?vcShapes(H).filter(e=>pts.get(e.uid)?.size).map(e=>({u:e.uid,m:vcMat(e.values),set:pts.get(e.uid),v:{...e.values,sh_path:vcDots(e.values)}})):uids.map(u=>({u,v:{...at(u).values}}));
    const b=vpBox(pts?items.flatMap(o=>[...o.set].map(i=>lyApply(o.m,...o.v.sh_path.p[i]))):items.flatMap(o=>vpFlat(vcOutline(o.v),1).l))||[0,0,0,0],cx=(b[0]+b[2])/2,cy=(b[1]+b[3])/2;
    g.box=[b[0]-cx,b[1]-cy,b[2]-cx,b[3]-cy];const s={px:cx,py:cy,sx:1,sy:1,rot:0};
    const put=()=>{const c=Math.cos(s.rot*D2R),n=Math.sin(s.rot*D2R),m=lyMul([c*s.sx,n*s.sx,-n*s.sy,c*s.sy,s.px,s.py],[1,0,0,1,-cx,-cy]);
      for(const o of items){const v=at(o.u).values;if(pts){const q=lyMul(lyInv(o.m),lyMul(m,o.m));vcToPath(H,at(o.u));v.sh_path={c:o.v.sh_path.c,p:o.v.sh_path.p.map((p,i)=>o.set.has(i)?[...lyApply(q,p[0],p[1]),...vcVec(q,p[2],p[3]),...vcVec(q,p[4],p[5]),p[6]||0]:p)}}
        else{const p=vcAp(m,o.v.sh_x,o.v.sh_y);v.sh_x=p[0];v.sh_y=p[1];v.sh_sx=o.v.sh_sx*s.sx;v.sh_sy=o.v.sh_sy*s.sy;v.sh_rot=o.v.sh_rot+s.rot}}};
    for(const k in s)Object.defineProperty(g,k,{enumerable:true,get:()=>s[k],set:x=>{if(s[k]===x)return;s[k]=x;put()}})}
  g.w=g.box[2]-g.box[0];g.h=g.box[3]-g.box[1];g.pts=!!pts;
  g.done=(ok,label)=>{if(ok)pushUndo(H,g.from,stateOf(H),label,'shapes and points on this layer');else applyState(H,g.from);panelBuild();dirty=true;tlRender(true)};return g}
// what G, R, S and the handles act on: `sel`, or the picked shapes / points on it
var gizSel=()=>{if(mv&&mv.L.giz)return mv.L;const H=vcReady&&vcHost();if(!H)return sel;if(ViewTools.cur==='direct'&&vcSelCount(H)>1)return vcGiz(H,[],new Map(vcShapes(H).map(e=>[e.uid,vcSelOf(H,e)])));
  const u=vcPicked(H).filter(id=>vcBase(vcShape(H,id).values).p.length);return u.length?vcGiz(H,u):sel};

// ---------- Selection (V) on the shapes of the selected layer or mask: click picks, drag moves ----------
function vcDown(ev,wx,wy){const H=vcHost();if(!H)return false;const [x,y]=worldToLocal(H,wx,wy),e=vcShapeAt(H,x,y,5*dpr/vcZ(H));if(!e)return false;
  ev.preventDefault();const add=ev.ctrlKey||ev.metaKey||ev.shiftKey,was=vcPicked(H),on=was.includes(e.uid);
  if(add)vcPick(H,on?was.filter(u=>u!==e.uid):[...was,e.uid]);else if(!on)vcPick(H,[e.uid]);if(add&&on)return true;
  const x0=ev.clientX,y0=ev.clientY;let moved=false;
  txFollow(e2=>{if(!moved&&Math.hypot(e2.clientX-x0,e2.clientY-y0)>4){moved=true;begin(gizSel(),'move','drag',wx,wy)}if(mv){mouse=dev(e2);update(...worldAt(...dev(e2)),e2)}},ok=>{if(mv)endMove(ok);else if(ok&&on&&!add&&was.length>1)vcPick(H,[e.uid])});return true}

// ---------- what the pointer is over ----------
const vcNearTo=(a,b,r=VC_R)=>Math.hypot(a[0]-b[0],a[1]-b[1])<=r*dpr;
// {e, i, part: 'point' | 'in' | 'out' | 'grad0' | 'grad1'}
function vcPointAt(H,p){const scr=vcScr(),me=[p.sx,p.sy],picked=vcPicked(H),es=[...vcShapes(H)].filter(e=>e.enabled).reverse().sort((a,b)=>picked.includes(b.uid)-picked.includes(a.uid));
  for(const e of es){const m=vcSM(H,e),P=vcDots(e.values).p;for(const i of vcSelOf(H,e)){const q=P[i];for(const [part,k] of [['out',4],['in',2]])if(Math.hypot(q[k],q[k+1])>1e-6&&vcNearTo(scr(...vcAp(m,q[0]+q[k],q[1]+q[k+1])),me))return {e,i,part}}}
  for(const e of es){const m=vcSM(H,e),P=vcDots(e.values).p;for(let i=P.length-1;i>=0;i--)if(vcNearTo(scr(...vcAp(m,P[i][0],P[i][1])),me))return {e,i,part:'point'}}
  for(const e of es)if(picked.includes(e.uid)){const g=vcGradLine(H,e);if(g)for(const k of [1,0])if(vcNearTo(scr(...g[k]),me))return {e,part:'grad'+k}}
  return null}
function vcSegAt(H,p){const scr=vcScr(),picked=vcPicked(H);let best=null;for(const e of vcShapes(H)){if(!e.enabled)continue;const m=vcSM(H,e),n=vpNear(vcDots(e.values),p.sx,p.sy,q=>scr(...vcAp(m,...q)));if(n&&n.d<=6*dpr&&(!best||n.d<best.d-(picked.includes(e.uid)?1:0)))best={e,...n}}return best}
// the two ends of a shape's gradient line, comp px
function vcGradLine(H,e){const v=e.values;if(H.mask?v.sh_form!=='gradient':!vcTone(v)||![v.sh_fill,v.sh_stroke].some(x=>x==='linear'||x==='radial'))return null;const it=vcGeo(H).list.find(x=>x.e===e);if(!it)return null;const b=it.box,W=vcW(H);
  return [[v.sh_gx0,v.sh_gy0],[v.sh_gx1,v.sh_gy1]].map(([x,y])=>vcAp(W,(b[0]+b[2])/2+(b[2]-b[0])*x/100,(b[1]+b[3])/2+(b[3]-b[1])*y/100))}

// Ctrl: snap a comp point to the comp's edges and middle, the ruler guides and the host's other points
function vcSnap(H,x,y,zoom,skip){const thr=S.snapPx*dpr/zoom,out=[x,y];guides=[];
  for(const [k,axis,full] of [[0,'x',comp.w],[1,'y',comp.h]]){const ts=[0,full/2,full,...rgTargets(axis)];if(H)for(const e of vcShapes(H)){const m=vcSM(H,e);vcDots(e.values).p.forEach((q,i)=>{if(!(skip&&skip(e,i)))ts.push(vcAp(m,q[0],q[1])[k])})}
    let b=null;for(const t of ts){const d=Math.abs(t-out[k]);if(d<=thr&&(!b||d<b.d))b={d,t}}if(b){out[k]=b.t;guides.push({[axis]:b.t})}}
  return out}
const vcLock=(x,y)=>{const l=Math.hypot(x,y),a=Math.round(Math.atan2(y,x)/(Math.PI/4))*Math.PI/4,c=Math.cos(a),s=Math.sin(a),d=x*c+y*s;return [c*d,s*d]}; // Shift: 45° steps
// one drag on a host = one undo step; cancelled = as it was
function vcDrag(H,label,move,o={}){const from=o.from||stateOf(H);let moved=!!o.moved;
  return {move:(ev,p)=>{moved=true;guides=[];move(ev,p);dirty=true;panelRefresh()},
    up:(ev,p)=>{guides=[];if(moved){o.end&&o.end();pushUndo(H,from,stateOf(H),label,'shapes and points on this layer');if(!H.mask||o.end)panelBuild();else panelRefresh();tlRender(true)}else if(o.tap)o.tap(ev,p)},
    cancel:()=>{guides=[];applyState(H,from);o.back&&o.back();panelBuild();tlRender(true)}}}
const vcPut=(e,i,q)=>{const P=e.values.sh_path;e.values.sh_path={c:P.c,p:P.p.map((x,k)=>k===i?q:x)}};
// a handle is dragged to (x,y) from its point. Its other side follows on the same line while the point is smooth, unless Alt
function vcHandle(q,part,x,y,follow){const a=part==='out'?4:2,b=6-a,r=[...q];r[a]=x;r[a+1]=y;if(follow){const l=Math.hypot(q[b],q[b+1]),n=Math.hypot(x,y)||1;r[b]=-x/n*l;r[b+1]=-y/n*l}return r}

// ---------- A = Direct selection ----------
function vcDirectDown(ev,p){const H=vcHost(),add=ev.shiftKey||ev.ctrlKey||ev.metaKey,hitP=H&&vcPointAt(H,p);
  if(hitP&&hitP.part.startsWith('grad')){const {e,part}=hitP,b=vcGeo(H).list.find(x=>x.e===e).box,k=part[4],uid=e.uid;return vcDrag(H,'gradient',(e2,q)=>{let [x,y]=[q.x,q.y];if(e2.ctrlKey)[x,y]=vcSnap(H,x,y,q.zoom);[x,y]=worldToLocal(H,x,y);const v=vcShape(H,uid).values;
      v['sh_gx'+k]=round1((x-(b[0]+b[2])/2)/(b[2]-b[0]||1)*100);v['sh_gy'+k]=round1((y-(b[1]+b[3])/2)/(b[3]-b[1]||1)*100)})}
  if(hitP&&hitP.part!=='point'){const {e,i,part}=hitP,uid=e.uid,q0=vcDots(e.values).p[i],smooth=vpSmooth(q0),im=vcInv(vcSM(H,e)),from=stateOf(H);
    return vcDrag(H,'handle',(e2,c)=>{const x=vcShape(H,uid);vcToPath(H,x);let [a,b]=vcAp(im,c.x,c.y);a-=q0[0];b-=q0[1];if(e2.shiftKey)[a,b]=vcLock(a,b);vcPut(x,i,vcHandle(q0,part,a,b,smooth&&!e2.altKey))},{from})}
  if(hitP){const {e,i}=hitP,uid=e.uid;if(!vcPicked(H).includes(uid))vcPick(H,add?[...vcPicked(H),uid]:[uid]);
    if(ev.altKey)return vcCorner(H,uid,i);
    let s=vcSelOf(H,e),drop=false;const map=new Map(vcShapes(H).map(x=>[x.uid,vcSelOf(H,x)]));
    if(add){if(s.has(i))drop=true;else s.add(i);map.set(uid,s)}else if(!s.has(i)){map.clear();map.set(uid,new Set([i]))}vcSelSet(H,map);
    const start=new Map([...map].filter(([,q])=>q.size).map(([u,q])=>{const x=vcShape(H,u);return [u,{set:q,P:vcDots(x.values),im:vcInv(vcSM(H,x))}]})),at0=vcAp(vcSM(H,e),...vcDots(e.values).p[i]);
    return vcDrag(H,'move points',(e2,c)=>{let dx=c.x-p.x,dy=c.y-p.y;if(e2.shiftKey)Math.abs(dx)>Math.abs(dy)?dy=0:dx=0;
        if(e2.ctrlKey){const q=vcSnap(H,at0[0]+dx,at0[1]+dy,c.zoom,(x,k)=>map.get(x.uid)?.has(k));dx=q[0]-at0[0];dy=q[1]-at0[1]}
        for(const [u,o] of start){const x=vcShape(H,u),d=vcBy(o.im,p.x,p.y,dx,dy);vcToPath(H,x);x.values.sh_path={c:o.P.c,p:o.P.p.map((q,k)=>o.set.has(k)?[q[0]+d[0],q[1]+d[1],...q.slice(2)]:q)}}},
      {tap:()=>{if(drop){s=new Set(s);s.delete(i);map.set(uid,s);vcSelSet(H,map)}else if(!add)vcSelSet(H,new Map([[uid,new Set([i])]]))}})}
  const seg=H&&vcSegAt(H,p);
  if(seg){const {e,i,t}=seg,uid=e.uid;if(!vcPicked(H).includes(uid))vcPick(H,add?[...vcPicked(H),uid]:[uid]);const P=vcDots(e.values),n=P.p.length,j=(i+1)%n,im=vcInv(vcSM(H,e)),line=vpStraight(vpSeg(P,i));
    return vcDrag(H,line?'move segment':'bend',(e2,c)=>{const x=vcShape(H,uid);vcToPath(H,x);let dx=c.x-p.x,dy=c.y-p.y;if(e2.shiftKey)Math.abs(dx)>Math.abs(dy)?dy=0:dx=0;const d=vcBy(im,p.x,p.y,dx,dy),u=clamp(t,.05,.95);
        // a straight side moves with its two ends; a curve bends so that the grabbed spot follows the pointer
        const w=u<=.5?(1-u)<1?Math.pow(1-u,3)/2:1:0,k=u<1/6?0:u<.5?Math.pow((6*u-1)/2,3)/2:u<5/6?(1-Math.pow((6*(1-u)-1)/2,3))/2+.5:1,f0=(1-k)/(3*u*(1-u)*(1-u)),f1=k/(3*u*u*(1-u));
        x.values.sh_path={c:P.c,p:P.p.map((q,a)=>line?a===i||a===j?[q[0]+d[0],q[1]+d[1],...q.slice(2)]:q:a===i?[...q.slice(0,4),q[4]+d[0]*f0,q[5]+d[1]*f0,q[6]||0]:a===j?[q[0],q[1],q[2]+d[0]*f1,q[3]+d[1]*f1,...q.slice(4)]:q)}},
      {tap:()=>vcSelSet(H,new Map())})}
  const under=H&&vcShapeAt(H,...worldToLocal(H,p.x,p.y),5*dpr/p.zoom);
  if(under){const uid=under.uid;if(!vcPicked(H).includes(uid)||add)vcPick(H,add?[...new Set([...vcPicked(H),uid])]:[uid]);vcSelSet(H,new Map());let g=null;const from=stateOf(H);
    return vcDrag(H,'move shape',(e2,c)=>{g=g||vcGiz(H,vcPicked(H));let dx=c.x-p.x,dy=c.y-p.y;if(e2.shiftKey)Math.abs(dx)>Math.abs(dy)?dy=0:dx=0;const s=g.s0||(g.s0=[g.px,g.py]),d=vcBy(vcInv(vcW(H)),p.x,p.y,dx,dy);g.px=s[0]+d[0];g.py=s[1]+d[1]},{from})}
  const L=hit(p.x,p.y);
  if(L&&L!==sel){selOnly(L);panelBuild();tlRender(true);if(L.kind==='Vector'){const e=vcShapeAt(L,...worldToLocal(L,p.x,p.y),5*dpr/p.zoom);if(e)vcPick(L,[e.uid])}return true}
  // empty: a box around points
  vcBox={x0:p.x,y0:p.y,x1:p.x,y1:p.y,on:false};const was=H?new Map(vcShapes(H).map(x=>[x.uid,vcSelOf(H,x)])):new Map();
  return {move:(e2,c)=>{vcBox.x1=c.x;vcBox.y1=c.y;vcBox.on=true;dirty=true;if(!H)return;const [a,b,c2,d]=[Math.min(p.x,c.x),Math.min(p.y,c.y),Math.max(p.x,c.x),Math.max(p.y,c.y)],map=new Map();
      for(const e of vcShapes(H)){if(!e.enabled)continue;const m=vcSM(H,e),s=new Set(add?was.get(e.uid):[]);vcDots(e.values).p.forEach((q,i)=>{const [x,y]=vcAp(m,q[0],q[1]);if(x>=a&&x<=c2&&y>=b&&y<=d)s.add(i)});if(s.size)map.set(e.uid,s)}vcSelH=H;vcSel=map},
    up:()=>{const on=vcBox.on;vcBox=null;if(!on&&H&&vcSelCount(H))vcSelSet(H,new Map());else if(!on&&!add&&!L)selOnly(null);else if(on&&vcSel.size)vcPick(H,[...vcSel.keys()]);dirty=true},cancel:()=>{vcBox=null;if(H)vcSelSet(H,was)}}}
let vcBox=null;
// Alt on a point: a click makes a smooth point sharp or the other way, a drag pulls out two new handles
function vcCorner(H,uid,i){const e=vcShape(H,uid),im=vcInv(vcSM(H,e)),q0=vcDots(e.values).p[i];vcSelSet(H,new Map([[uid,new Set([i])]]));
  return vcDrag(H,'handle',(e2,c)=>{const x=vcShape(H,uid);vcToPath(H,x);let [a,b]=vcAp(im,c.x,c.y);a-=q0[0];b-=q0[1];if(e2.shiftKey)[a,b]=vcLock(a,b);vcPut(x,i,[q0[0],q0[1],-a,-b,a,b,q0[6]||0])},{tap:()=>vcFlip(H,uid,i)})}
function vcFlip(H,uid,i){vcEdit(H,'corner',()=>{const x=vcShape(H,uid);vcToPath(H,x);const P=x.values.sh_path,q=P.p[i];vcPut(x,i,vpCorner(q)?vpMakeSmooth(P,i):[q[0],q[1],0,0,0,0,q[6]||0])})}
function vcAddPoint(H,uid,i,t){vcEdit(H,'add point',()=>{const x=vcShape(H,uid);vcToPath(H,x);vcPathAll(H,x,P=>vpInsert(P,i,t))});vcSelSet(H,new Map([[uid,new Set([i+1])]]))}
function vcDropPoints(H){const gone=[];vcEdit(H,'delete points',()=>{for(const e of vcShapes(H)){const s=vcSelOf(H,e);if(!s.size)continue;vcToPath(H,e);if(e.values.sh_path.p.length-s.size<2)gone.push(e.uid);else vcPathAll(H,e,P=>vpDrop(P,s))}
    H.effects=H.effects.filter(e=>!gone.includes(e.uid));for(const u of gone)fxKeysDrop(H,u)});vcSelSet(H,new Map());if(gone.length)panelBuild()}
// X and Delete over the viewer: points, else the picked shapes; false = the layer goes, as always
function vcDelKey(){const H=vcHost();if(!H)return false;if(ViewTools.cur==='direct'&&vcSelCount(H)){vcDropPoints(H);return true}const u=vcPicked(H);if(!u.length)return false;vcDelete(H,u);return true}
const vcDelCode=ev=>(ev.code==='KeyX'||ev.code==='Delete')&&!ev.ctrlKey&&!ev.altKey&&!ev.metaKey&&!ev.shiftKey;
const vcOver=()=>kmPanelAt(lastPtr[0],lastPtr[1])==='viewer';
function vcToolMenu(ev,p){const H=vcHost(),at=H&&vcPointAt(H,p);
  if(at&&at.part==='point'){const {e,i}=at,uid=e.uid;if(!vcSelOf(H,e).has(i)){if(!vcPicked(H).includes(uid))vcPick(H,[uid]);vcSelSet(H,new Map([[uid,new Set([i])]]))}const q=vcDots(e.values).p[i];
    openMenu(ev.clientX,ev.clientY,[{label:vpCorner(q)?'Make smooth':'Make corner',action:()=>vcFlip(H,uid,i)},{label:'Delete',kbd:'X',danger:true,action:()=>vcDropPoints(H)}]);return}
  const seg=H&&vcSegAt(H,p),e=seg?seg.e:H&&vcShapeAt(H,...worldToLocal(H,p.x,p.y),5*dpr/p.zoom);if(e){vcMenu(H,e,ev.clientX,ev.clientY);return}
  const L=hit(p.x,p.y);if(L)layerMenu(L,ev.clientX,ev.clientY,frameSelected)}

// ---------- where a drawing lands ----------
// {H} = that Vector layer or mask, {L} = a new mask on that layer, {} = a new Vector layer
function vcTarget(){const H=vcHost();if(H)return {H,F:H};if(sel&&sel!==comp&&layers.includes(sel)&&!tlLocked(sel)&&mskCan(sel))return {L:sel,F:sel};return {F:null}}
const vcToF=(F,x,y)=>F?worldToLocal(F,x,y):[x,y];
function vcCreate(t,form,vals,label){if(t.L)return mskDraw(t.L,form,vals);return vcAddShape(t.H||null,form,()=>vals,label)}

// ---------- P = Pen: click = corner, drag = curve, Alt = only the new handle, Shift = 45° steps, Ctrl = snap ----------
let vcPen=null; // {H, uid}: the open path that grows at its last point
function vcPenOn(){if(!vcPen)return null;const {H,uid}=vcPen,e=vcShape(H,uid);if(vcHost()!==H||!e||e.values.sh_form!=='path'||e.values.sh_path.c||!e.values.sh_path.p.length)return vcPen=null;return {H,e}}
function vcPenEnd(){if(!vcPen)return false;const {H,uid}=vcPen,e=vcShape(H,uid);vcPen=null;dirty=true;if(e&&e.values.sh_path.p.length<2)vcDelete(H,[uid]);return true}
function vcPenDown(ev,p){const on=vcPenOn(),scr=vcScr(),me=[p.sx,p.sy];let H=on?on.H:vcHost();
  const spot=(e2,q,prev)=>{let x=q.x,y=q.y;if(e2.shiftKey&&prev){const d=vcLock(x-prev[0],y-prev[1]);x=prev[0]+d[0];y=prev[1]+d[1]}else if(e2.ctrlKey)[x,y]=vcSnap(H,x,y,q.zoom);return [x,y]};
  // pull handles out of point i while the button is down
  const pull=(H,uid,i,from,label)=>{const c0=[p.x,p.y];let far=false;const h=vcDrag(H,label,(e2,c)=>{const x=vcShape(H,uid),m=vcSM(H,x),im=vcInv(m),q=vcPen0;if(!far&&Math.hypot(c.x-c0[0],c.y-c0[1])*c.zoom<4*dpr)return;far=true;
        const o=vcAp(im,c.x,c.y);let a=o[0]-q[0],b=o[1]-q[1];if(e2.shiftKey)[a,b]=vcLock(a,b);vcPut(x,i,i===0&&x.values.sh_path.c?[q[0],q[1],-a,-b,...q.slice(4)]:e2.altKey?[...q.slice(0,4),a,b,0]:[q[0],q[1],-a,-b,a,b,0])},
      {from,moved:true,end:()=>vcCentre(H,vcShape(H,uid))});const vcPen0=vcShape(H,uid).values.sh_path.p[i];return h};
  if(on){const {e}=on,P=e.values.sh_path,m=vcSM(H,e),n=P.p.length,uid=e.uid;
    if(n>1&&vcNearTo(scr(...vcAp(m,...P.p[0])),me)){const from=stateOf(H);vcPathAll(H,e,q=>({c:true,p:q.p}));vcPen=null;dirty=true;return pull(H,uid,0,from,'close path')}
    if(vcNearTo(scr(...vcAp(m,...P.p[n-1])),me)){const from=stateOf(H),q=P.p[n-1];vcPut(e,n-1,[...q.slice(0,4),0,0,0]);return pull(H,uid,n-1,from,'handle')} // the last point again: its own curve ends here
    const from=stateOf(H),[x,y]=spot(ev,p,vcAp(m,...P.p[n-1])),l=vcAp(vcInv(m),x,y);guides=[];vcPathAll(H,e,q=>({c:false,p:[...q.p,vpPt(l[0],l[1])]}));vcSelSet(H,new Map());const h=pull(H,uid,n,from,'add point');dirty=true;return h}
  if(H){const es=vcShapes(H).filter(e=>e.enabled&&e.values.sh_form==='path'&&!e.values.sh_path.c);
    for(const e of es){const P=e.values.sh_path,m=vcSM(H,e),n=P.p.length;for(const i of [n-1,0])if(n&&vcNearTo(scr(...vcAp(m,...P.p[i])),me)){vcPick(H,[e.uid]);vcPen={H,uid:e.uid};if(i===0&&n>1)vcEdit(H,'reverse path',()=>vcPathAll(H,vcShape(H,e.uid),vpReverse));dirty=true;return true}} // go on from an end
    const s=vcSegAt(H,p);if(s&&vcPicked(H).includes(s.e.uid)){vcAddPoint(H,s.e.uid,s.i,s.t);return true}}
  const t=vcTarget(),[x,y]=spot(ev,p,null),l=vcToF(t.F,x,y);guides=[];
  const r=vcCreate(t,'path',{sh_x:l[0],sh_y:l[1],sh_path:{c:false,p:[vpPt(0,0)]}},'new path');H=r.H;vcPen={H,uid:r.e.uid};vcSelSet(H,new Map());dirty=true;return pullFirst(H,r.e.uid,p)}
// the first point's handles belong to the step that made it
function pullFirst(H,uid,p){const step=AppHistory.last();return {move:(e2,c)=>{const x=vcShape(H,uid);if(!x||Math.hypot(c.x-p.x,c.y-p.y)*c.zoom<4*dpr)return;const im=vcInv(vcSM(H,x)),q=x.values.sh_path.p[0],o=vcAp(im,c.x,c.y);let a=o[0]-q[0],b=o[1]-q[1];if(e2.shiftKey)[a,b]=vcLock(a,b);vcPut(x,0,[q[0],q[1],-a,-b,a,b,0]);dirty=true},
  up:()=>{},cancel:()=>{vcPen=null;if(AppHistory.last()===step)AppHistory.dropTo(step);afterLayerEdit()}}}

// ---------- Rectangle, Ellipse, Polygon, Star: drag a box. Shift = as wide as high, Alt = from the middle, Ctrl = snap ----------
let vcNew=null; // {F, form, x, y, w, h}: the shape being dragged out, in the target's own px
function vcFormDown(form){return (ev,p)=>{const t=vcTarget(),a0=ev.ctrlKey?vcSnap(t.H,p.x,p.y,p.zoom):[p.x,p.y],a=vcToF(t.F,...a0);
  const size=(e2,c)=>{let q=[c.x,c.y];guides=[];if(e2.ctrlKey)q=vcSnap(t.H,...q,c.zoom);const b=vcToF(t.F,...q);let w=b[0]-a[0],h=b[1]-a[1];if(e2.shiftKey){const m=Math.max(Math.abs(w),Math.abs(h));w=Math.sign(w||1)*m;h=Math.sign(h||1)*m}
    vcNew=e2.altKey?{F:t.F,form,x:a[0],y:a[1],w:Math.abs(w)*2,h:Math.abs(h)*2}:{F:t.F,form,x:a[0]+w/2,y:a[1]+h/2,w:Math.abs(w),h:Math.abs(h)};dirty=true};
  return {move:size,up:()=>{guides=[];const n=vcNew;vcNew=null;dirty=true;if(!n||n.w<1&&n.h<1)return;vcCreate(t,form,{sh_x:round1(n.x),sh_y:round1(n.y),sh_w:round1(n.w),sh_h:round1(n.h)})},cancel:()=>{vcNew=null;guides=[]}}}}

// ---------- drawing the lines and points over the picture ----------
function vcOverlay(c,ox,oy){if(!vcReady||clean)return;const scr=(x,y)=>[ox+x*c.zoom,oy+y*c.zoom],d=dpr,tool=ViewTools.cur,direct=tool==='direct',pen=tool==='pen';
  const line=(m,g,color,w)=>{oc.save();oc.beginPath();if(m.h){const l=(g.l?g:vpFlat(g,.3)).l;l.forEach((q,i)=>{const a=scr(...vcAp(m,...q));i?oc.lineTo(...a):oc.moveTo(...a)});if(g.c)oc.closePath()}else{oc.transform(...lyMul([c.zoom,0,0,c.zoom,ox,oy],m));vpTrace(oc,[g])}oc.setTransform(1,0,0,1,0,0);oc.lineJoin='round';oc.lineWidth=(w+2)*d;oc.strokeStyle=col.halo;oc.stroke();oc.lineWidth=w*d;oc.strokeStyle=color;oc.stroke();oc.restore()};
  const dot=(p,on,r=3.5,round)=>{oc.beginPath();if(round)oc.arc(p[0],p[1],r*d,0,7);else oc.rect(Math.round(p[0]-r*d),Math.round(p[1]-r*d),2*r*d,2*r*d);oc.fillStyle=on?col.sel:col.line;oc.fill();oc.lineWidth=1.5*d;oc.strokeStyle=on?col.halo:col.sel;oc.stroke()};
  const seg=(a,b)=>{oc.beginPath();oc.moveTo(...a);oc.lineTo(...b);oc.lineWidth=3*d;oc.strokeStyle=col.halo;oc.stroke();oc.lineWidth=d;oc.strokeStyle=col.sel;oc.stroke()};
  const H=vcHost(),draws=!['select','text'].includes(tool)&&ViewTools.get(tool)?.group==='shape';
  if(H&&(H.mask||draws||vcPicked(H).length)){const W=vcW(H),picked=vcPicked(H),on=vcPenOn();
    for(const e of vcShapes(H)){if(!e.enabled)continue;const p=picked.includes(e.uid);if(!p&&!H.mask&&!draws||e.values.sh_form==='brush'&&ViewTools.get(tool)?.group==='paint')continue;line(W,vcOutline(e.values),p?col.sel:col.muted,p?1.5:1)}
    if(H.mask)mskOverlay(H,scr,line,dot,seg);
    if(direct||pen)for(const e of vcShapes(H)){if(!e.enabled||!picked.includes(e.uid))continue;const m=vcSM(H,e),P=vcDots(e.values),s=vcSelOf(H,e),growing=on&&on.e===e;
      P.p.forEach((q,i)=>{if(!s.has(i)&&!(growing&&i===P.p.length-1))return;const a=scr(...vcAp(m,q[0],q[1]));for(const k of [2,4])if(Math.hypot(q[k],q[k+1])>1e-6){const b=scr(...vcAp(m,q[0]+q[k],q[1]+q[k+1]));seg(a,b);dot(b,false,3,true)}});
      P.p.forEach((q,i)=>dot(scr(...vcAp(m,q[0],q[1])),s.has(i)||growing&&i===P.p.length-1));
      const g=direct&&vcGradLine(H,e);if(g){const [a,b]=g.map(q=>scr(...q));seg(a,b);const st=H.mask?MSK_ENDS:(['linear','radial'].includes(e.values.sh_fill)?e.values.sh_ramp:e.values.sh_sramp).stops,by=[...st].sort((x,y)=>x.p-y.p);
        for(const [q,s2] of [[a,by[0]],[b,by[by.length-1]]]){oc.beginPath();oc.arc(q[0],q[1],6*d,0,7);oc.fillStyle=s2.c;oc.fill();oc.lineWidth=4*d;oc.strokeStyle=col.halo;oc.stroke();oc.lineWidth=2*d;oc.strokeStyle=col.sel;oc.stroke()}}}
    if(pen&&on&&vcHover&&!ViewTools.busy()){const m=vcSM(H,on.e),P=on.e.values.sh_path.p,q=P[P.length-1],o=vcAp(m,q[0]+q[4],q[1]+q[5]),a=vcAp(m,q[0],q[1]);let [x,y]=[vcHover.x,vcHover.y];if(vcHover.shift){const l=vcLock(x-a[0],y-a[1]);x=a[0]+l[0];y=a[1]+l[1]}
      const s0=P.length>1&&vcNearTo(scr(...vcAp(m,...P[0])),scr(x,y));let e=[x,y],h=[x,y];if(s0){const z=P[0];e=vcAp(m,z[0],z[1]);h=vcAp(m,z[0]+z[2],z[1]+z[3])} // over the first point: the closing side
      oc.beginPath();oc.moveTo(...scr(...a));oc.bezierCurveTo(...scr(...o),...scr(...h),...scr(...e));oc.lineWidth=d;oc.strokeStyle=col.sel;oc.stroke()}}
  if(vcNew){const v={...Object.fromEntries(EFFECTS.vshape.params.map(p=>[p.id,p.default])),sh_form:vcNew.form,sh_w:vcNew.w,sh_h:vcNew.h,sh_x:vcNew.x,sh_y:vcNew.y};line(vcNew.F?vcW(vcNew.F):LY_I,vcOutline(v),col.sel,1.5)}
  if(vcBox&&vcBox.on){const [a,b]=[scr(vcBox.x0,vcBox.y0),scr(vcBox.x1,vcBox.y1)];oc.fillStyle=col.tint;oc.fillRect(a[0],a[1],b[0]-a[0],b[1]-a[1]);oc.lineWidth=Math.max(1,Math.round(d));oc.strokeStyle=col.sel;oc.strokeRect(Math.round(a[0])+.5,Math.round(a[1])+.5,Math.round(b[0]-a[0]),Math.round(b[1]-a[1]))}}
let vcHover=null;

// ---------- the tools ----------
{const icon=id=>cmdIcon('tool.'+id),quiet=true,group='shape',del=ev=>vcDelCode(ev)&&vcOver()&&vcDelKey();
 const tool=(id,label,o)=>ViewTools.add({id,label,icon:icon(id),group,quiet,cmd:'tool.'+id,name:label+' tool',menu:vcToolMenu,keydown:del,...o});
 tool('pen','Pen',{key:'P',does:'Pen: click = corner, drag = curve',aliases:['pen','path','draw','vector','mask','bezier','line','shape'],down:vcPenDown,off:vcPenEnd,changed:()=>{if(vcPen&&vcHost()!==vcPen.H)vcPen=null},
   hover:(ev,p)=>{vcHover={x:p.x,y:p.y,shift:ev.shiftKey};if(vcPen)dirty=true},leave:()=>{vcHover=null;dirty=true},menu:(ev,p)=>{if(!vcPenEnd())vcToolMenu(ev,p)},
   keydown:ev=>{if(vcPen&&['Escape','Enter','NumpadEnter'].includes(ev.code)){vcPenEnd();return true}return del(ev)}});
 tool('direct','Direct selection',{key:'A',does:'Direct selection: single points and handles',aliases:['points','path','edit','anchor','handles','bezier','node','select'],down:vcDirectDown,off:()=>vcSelSet(null,new Map()),
   dbl:(ev,p)=>{const H=vcHost();if(!H)return;const a=vcPointAt(H,p);if(a&&a.part==='point'){vcFlip(H,a.e.uid,a.i);return}const s=vcSegAt(H,p);if(s)vcAddPoint(H,s.e.uid,s.i,s.t)}});
 for(const [id,label,al] of [['rect','Rectangle',['box','square']],['ellipse','Ellipse',['circle','oval','round']],['polygon','Polygon',['triangle','hexagon']],['star','Star',[]]])tool(id,label,{aliases:['shape','draw','vector','mask',...al],down:vcFormDown(id)})}
