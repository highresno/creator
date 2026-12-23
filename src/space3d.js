// ---------- 3D layers and cameras (Magnus 2026-12-23, thread "Add camera and 3D layers") ----------
// 2.5D: a 3D layer is still a flat picture, but it stands in space. L.d3 = the 3D switch (Transform). It adds Anchor Z (az),
// Position Z (pz), Scale Z (sz, spreads its children in depth), Rotation X (rx) and Rotation Y (ry). Space is comp px: x right, y down, z AWAY from you.
// A camera is a layer: {kind:'Camera', d3:true, focal (mm on 36 mm film), lookAt: layer uid, dof, focus (px), focusOn: layer uid, dofAmt}.
// The topmost camera at the playhead is the view; with none, a still 50 mm camera in front of the comp. At z = 0 in front of
// an unmoved camera one unit is one comp px, so switching 3D on changes nothing in the picture.
// Everything goes through one 3x3 matrix per layer (c3H): layer px -> the comp picture, in perspective. The canvas' own zoom
// and pan sit on top of that, so handles, hit test and guides stay in comp px as for 2D layers.
// Depth: 3D layers next to each other in the timeline are one group, sorted by distance and cut where they cross (c3Sort).
// A 2D or Adjustment layer between them starts a new group (After Effects).
// The free view (Num 0) looks at the 3D layers and the cameras from anywhere. It is a way of looking, never saved, never an undo step.
var c3Ready=false;
const C3_FILM=36,C3_NEAR=.02,C3_FOCAL=50; // near: nothing closer than this share of the picture distance is drawn
// (functions, not arrows: the paint loop may ask before this script part has run)
function c3On(L){return !!c3Ready&&!!L&&(!!L.d3||!!L.mask&&!!L.parent&&!!lyByUid(L.parent)?.d3)} // or a mask that follows a 3D layer: its shapes lie in the layer's plane
function c3IsCam(L){return !!L&&L.kind==='Camera'}
function c3Can(L){return !!L&&L!==comp&&!c3IsCam(L)&&L.kind!=='Adjustment'&&!L.audioOnly} // what the 3D switch is for

// ---------- matrices: columns x, y, z and the move, [9 numbers of the turn, 3 of the place] ----------
const c3Mul=(m,n)=>{const o=[];for(let c=0;c<4;c++)for(let r=0;r<3;r++)o.push(m[r]*n[c*3]+m[3+r]*n[c*3+1]+m[6+r]*n[c*3+2]+(c===3?m[9+r]:0));return o};
const c3Dir=(m,[x,y,z])=>[0,1,2].map(r=>m[r]*x+m[3+r]*y+m[6+r]*z);
const c3Pt=(m,p)=>c3Dir(m,p).map((v,r)=>v+m[9+r]);
const c3Inv3=m=>{const [a,b,c,d,e,f,g,h,i]=m,A=e*i-f*h,B=f*g-d*i,C=d*h-e*g,D=a*A+b*B+c*C;if(!D||!isFinite(D))return null;
  return [A,c*h-b*i,b*f-c*e,B,a*i-c*g,c*d-a*f,C,b*g-a*h,a*e-b*d].map(v=>v/D)};
const c3Inv=m=>{const q=c3Inv3(m.slice(0,9))||[1,0,0,0,1,0,0,0,1];return [...q,...c3Dir(q,[m[9],m[10],m[11]]).map(v=>-v)]};
const c3Dot=(a,b)=>a[0]*b[0]+a[1]*b[1]+a[2]*b[2],c3Sub=(a,b)=>[a[0]-b[0],a[1]-b[1],a[2]-b[2]],c3Len=a=>Math.hypot(...a)||1e-9,c3Unit=a=>{const l=c3Len(a);return a.map(v=>v/l)};
const c3Cross=(a,b)=>[a[1]*b[2]-a[2]*b[1],a[2]*b[0]-a[0]*b[2],a[0]*b[1]-a[1]*b[0]];
// a turn from its three angles: first round its own Z (as in 2D), then X (tilt), then Y (turn)
function c3Rot(rx,ry,rz){const [a,b]=[Math.cos(rx*D2R),Math.sin(rx*D2R)],[c,s]=[Math.cos(ry*D2R),Math.sin(ry*D2R)],[k,t]=[Math.cos(rz*D2R),Math.sin(rz*D2R)];
  const col=(x,y)=>[x*c+y*b*s,y*a,-x*s+y*b*c];return [...col(k,t),...col(-t,k),a*s,-b,a*c]}
// and back, as close to the old angles as possible (no 360 degree jumps)
function c3Angles(r,old=[0,0,0]){const x=Math.asin(clamp(-r[7],-1,1))/D2R;let y,z;
  if(Math.hypot(r[6],r[8])>1e-6){y=Math.atan2(r[6],r[8])/D2R;z=Math.atan2(r[1],r[4])/D2R}else{y=old[1];z=0;const q=c3Rot(x,y,0);z=Math.atan2(c3Dot(r.slice(0,3),q.slice(3,6)),c3Dot(r.slice(0,3),q.slice(0,3)))/D2R}
  const near=a=>a.map((v,i)=>v+Math.round((old[i]-v)/360)*360),A=near([x,y,z]),B=near([180-x,y+180,z+180]),d=a=>a.reduce((s,v,i)=>s+Math.abs(v-old[i]),0);
  return d(A)<=d(B)+1e-6?A:B}

// ---------- where a layer stands ----------
function c3Local(L){const r=c3Rot(L.rx||0,L.ry||0,L.rot||0),s=[L.sx,L.sy,L.sz??1],m=r.map((v,i)=>v*s[Math.floor(i/3)]);
  const a=c3Dir(m,[L.ax,L.ay,L.az||0]);return [...m,L.px-a[0],L.py-a[1],(L.pz||0)-a[2]]}
const c3Flat=([a,b,c,d,e,f])=>[a,b,0,c,d,0,0,0,1,e,f,0]; // a 2D matrix as one in space
const c3Corners=L=>{const [a,b,c,d]=(L.mask?vcGeo(L).box||[0,0,1,1]:boxOf(L));return [[a,b],[c,b],[c,d],[a,d]]}; // where the handles stand
const c3Seen=L=>exReady&&!L.giz?exView(L):L;
// the layer (and its parents) in the comp's space. A 2D parent moves its 3D child in the picture plane only
function c3World(L,depth=0){if(L.giz)return c3Mul(c3World(L.H),c3Local(L)); // the handles on a shape of a 3D layer (vectortool.js)
  const V=c3Seen(L),m=V.d3?c3Local(V):c3Flat(lyLocal(V)),P=V.parent&&depth<32?lyByUid(V.parent):null;return P&&P!==L?c3Mul(c3World(P,depth+1),m):m}
const c3PM=L=>{if(L&&L.giz)return c3World(L.H);const P=L&&L.parent?lyByUid(L.parent):null;return P&&P!==L?c3World(P,1):c3Flat(LY_I)};
function c3Anchor(L){const V=c3Seen(L);return c3Pt(c3PM(L),[V.px,V.py,V.d3?V.pz||0:0])} // its anchor in the comp's space

// ---------- the view: where it is seen from. D = how far away a thing is its own size ----------
const c3Dist=f=>comp.w*Math.max(1,f)/C3_FILM;
function c3Active(){for(let i=layers.length-1;i>=0;i--){const L=layers[i];if(c3IsCam(L)&&T>=L.in&&T<L.out&&!L.muted&&!tlHidden(L))return L}return null}
function c3Pose(L){const m=c3World(L),V=c3Seen(L),C=c3Anchor(L),t=c3Target(L);let R;
  if(t){const d=c3Unit(c3Sub(c3Anchor(t),C));R=c3Rot(Math.asin(clamp(-d[1],-1,1))/D2R,Math.atan2(d[0],d[2])/D2R,V.rot||0)}
  else{const z=c3Unit(m.slice(6,9)),y0=m.slice(3,6),x=c3Unit(c3Cross(y0,z));R=[...x,...c3Cross(z,x),...z]} // a parent's scale does not bend the lens
  return {C,R,D:c3Dist(V.focal??C3_FOCAL),L}}
function c3Target(L,key='lookAt'){const t=L[key]&&lyByUid(L[key]);return t&&t!==L&&!lyDescends(t,L)?t:null}
const c3Still=()=>({C:[comp.w/2,comp.h/2,-c3Dist(C3_FOCAL)],R:[1,0,0,0,1,0,0,0,1],D:c3Dist(C3_FOCAL),L:null});
function c3Lens(){const L=c3Active();return L?c3Pose(L):c3Still()}
function c3View(){const f=c3FreeNow();return f?{C:f.C,R:c3Rot(f.rx,f.ry,0),D:f.D,L:null,free:true}:c3Lens()}
const c3Cam=(v,P)=>{const d=c3Sub(P,v.C);return [c3Dot(v.R,d),c3Dot(v.R.slice(3,6),d),c3Dot(v.R.slice(6,9),d)]}; // seen from the view: right, down, away
function c3Proj(v,P){const q=c3Cam(v,P),w=Math.max(q[2]/v.D,C3_NEAR);return [comp.w/2+q[0]/w,comp.h/2+q[1]/w,q[2]/v.D]}

// layer px (u,v,z) -> the picture: x = (h0 u + h3 v + h6) / (h2 u + h5 v + h8)
function c3H(L,z=0,v=c3View()){const m=c3World(L),r=v.R,out=[];
  for(const [d,at] of [[m.slice(0,3),0],[m.slice(3,6),0],[c3Pt(m,[0,0,z]),1]]){const q=at?c3Cam(v,d):[c3Dot(r,d),c3Dot(r.slice(3,6),d),c3Dot(r.slice(6,9),d)],w=q[2]/v.D;out.push(comp.w/2*w+q[0],comp.h/2*w+q[1],w)}
  return out}
// how one layer lies on another in the picture: layer A's px -> layer B's px, through the camera (never the free view), when one of
// them stands in space. null without 3D: then their flat matrices do. 9 numbers in columns as c3H; the third number of the
// answer is <= 0 where one of them is behind the view, and all are 0 for a layer seen edge on
const c3M9=m=>m.length===9?m:[m[0],m[1],0,m[2],m[3],0,m[4],m[5],1];
const c3Mul9=(...ms)=>ms.map(c3M9).reduce((m,n)=>[0,1,2].flatMap(c=>[0,1,2].map(r=>m[r]*n[c*3]+m[3+r]*n[c*3+1]+m[6+r]*n[c*3+2])));
function c3Rel(A,B){if(!c3On(A)&&!c3On(B))return null;const v=c3Lens(),at=X=>c3On(X)?c3H(X,0,v):c3M9(ngWorldM(X)),q=c3Inv3(at(B));if(!q)return Array(9).fill(0);
  const m=c3Mul9(q,at(A)),k=Math.max(...m.map(Math.abs))||1;return m.map(x=>x/k)}
// what a picture made from another layer depends on: where the two lie
const c3RelSig=(A,B)=>(c3Rel(A,B)||lyMul(lyInv(ngWorldM(B)),ngWorldM(A))).map(x=>+x.toPrecision(7));
function c3To(L,u,v,z=0){const p=c3Proj(c3View(),c3Pt(c3World(L),[u,v,z]));return [p[0],p[1]]} // localToWorld of a 3D layer
const c3Anc=L=>c3On(L)?c3Proj(c3View(),c3Anchor(L)).slice(0,2):localToWorld(L,L.ax,L.ay); // the anchor in the picture
// the layer px under a point of the picture; w <= 0 = that part is behind the view
function c3From(L,x,y){const h=c3H(L),q=c3Inv3(h);if(!q)return [NaN,NaN,0,0];const u=q[0]*x+q[3]*y+q[6],v=q[1]*x+q[4]*y+q[7],k=q[2]*x+q[5]*y+q[8],U=u/k,V=v/k;return [U,V,h[2]*U+h[5]*V+h[8]]}
const C3_KEYS=['px','py','pz','ax','ay','az','rot','rx','ry','sx','sy','sz'];
// the same layer with other transform values (a move in progress); an expression on top stays on top
function c3With(L,t){const V=c3Seen(L),o=Object.create(V);for(const k of C3_KEYS)if(t[k]!=null)Object.defineProperty(o,k,{value:(V[k]??0)+t[k]-(L[k]??0),writable:true});return o}
function c3Unrotate(L,x,y,t){const o=t===L?c3Seen(L):c3With(L,t),[u,v]=c3From(t===L?L:o,x,y);return [((isFinite(u)?u:o.ax)-o.ax)*o.sx,((isFinite(v)?v:o.ay)-o.ay)*o.sy]}
function c3Inside(L,x,y){if(c3IsCam(L))return false;const [u,v,w]=c3From(L,x,y);if(!(w>C3_NEAR))return false;if(L.kind==='Vector')return vcInside(L,u,v)?w:false;if(pdReady&&pdIs(L))return pdOn(L,u,v)?w:false;const b=boxOf(L);return u>=b[0]&&v>=b[1]&&u<b[2]&&v<b[3]?w:false}
// how many picture px one layer px takes, where the layer is nearest
function c3Mag(L){const v=c3View(),m=c3World(L),s=Math.max(c3Len(m.slice(0,3)),c3Len(m.slice(3,6)));
  return clamp(s/Math.max(C3_NEAR,Math.min(...c3Corners(L).map(([a,b])=>c3Cam(v,c3Pt(m,[a,b,0]))[2]))/v.D),1/64,16)}
// the outline as it shows: cut where it passes behind the view
function c3Edge(L){const v=c3View(),m=c3World(L);return c3Near(c3Corners(L).map(([a,b])=>({P:c3Pt(m,[a,b,0])})),v).map(p=>c3Proj(v,p.P).slice(0,2))}

const c3Behind=L=>{const v=c3View(),m=c3World(L);return c3Corners(L).some(([a,b])=>c3Cam(v,c3Pt(m,[a,b,0]))[2]/v.D<C3_NEAR)};
// the points its box in the picture goes round (aabb): a camera is the frame it films, or its drawing in the free view
function c3Outline(L){if(c3IsCam(L)&&!c3FreeNow())return [[0,0],[comp.w,comp.h]];const p=c3IsCam(L)?c3Glyph(L,c3View()).flat():c3Edge(L);return p.length?p:[[0,0],[comp.w,comp.h]]}

// ---------- changing it ----------
// the anchor to layer px (u,v,z), the picture stays (setAnchorKeep of a 3D layer)
function c3AnchorKeep(L,u,v,z=L.az||0){if(!isFinite(u)||!isFinite(v))return;const p=c3Pt(c3Local(L),[u,v,z]);L.ax=u;L.ay=v;L.az=z;[L.px,L.py,L.pz]=p.map(x=>Math.round(x*100)/100)}
function c3Set(L,on){L.d3=on;if(on){L.pz??=0;L.az??=0;L.rx??=0;L.ry??=0;L.sz??=1}} // off keeps the values
function c3Toggle(ls,on=!ls.every(L=>L.d3)){ls=ls.filter(L=>c3Can(L)&&!tlLocked(L));if(!ls.length)return;
  pushMulti(ls.map(L=>{const from=snapT(L);c3Set(L,on);return {L,from,to:snapT(L)}}),on?'3D layer on':'3D layer off');panelBuild();afterLayerEdit()}
// a new parent, the layer stays where it is in space
function c3SetParent(L,uid){const W=c3World(L);L.parent=uid||null;if(!L.parent)delete L.parent;c3Place(L,W)}
const c3R1=v=>Math.round(v*10)/10,c3R3=v=>Math.round(v*1000)/1000;
function c3Place(L,W){const M=c3Mul(c3Inv(c3PM(L)),W),s=[0,3,6].map(i=>c3Len(M.slice(i,i+3)));
  if(c3Dot(c3Cross(M.slice(0,3),M.slice(3,6)),M.slice(6,9))<0)s[1]=-s[1]; // mirrored
  const r=M.slice(0,9).map((v,i)=>v/s[Math.floor(i/3)]),a=c3Angles(r,[L.rx||0,L.ry||0,L.rot||0]),p=c3Pt(M,[L.ax,L.ay,L.az||0]);
  [L.rx,L.ry,L.rot]=a.map(c3R1);[L.px,L.py,L.pz]=p.map(c3R1);if(!c3IsCam(L))[L.sx,L.sy,L.sz]=s.map(c3R3)}
// the first camera makes the picked layers 3D (else all of them), when none is yet: otherwise it would film nothing (Magnus, summary 2026-12-23)
function c3NewCamera(){const any=layers.some(L=>L.d3),picked=[...selSet].filter(L=>layers.includes(L)),pick=(picked.length?picked:[...layers]).filter(L=>c3Can(L)&&!tlLocked(L));let made=null;
  AppHistory.group('new camera',()=>{lyMake('Camera',L=>{made=L;Object.assign(L,{d3:true,focal:C3_FOCAL,pz:-c3Dist(C3_FOCAL),az:0,rx:0,ry:0,sz:1,dof:false,focus:Math.round(c3Dist(C3_FOCAL)),dofAmt:30})});
    if(!any&&pick.length)pushMulti(pick.map(L=>{const from=snapT(L);c3Set(L,true);return {L,from,to:snapT(L)}}),'3D layer on')});
  selList([made]);panelBuild();dirty=true;tlRender(true)}

// ---------- drawing order: a group of 3D layers, farthest first, cut where they cross ----------
function c3Near(pts,v){const w=p=>c3Cam(v,p.P)[2]/v.D-C3_NEAR;return c3Cut(pts,pts.map(w)).in}
function c3Cut(pts,s){const a=[],b=[];pts.forEach((p,i)=>{const q=pts[(i+1)%pts.length],x=s[i],y=s[(i+1)%pts.length];if(x>=0)a.push(p);if(x<=0)b.push(p);
    if(x*y<0){const t=x/(x-y),m={P:p.P.map((c,k)=>c+(q.P[k]-c)*t)};if(p.uv)m.uv=p.uv.map((c,k)=>c+(q.uv[k]-c)*t);a.push(m);b.push(m)}}); // both sides share the very same point: no gap
  return {in:a.length>2?a:[],out:b.length>2?b:[]}}
function c3Quad(L,i,v,zoom){const fxOn=!!L.fxOut,g=fxOn?L.fxGrow:L.txg||[0,0],m=c3World(L),ps=[[0,0],[L.w,0],[L.w,L.h],[0,L.h]].map(([a,b])=>c3Cam(v,c3Pt(m,[a,b,0]))[2]/v.D);
  const near=Math.max(C3_NEAR,Math.max(...ps)),pad=k=>Math.min(k?L.h:L.w,2*near/(zoom*c3Len(m.slice(k*3,k*3+3)))),X=g[0]+pad(0),Y=g[1]+pad(1); // a little margin for the soft edge
  const pts=[[-X,-Y],[L.w+X,-Y],[L.w+X,L.h+Y],[-X,L.h+Y]].map(uv=>({uv,P:c3Pt(m,[...uv,0])})),n=c3Unit(c3Cross(m.slice(0,3),m.slice(3,6)));
  return {L,i,pts:c3Near(pts,v),n,d:c3Dot(n,[m[9],m[10],m[11]])}}
function c3Sort(list,v){
  const far=.02,side=(q,p)=>{const s=p.pts.map(x=>{const e=c3Dot(q.n,x.P)-q.d;return Math.abs(e)<far?0:e});return {s,f:s.some(x=>x>0),b:s.some(x=>x<0)}};
  const walk=ls=>{if(ls.length<2)return ls;
    let best=null;const step=Math.ceil(ls.length/12);for(let k=0;k<ls.length;k+=step){let n=0;for(const p of ls)if(p!==ls[k]){const x=side(ls[k],p);if(x.f&&x.b)n++}if(!best||n<best.n)best={n,q:ls[k]};if(!n)break}
    const q=best.q,F=[],B=[],on=[];
    for(const p of ls){if(p===q){on.push(p);continue}const x=side(q,p);if(!x.f&&!x.b)on.push(p);else if(!x.b)F.push(p);else if(!x.f)B.push(p);
      else{const c=c3Cut(p.pts,x.s);if(c.in.length)F.push({...p,pts:c.in});if(c.out.length)B.push({...p,pts:c.out})}}
    on.sort((a,b)=>a.i-b.i); // in the same plane the timeline decides
    return c3Dot(q.n,v.C)-q.d>=0?[...walk(B),...on,...walk(F)]:[...walk(F),...on,...walk(B)]};
  return walk(list)}
// what drawStack draws, bottom to top: {L}, or {L, pts} for a (piece of a) 3D layer
function c3Stack(zoom){const ls=lyCut?layers.slice(0,lyCut):layers;if(!ls.some(c3On))return ls.map(L=>({L}));
  const v=c3View(),out=[];let g=[];const flush=()=>{if(g.length)out.push(...c3Sort(g.map(([L,i])=>c3Quad(L,i,v,zoom)).filter(p=>p.pts.length),v));g=[]};
  ls.forEach((L,i)=>{if(!inTime(L)||L.kind==='Empty'||c3IsCam(L))return;if(L.d3)g.push([L,i]);else if(!v.free){flush();out.push({L})}});flush();return out}
let c3Buf=null;const c3Aniso=gl.getExtension('EXT_texture_filter_anisotropic');
function c3Draw({L,pts},c){const h=c3H(L);
  if(!c3Buf)c3Buf=gl.createBuffer();gl.bindBuffer(gl.ARRAY_BUFFER,c3Buf);gl.bufferData(gl.ARRAY_BUFFER,new Float32Array(pts.flatMap(p=>p.uv)),gl.DYNAMIC_DRAW);gl.vertexAttribPointer(LP.a,2,gl.FLOAT,false,0,0);
  gl.uniform1f(LP.u.sp,1);gl.uniformMatrix3fv(LP.u.hm,false,h);
  const flat=Math.abs(h[2]*L.w)+Math.abs(h[5]*L.h)<1e-6*h[8]&&Math.abs(h[1]*L.w)+Math.abs(h[3]*L.h)<1e-3,ez=c.zoom*Math.min(Math.abs(h[0]),Math.abs(h[4]))/h[8]; // straight in front: as crisp as a 2D layer
  gl.uniform1f(LP.u.ezoom,flat?ez:0);gl.uniform1f(LP.u.grid,flat&&S.grid&&!ncFB?Math.min(1,Math.max(0,(ez-6)/4)):0);
  if(c3Aniso&&!flat)gl.texParameterf(gl.TEXTURE_2D,c3Aniso.TEXTURE_MAX_ANISOTROPY_EXT,8);
  layerQuad(L.blend,pts.length);
  gl.uniform1f(LP.u.sp,0);gl.bindBuffer(gl.ARRAY_BUFFER,unitQuad);gl.vertexAttribPointer(LP.a,2,gl.FLOAT,false,0,0)}
// a canvas over the viewer, in perspective (onion skin): in small flat pieces. p = {k, gx, gy}: how the canvas lies on the layer
const c3Tmp=document.createElement('canvas');
function c3Warp(cv2,h,p,c,ox,oy,op,N=14){const g=c3Tmp.getContext('2d');c3Tmp.width=oc.canvas.width;c3Tmp.height=oc.canvas.height;
  const at=(x,y)=>{const u=x/p.k-p.gx,v=y/p.k-p.gy,w=h[2]*u+h[5]*v+h[8];return w>C3_NEAR?[ox+(h[0]*u+h[3]*v+h[6])/w*c.zoom,oy+(h[1]*u+h[4]*v+h[7])/w*c.zoom]:null},sx=cv2.width/N,sy=cv2.height/N;
  for(let i=0;i<N;i++)for(let j=0;j<N;j++){const x=i*sx,y=j*sy,q=[[0,0],[1,0],[1,1],[0,1]].map(([a,b])=>at(x+a*sx,y+b*sy));if(q.some(v=>!v))continue;
    const m=[0,1].map(k=>q.reduce((s,v)=>s+v[k],0)/4);g.save();g.beginPath();q.forEach(v=>{const d=Math.hypot(v[0]-m[0],v[1]-m[1])||1;g.lineTo(v[0]+(v[0]-m[0])/d*.7,v[1]+(v[1]-m[1])/d*.7)});g.clip();
    const X=[0,1].map(k=>(q[1][k]-q[0][k]+q[2][k]-q[3][k])/2/sx),Y=[0,1].map(k=>(q[3][k]-q[0][k]+q[2][k]-q[1][k])/2/sy);g.setTransform(X[0],X[1],Y[0],Y[1],m[0]-X[0]*(x+sx/2)-Y[0]*(y+sy/2),m[1]-X[1]*(x+sx/2)-Y[1]*(y+sy/2));g.drawImage(cv2,0,0);g.restore()}
  const f=[[0,0],[comp.w,comp.h]].map(([x,y])=>[ox+x*c.zoom,oy+y*c.zoom]);oc.save();oc.setTransform(1,0,0,1,0,0);oc.beginPath();oc.rect(...f[0],f[1][0]-f[0][0],f[1][1]-f[0][1]);oc.clip();oc.globalAlpha=op;oc.drawImage(c3Tmp,0,0);oc.restore()}
// what a nested comp's picture depends on
const c3Sig=L=>c3On(L)?c3H(L):lyMul(lyPM(L),lyLocal(L));

// ---------- depth of field: one even blur per layer, from the distance to its middle ----------
function c3Blur(L){if(!c3On(L)||c3IsCam(L)||L.kind==='Empty'||c3FreeNow())return 0;const K=c3Active();if(!K||!K.dof)return 0;const V=c3Seen(K),v=c3Pose(K),m=c3World(L),z=c3Cam(v,c3Pt(m,[L.w/2,L.h/2,0]))[2];if(z<=v.D*C3_NEAR)return 0;
  const on=c3Target(K,'focusOn'),f=on?c3Cam(v,c3Anchor(on))[2]:V.focus,s=v.D/z*Math.sqrt(c3Len(m.slice(0,3))*c3Len(m.slice(3,6)));
  const r=(V.dofAmt??30)/100*comp.h*.15*Math.abs(z-f)/z/s;return r<.3?0:Math.min(2000,+r.toPrecision(3))}
function c3Fx(L,list){const radius=c3Blur(L);if(radius)list.push({uid:'dof',effect:'gaussian_blur',enabled:true,values:{radius,amount:100,dimensions:'both',edges:'transparent',blend:'normal',blur_alpha:true,linear_light:true}});return list}

// ---------- the free view ----------
var c3Frees=new Map(); // comp id -> {on, C, rx, ry, D, was: where the viewer stood in the camera view}
var c3Some=()=>layers.some(L=>L.d3);
function c3FreeNow(){if(ncOn||!c3Ready||!COMPS[compCur])return null;const f=c3Frees.get(COMPS[compCur].id);return f&&f.on&&c3Some()?f:null}
// the middle and reach of everything in space
function c3Bounds(ls=layers.filter(c3On)){const ps=ls.flatMap(L=>{const m=c3World(L);return c3IsCam(L)||L.kind==='Empty'?[c3Anchor(L)]:c3Corners(L).map(([a,b])=>c3Pt(m,[a,b,0]))});if(!ps.length)ps.push([0,0,0],[comp.w,comp.h,0]);
  const lo=[0,1,2].map(k=>Math.min(...ps.map(p=>p[k]))),hi=[0,1,2].map(k=>Math.max(...ps.map(p=>p[k]))),mid=lo.map((v,k)=>(v+hi[k])/2);return {mid,r:Math.max(comp.w/2,...ps.map(p=>c3Len(c3Sub(p,mid))))}}
function c3FreeStart(from){ViewTools.set('select');const id=COMPS[compCur].id,was={cam:{...shown(performance.now())},fit:fitMode};let f=c3Frees.get(id);
  if(from){const a=c3Angles(from.R);f={C:from.C,rx:clamp(a[0],-89,89),ry:a[1],D:from.D}}
  else if(!f){const b=c3Bounds(),rx=-22,ry=-38,D=b.r*3,z=c3Rot(rx,ry,0).slice(6,9);f={rx,ry,D,C:b.mid.map((v,k)=>v-z[k]*D)}}
  c3Frees.set(id,{...f,on:true,was})}
function c3FreeSet(on){const f=c3FreeNow();if(!!f===on||on&&!c3Some())return;
  if(on){const seen=c3Frees.get(COMPS[compCur].id);c3FreeStart();if(seen&&seen.cam){anim=null;cam={...seen.cam};fitMode=false}else c3Frame()}
  else{f.on=false;f.cam={...shown(performance.now())};anim=null;cam={...f.was.cam};fitMode=f.was.fit;if(fitMode)frameComp()}
  hover=null;dirty=true;c3Btn()}
// all of it, or these layers, in the middle of the free view
function c3Frame(ls){const v=c3View(),all=[...(ls&&ls.length?ls:layers)].filter(L=>c3On(L)&&!tlHidden(L)),ps=all.flatMap(L=>L.kind==='Empty'?[c3Proj(v,c3Anchor(L)).slice(0,2)]:c3Outline(L));
  if(!ls||!ls.length)ps.push(...[[0,0,0],[comp.w,0,0],[comp.w,comp.h,0],[0,comp.h,0]].filter(p=>c3Cam(v,p)[2]>v.D*C3_NEAR).map(p=>c3Proj(v,p).slice(0,2)));if(!ps.length)return;
  const x=ps.map(p=>p[0]),y=ps.map(p=>p[1]),x0=Math.min(...x),y0=Math.min(...y);const w=Math.max(1,Math.max(...x)-x0),h=Math.max(1,Math.max(...y)-y0);go(fitRect(x0-w*.06,y0-h*.06,w*1.12,h*1.12))} // room for the arrows
// Shift + middle drag: walk around the selected 3D layers, else around all of them. From the camera view it starts where the camera stands
function c3OrbitStart(sx,sy){if(!c3Some()){toast('No 3D layers');return true}
  if(!c3FreeNow()){c3FreeStart(c3Lens());c3Btn()}
  const pick=[...selSet].filter(L=>c3On(L)&&!c3IsCam(L)),body=pick.length?pick:layers.filter(L=>c3On(L)&&!c3IsCam(L)),P=pick.length===1?c3Anchor(pick[0]):c3Bounds(body.length?body:undefined).mid;
  fitMode=false;drag={kind:'orbit',lx:sx,ly:sy,P,q:c3Cam(c3View(),P)};cv.className='grabbing';dirty=true;return true}
function c3Orbit(sx,sy){const f=c3FreeNow();if(!f)return;f.ry+=(sx-drag.lx)/dpr*.35;f.rx=clamp(f.rx-(sy-drag.ly)/dpr*.35,-89,89);drag.lx=sx;drag.ly=sy;
  f.C=c3Sub(drag.P,c3Dir([...c3Rot(f.rx,f.ry,0),0,0,0],drag.q));dirty=true}
// Ctrl+Alt+Num 0: the camera to where the free view stands, with the same things in the picture. It lets go of Look at, which would turn it away again
function c3CameraHere(){const K=c3Active(),f=c3FreeNow();if(!K||!f||tlLocked(K))return;const v=c3View(),c=shown(performance.now()),b=c3Bounds(layers.filter(L=>c3On(L)&&!c3IsCam(L)));
  const z=Math.max(v.D*C3_NEAR,c3Cam(v,b.mid)[2]),m=fitRect(0,0,comp.w,comp.h).zoom/c.zoom,D=c3Pose(K).D; // m = how much of the space the viewer shows, in comp widths
  const mid=fitRect(0,0,comp.w,comp.h),dx=c.cx-comp.w/2+(comp.w/2-mid.cx)*m,dy=c.cy-comp.h/2+(comp.h/2-mid.cy)*m,away=D*m*z/v.D;
  const Q=[dx*z/v.D,dy*z/v.D,z-away],C=c3Dir([...v.R,0,0,0],Q).map((x,k)=>x+v.C[k]);
  const from=snapT(K),L=K,W=[...v.R,...C],keep=[L.ax,L.ay,L.az];L.ax=L.ay=L.az=0;L.lookAt=null;c3Place(L,W);[L.ax,L.ay,L.az]=keep;
  pushUndo(K,from,snapT(K),'camera to this view','there is one view');c3FreeSet(false);frameComp();panelRefresh();tlRender(true)}

// ---------- moving, scaling and turning ----------
function c3Begin(){if(!c3Ready||!mv)return;const v=c3View();mv.v3=v;mv.at=new Map([mv.L,...mv.others.map(o=>o.L)].map(L=>[L,c3Anchor(L)]))}
const c3Moves=()=>!!mv&&(c3On(mv.L)||mv.others.some(o=>c3On(o.L)));
const C3_AX={x:[1,0,0],y:[0,1,0],z:[0,0,1]},C3_OUT=[Math.SQRT1_2,-Math.SQRT1_2]; // C3_OUT: how an axis that points straight away from you is drawn and dragged
// how an axis runs in the picture at point P: k = picture distance per unit, dir, away = it points (almost) straight at or from you
function c3Axis(v,P,a){const e=C3_AX[a]||a,self=c3Cam(v,P)[2]<=v.D*C3_NEAR,at=self?P.map((x,i)=>x+v.R[6+i]*v.D):P,k=c3Cam(v,at)[2]/v.D,p=c3Proj(v,at),q=c3Proj(v,at.map((x,i)=>x+e[i]*k*.01)),J=[(q[0]-p[0])/(k*.01),(q[1]-p[1])/(k*.01)];
  if(Math.hypot(...J)*k<.3){const s=c3Dot(v.R.slice(6,9),e)>=0?1:-1;return {k,away:true,J:C3_OUT.map(x=>x*s/k)}}return {k,J}}
function c3Op(x,y,e,n){if(!c3Ready||!mv||!mv.v3)return false;const L=mv.L,t=mv.start,v=mv.v3,ctrl=e&&e.ctrlKey,shift=e&&e.shiftKey;
  if(mv.op==='rotate'){if(!c3On(L))return false;Object.assign(L,{rot:t.rot,rx:t.rx,ry:t.ry});const ch={x:'rx',y:'ry'}[mv.axis]||'rot',own=v.L===L,a=own?[comp.w/2,comp.h/2]:c3Proj(v,mv.at.get(L));
    let d=(Math.atan2(y-a[1],x-a[0])-Math.atan2(mv.wy-a[1],mv.wx-a[0]))/D2R;
    d=rotSpin(d);let s=1;if(ch==='rot'&&!c3IsCam(L)){const h=c3H(c3With(L,t),0,v);if(h[0]*h[4]-h[1]*h[3]<0)d*=s=-1} // seen from behind it turns the other way
    let r=(t[ch]||0)+(n!==null?n:d);if(ctrl&&n===null)r=Math.round(r/15)*15;L[ch]=c3R1(r);mv.turn=(L[ch]-(t[ch]||0))*s;return true}
  if(mv.op!=='move'||!c3Moves())return false;
  if(L.giz){const at=(a,b)=>c3From(L.H,a,b),p=at(mv.wx,mv.wy),q=at(x,y),d=[q[0]-p[0],q[1]-p[1]];if(!d.every(isFinite))return true; // a shape stays in its layer's plane
    if(shift&&!mv.axis)d[Math.abs(d[0])>=Math.abs(d[1])?1:0]=0;if(mv.axis){const i=mv.axis==='x'?0:1;d[1-i]=0;if(n!==null)d[i]=n}L.px=c3Add(t.px,d[0]);L.py=c3Add(t.py,d[1]);return true}
  let dx=x-mv.wx,dy=y-mv.wy,ax=mv.axis,D=null;if(!ax&&shift){if(Math.abs(dx)>=Math.abs(dy))dy=0;else dx=0}
  if(ax){let s=n;if(s===null){const {J}=c3Axis(v,mv.at.get(L),ax);s=(dx*J[0]+dy*J[1])/(J[0]*J[0]+J[1]*J[1]);if(ctrl)s=Math.round(s/10)*10}D=C3_AX[ax].map(q=>q*s)}
  else{
    if(ctrl&&!c3IsCam(L)&&!v.free){const others=layers.filter(o=>o!==L&&!c3IsCam(o)),b0=aabb({...L,...t}),z=shown(performance.now()).zoom,X=snapAxis(b0.x+dx,b0.w,'x',z,others),Y=snapAxis(b0.y+dy,b0.h,'y',z,others);if(X){dx+=X.d;guides.push({x:X.t})}if(Y){dy+=Y.d;guides.push({y:Y.t})}}
    if(c3On(L))D=c3Slide(v,mv.at.get(L),dx,dy)}
  for(const o of [{L,start:t},...mv.others]){
    if(!c3On(o.L)){const e2=lyDelta(o.L,ax?[D[0],D[1]]:[dx,dy]);o.L.px=c3Add(o.start.px,e2[0]);o.L.py=c3Add(o.start.py,e2[1]);continue}
    const q=c3Dir(c3Inv(c3PM(o.L)),D||c3Slide(v,mv.at.get(o.L),dx,dy));['px','py','pz'].forEach((k,i)=>{o.L[k]=c3Add(o.start[k]||0,q[i])})}
  return true}
const c3Add=(a,d)=>Math.abs(d)<1e-4?a:Math.round(a+d);
function c3Slide(v,P,dx,dy){const z=c3Cam(v,P)[2]/v.D,k=z<=C3_NEAR?1:z;return c3Dir([...v.R,0,0,0],[dx*k,dy*k,0])} // along the picture, at its own depth
function c3ScaleBy(L,x,y){const a=c3Proj(mv.v3,mv.at.get(L));return Math.hypot(x-a[0],y-a[1])/Math.max(1e-6,Math.hypot(mv.wx-a[0],mv.wy-a[1]))}
const c3Deep=L=>L.kind==='Empty'||lyChildren(L).some(c3On); // Scale Z shows only where there is something to spread
// X, Y or Z while something moves. Answers why not, or '' when it may
function c3AxisWhy(a){const L=mv.L;if(L.giz&&(a==='z'||mv.op==='rotate'))return ' ';if(mv.op==='rotate')return !c3On(L)?' ':a!=='z'&&c3IsCam(L)&&c3Target(L)?'Look at aims the camera':'';
  if(a!=='z')return '';if(mv.op==='move')return c3Moves()?'':' ';return !c3On(L)?' ':c3Deep(L)?'':'A flat layer has no depth to scale'}

// ---------- the viewer: handles, picking, outlines ----------
const c3NoBox=L=>c3IsCam(L)||!!c3FreeNow()&&!c3On(L); // no box round it: a camera, and 2D layers in the free view (they are not in space)
const c3Own=L=>c3IsCam(L)&&!c3FreeNow()&&c3Active()===L; // the camera you look through
function c3Arrows(c,ox,oy){const sel=gizSel();if(!sel||!c3On(sel)||c3IsCam(sel)&&!c3FreeNow())return [];const v=c3View(),P=c3Anchor(sel),p=c3Proj(v,P);if(p[2]<C3_NEAR)return [];const a=[ox+p[0]*c.zoom,oy+p[1]*c.zoom],fit=c3NoBox(sel)||c3Behind(sel)?null:gzFit(cornersOf(sel).map(([x,y])=>[ox+x*c.zoom,oy+y*c.zoom])),len=46*(!fit||mv?1:Math.max(.5,Math.min(1,fit.size/90)));if(fit&&!mv&&!fit.arrowOn)return []; // shorter on a small layer, gone on a tiny one
  return (sel.giz?['x','y']:['x','y','z']).map(k=>{const {J}=c3Axis(v,P,sel.giz?c3Unit(c3World(sel.H).slice(k==='x'?0:3,k==='x'?3:6)):k),l=Math.hypot(...J),d=[J[0]/l,J[1]/l];return {k,a,d,len,e:[a[0]+d[0]*len*dpr,a[1]+d[1]*len*dpr]}})}
// undefined = nothing special here, the ordinary handles decide
function c3GizmoAt(sx,sy,c,ox,oy){const sel=gizSel();if(!c3Ready)return undefined;if(!c3On(sel))return c3NoBox(sel)?null:undefined;
  for(const g of c3Arrows(c,ox,oy)){const t=clamp((sx-g.a[0])*g.d[0]+(sy-g.a[1])*g.d[1],14*dpr,(g.len+6)*dpr);if(Math.hypot(sx-g.a[0]-g.d[0]*t,sy-g.a[1]-g.d[1]*t)<=6*dpr)return {op:'move',axis:g.k,handle:'ax'+g.k,at:g.e}}
  return c3NoBox(sel)||c3Behind(sel)?null:undefined}
// the nearest 3D layer of its group, or the 2D layer on top; cameras are caught on their lines in the free view
function c3Hit(x,y){const free=c3FreeNow(),ok=L=>inTime(L)&&!tlLocked(L);
  if(free){const z=shown(performance.now()).zoom,v=c3View();for(const L of layers)if(c3IsCam(L)&&!tlLocked(L)&&!tlHidden(L)&&T>=L.in&&T<L.out)for(const [a,b] of c3Glyph(L,v)){const dx=b[0]-a[0],dy=b[1]-a[1],t=clamp(((x-a[0])*dx+(y-a[1])*dy)/(dx*dx+dy*dy||1),0,1);if(Math.hypot(x-a[0]-t*dx,y-a[1]-t*dy)*z<6*dpr)return L}}
  let best=null;for(let i=layers.length-1;i>=0;i--){const L=layers[i];if(!inTime(L)||c3IsCam(L))continue;
    if(c3On(L)){const w=!tlLocked(L)&&c3Inside(L,x,y);if(w&&(!best||w<best.w-1e-5))best={w,L};continue}
    if(free)continue;if(best){if(L.kind!=='Empty')return best.L}else if(ok(L)&&lyHit(L,x,y))return L}
  return best&&best.L}
// lines in space, cut behind the view: [[x,y],[x,y]] in the picture
function c3Line(v,A,B){const w=P=>c3Cam(v,P)[2]/v.D-C3_NEAR,a=w(A),b=w(B);if(a<0&&b<0)return null;const at=t=>A.map((x,i)=>x+(B[i]-x)*t);if(a<0)A=at(a/(a-b));else if(b<0)B=at(a/(a-b));return [c3Proj(v,A).slice(0,2),c3Proj(v,B).slice(0,2)]}
// a camera seen from outside: its lens point, four rays and the frame it films, half as far away as things are their own size
function c3Glyph(L,v){const q=c3Pose(L),s=.35,at=(x,y)=>c3Dir([...q.R,0,0,0],[x*comp.w/2*s,y*comp.h/2*s,q.D*s]).map((a,i)=>a+q.C[i]),f=[at(-1,-1),at(1,-1),at(1,1),at(-1,1)];
  return [...f.map(p=>[q.C,p]),...f.map((p,i)=>[p,f[(i+1)%4]]),[at(-.3,-1.12),at(0,-1.5)],[at(0,-1.5),at(.3,-1.12)],[at(.3,-1.12),at(-.3,-1.12)]].map(([a,b])=>c3Line(v,a,b)).filter(Boolean)} // the roof = which way is up
function c3Overlay(scr,lw){const v=c3View(),line=(a,b)=>{const l=c3Line(v,a,b);if(!l)return;const [p,q]=l.map(scr);oc.beginPath();oc.moveTo(...p);oc.lineTo(...q);oc.stroke()};
  const f=[[0,0,0],[comp.w,0,0],[comp.w,comp.h,0],[0,comp.h,0]];oc.save();oc.lineWidth=lw;oc.strokeStyle=col.edge;f.forEach((p,i)=>line(p,f[(i+1)%4])); // the comp's frame at depth 0
  for(const L of layers){if(!c3IsCam(L)||T<L.in||T>=L.out||tlHidden(L))continue;const on=selSet.has(L),act=c3Active()===L;oc.strokeStyle=on?col.sel:L===hover||act?col.line:col.muted;oc.lineWidth=on?2*lw:lw;
    for(const [a,b] of c3Glyph(L,v)){oc.beginPath();oc.moveTo(...scr(a));oc.lineTo(...scr(b));oc.stroke()}}oc.restore()}
function c3DrawArrows(c,ox,oy){const cl={x:col.sel,y:col.line,z:col.muted};
  for(const g of c3Arrows(c,ox,oy)){const d=dpr,hot=mv?mv.axis===g.k:gizHot&&gizHot.axis===g.k,t=Math.atan2(g.d[1],g.d[0]),e=g.e;
    gizHalo(()=>{oc.beginPath();oc.moveTo(g.a[0]+g.d[0]*8*d,g.a[1]+g.d[1]*8*d);oc.lineTo(...e);oc.moveTo(e[0]+Math.cos(t+2.6)*7*d,e[1]+Math.sin(t+2.6)*7*d);oc.lineTo(...e);oc.lineTo(e[0]+Math.cos(t-2.6)*7*d,e[1]+Math.sin(t-2.6)*7*d)},hot?3:1.75,hot?col.text:cl[g.k]);
    oc.save();oc.font=`600 ${col.textSm*d}px ${col.mono}`;oc.textAlign='center';oc.textBaseline='middle';oc.lineWidth=3*d;oc.strokeStyle=col.halo;const x=e[0]+g.d[0]*11*d,y=e[1]+g.d[1]*11*d,n=g.k.toUpperCase();oc.strokeText(n,x,y);oc.fillStyle=hot?col.text:cl[g.k];oc.fillText(n,x,y);oc.restore()}}
// the value beside the pointer
function c3Text(L,s){if(!c3On(L)||!mv||!s)return '';const f=(n,k=0)=>(Math.round(n*10**k)/10**k).toFixed(k);
  if(mv.op==='move')return `Δ ${f(L.px-s.px)}, ${f(L.py-s.py)}, ${f((L.pz||0)-(s.pz||0))} px`;
  if(mv.op==='rotate'){const k={x:'rx',y:'ry'}[mv.axis]||'rot';return `${mv.axis?mv.axis.toUpperCase()+' ':''}${f(L[k]||0,1)}°  (Δ ${f((L[k]||0)-(s[k]||0),1)}°)`}
  return mv.axis==='z'?`Z ${f((L.sz??1)*100,1)} %`:''}
// a selected camera: only its arrows (free view); the one you look through lights up its frame
function c3CamGizmo(c,ox,oy,scr,lw){const L=sel;if(c3Own(L)){oc.save();oc.strokeStyle=col.sel;oc.lineWidth=2*lw;const a=scr([0,0]),b=scr([comp.w,comp.h]);oc.strokeRect(a[0],a[1],b[0]-a[0],b[1]-a[1]);oc.restore()}
  else c3DrawArrows(c,ox,oy);if(mv&&mouse)gizPill(c3Text(L,mv.seen||mv.start),lw)}

// ---------- which values a layer has ----------
const C3_VALS={anchor_z:1,position_z:1,scale_z:1,rotation_x:1,rotation_y:1},C3_CAM={focal:1,focus:1,dof_amount:1};
function c3Has(L,g){const cam=c3IsCam(L);if(g in C3_CAM)return cam&&(g==='focal'||!!L.dof&&(g!=='focus'||!c3Target(L,'focusOn')));
  if(cam){if(!['position','position_z','rotation','rotation_x','rotation_y'].includes(g))return false;return !(g in C3_VALS)||g==='position_z'||!c3Target(L)}
  return !(g in C3_VALS)||!!L.d3&&(g!=='scale_z'||c3Deep(L))}
Object.assign(KGROUPS,{anchor_z:['az'],position_z:['pz'],scale_z:['sz'],rotation_x:['rx'],rotation_y:['ry'],focal:['focal'],focus:['focus'],dof_amount:['dofAmt']});
Object.assign(KLABEL,{anchor_z:'Anchor Z',position_z:'Position Z',scale_z:'Scale Z',rotation_x:'Rotation X',rotation_y:'Rotation Y',focal:'Focal length',focus:'Focus distance',dof_amount:'Blur amount'});
KORDER.splice(0,KORDER.length,'volume','opacity','anchor','anchor_z','position','position_z','scale','scale_z','rotation','rotation_x','rotation_y','focal','focus','dof_amount');
Object.assign(XF_VALS,{
  anchor_z:[['anchor_z','px',1,10,1,L=>L.az||0,(L,v)=>c3AnchorKeep(L,L.ax,L.ay,round1(v)),()=>0]],
  position_z:[['position_z','px',1,10,1,L=>L.pz||0,(L,v)=>L.pz=round1(v),L=>c3IsCam(L)?-round1(c3Dist(L.focal)):0]],
  scale_z:[['scale_z','%',.5,5,1,L=>(L.sz??1)*100,(L,v)=>L.sz=v/100,()=>100,-1e4,1e4]],
  rotation_x:[['rotation_x','°',.5,15,1,L=>L.rx||0,(L,v)=>L.rx=round1(v),()=>0]],
  rotation_y:[['rotation_y','°',.5,15,1,L=>L.ry||0,(L,v)=>L.ry=round1(v),()=>0]],
  focal:[['focal','mm',.2,5,1,L=>L.focal??C3_FOCAL,(L,v)=>L.focal=round1(v),()=>C3_FOCAL,1,2000]],
  focus:[['focus','px',2,50,0,L=>L.focus??0,(L,v)=>L.focus=Math.round(v),()=>Math.round(c3Dist(C3_FOCAL)),1,1e6]],
  dof_amount:[['dof_amount','%',.5,5,0,L=>L.dofAmt??30,(L,v)=>L.dofAmt=Math.round(v),()=>30,0,100]]});
Object.assign(LABELS,{'param.three_d':'3D','param.dof':'Depth of field',...Object.fromEntries([...Object.keys(C3_VALS),...Object.keys(C3_CAM)].map(g=>['param.'+g,KLABEL[g]]))});
Object.assign(DRV_ID,{anchor_z:'az',position_z:'pz',scale_z:'sz',rotation_x:'rx',rotation_y:'ry',focal:'focal',focus:'focus',dof_amount:'dofAmt'});DRV_PCT.sz=1;for(const g in DRV_ID)if(g in C3_VALS||g in C3_CAM)DRV_NAME[DRV_ID[g]]=KLABEL[g];
Object.assign(TL_VALUE_ICON,{anchor_z:'layer.center_anchor',position_z:'layer.reset_position',scale_z:'layer.reset_scale',rotation_x:'layer.reset_rotation',rotation_y:'layer.reset_rotation',focal:'layer.new_camera',focus:'layer.new_camera',dof_amount:'layer.new_camera'});
// the rows of Transform in Properties. rows = the ordinary ones by key group
function c3Rows(L,rows,tc,xf,isOp){const act={anchor_z:isOp('anchor'),position_z:isOp('move'),scale_z:isOp('scale'),rotation_x:isOp('rotate'),rotation_y:isOp('rotate')},row=g=>rows[g]||makeRow(lbl('param.'+g),'',xf(g),{kg:g,act:act[g]});
  const sw=(id,key,fn)=>{const c=tc({id,type:'bool',default:false},lbl('param.'+id),L=>!!L[key],(L,v)=>{L[key]=v},()=>false);c.change=fn;c.reset=()=>c.get()&&fn(false);return makeRow(lbl('param.'+id),'',[c])};
  if(c3IsCam(L)){const flip=v=>{pushMulti(fwAll(L).filter(c3IsCam).map(o=>{const from={dof:!!o.dof};o.dof=v;return {L:o,from,to:{dof:v}}}),'depth of field');panelBuild();dirty=true;tlRender(true)};
    return ['position','position_z',...(c3Target(L)?[]:['rotation_x','rotation_y']),'rotation','focal'].map(row).concat(c3Pick(L,'lookAt','Look at'),sw('dof','dof',flip),L.dof?[c3Pick(L,'focusOn','Focus on'),...(c3Has(L,'focus')?[row('focus')]:[]),row('dof_amount')]:[])}
  const out=[];for(const g of ['blend','opacity','solid','three_d','anchor','anchor_z','position','position_z','scale','scale_z','rotation','rotation_x','rotation_y']){
    if(g==='three_d'){if(c3Can(L))out.push(sw('three_d','d3',v=>c3Toggle(fwAll(L),v)))}else if(g in rows){if(rows[g])out.push(rows[g])}else if(c3Has(L,g))out.push(row(g))}
  return out}
// a row that names another layer: Look at, Focus on. The same layer field as in Nodes: a searchable list, or drag a clip onto it
function c3Pick(L,key,label){const fits=(o,L)=>o!==L&&!lyDescends(o,L)&&!o.audioOnly&&!c3IsCam(o)&&o.kind!=='Adjustment';
  const set=uid=>{const to={[key]:uid||null};pushMulti(fwAll(L).filter(o=>c3IsCam(o)&&(!uid||fits(lyByUid(uid),o))).map(o=>{const from={[key]:o[key]||null};o[key]=uid||null;return {L:o,from,to}}),label.toLowerCase());panelBuild();dirty=true;tlRender(true)};
  return makeRow(label,'',[{p:{id:key,type:'layer'},label,get:()=>c3Target(L,key)?.uid||null,base:()=>null,set,change:set,begin(){},commit(){},reset:()=>set(null),fits:o=>fits(o,L)}])}
// Position, Scale and Rotation keyed as a whole take their 3D values along
const C3_ALL={position:['position','position_z'],rotation:['rotation','rotation_x','rotation_y'],scale:['scale','scale_z'],anchor:['anchor','anchor_z']};
// linked, Scale takes the depth along too
for(const d of XF_VALS.scale){const f=d[6];d[6]=(L,v)=>{const was=d[5](L);f(L,v);if(L.d3&&L.slink!==false&&was&&c3Deep(L))L.sz=c3R3((L.sz??1)*v/was)}}
const c3All=(L,g)=>(C3_ALL[g]||[g]).filter(x=>c3Has(L,x));
function c3KeyAll(L,g){const gs=[...new Set(fwAll(L).flatMap(o=>c3All(o,g)))].filter(x=>c3Has(L,x));if(gs.length)keyEach(L,gs,'key '+KLABEL[g],(o,x)=>setKey(o,x,T))} // all first, then evaluated: a value not keyed yet must not fall back to its last key
const c3Reset=(L,g)=>g==='position'?{px:comp.w/2,py:comp.h/2,...(L.d3&&{pz:c3IsCam(L)?-round1(c3Dist(L.focal)):0})}:g==='rotation'?{rot:0,...(L.d3&&{rx:0,ry:0})}:c3IsCam(L)?{}:{sx:1,sy:1,...(L.d3&&{sz:1})};
const c3IsReset=(L,g)=>Object.entries(c3Reset(L,g)).every(([k,v])=>ndNear(L[k]??0,v));

// ---------- pre-compose: 3D layers take a copy of the cameras along, so the picture stays (nestcomp.js) ----------
function c3Bring(ts){if(!ts.some(L=>L.d3&&!c3IsCam(L))||ts.some(c3IsCam))return [];const a=Math.min(...ts.map(L=>L.in)),b=Math.max(...ts.map(L=>L.out));
  return layers.filter(L=>c3IsCam(L)&&L.in<b&&L.out>a&&!L.muted&&!tlHidden(L)).map(K=>{const N=layerClone(K,false),v=c3Pose(K);upload(N,lyCanvas(1,1,null));
    if(N.parent){N.parent=null;[N.px,N.py,N.pz]=v.C.map(c3R1)}
    for(const k of ['lookAt','focusOn'])if(N[k]&&!ts.some(o=>o.uid===N[k])){if(k==='lookAt'){const r=c3Angles(v.R,[N.rx||0,N.ry||0,N.rot||0]);[N.rx,N.ry,N.rot]=r.map(c3R1)}else N.focus=Math.round(c3Cam(v,c3Anchor(lyByUid(N[k])||K))[2]);N[k]=null}
    delete N.drv;return N})}

// ---------- the button in the viewer header and the commands ----------
const c3B=el('button','c-iconbtn');c3B.id='c3btn';c3B.hidden=true;c3B.innerHTML=cmdIcon('view.free_3d')||'';c3B.setAttribute('aria-label','3D view');c3B.dataset.tip='3D view (Num 0)';c3B.addEventListener('click',()=>c3FreeSet(!c3FreeNow()));$('compbar').prepend(c3B);
function c3Btn(){const on=!!c3FreeNow(),some=!!COMPS[compCur]&&c3Some();if(c3B.hidden===some)c3B.hidden=!some;if(c3B.getAttribute('aria-pressed')!==String(on)){c3B.setAttribute('aria-pressed',on);for(const id of ['rulerbtn','guidebtn'])$(id).disabled=on}}
COMMANDS.push({id:'layer.new_camera',name:'New camera',aliases:['camera','3d','lens','new','add','view'],panels:['timeline','viewer'],run:()=>c3NewCamera()},
  {id:'layer.three_d',name:'3D layer',aliases:['3d','three','depth','space','z','switch'],panels:['timeline','viewer','properties'],checked:()=>!!sel&&sel!==comp&&!!sel.d3&&c3Can(sel),run:()=>c3Toggle([...selSet])},
  {id:'view.free_3d',name:'3D view',kbd:'Num 0',aliases:['3d','free','orbit','camera','perspective','outside'],panels:['viewer'],checked:()=>!!c3FreeNow(),run:()=>c3FreeSet(!c3FreeNow())},
  {id:'view.camera_here',name:'Camera to this view',kbd:'Ctrl Alt Num 0',aliases:['3d','camera','align','view','here'],panels:['viewer'],run:()=>c3CameraHere()});
KEYMAP.push({verb:'3D view',k:'Num 0',code:'Numpad0',mods:'',cmd:'view.free_3d',run:{viewer:()=>c3FreeSet(!c3FreeNow())},do:{viewer:'Camera view / free 3D view'}},
  {verb:'3D view',k:'Ctrl+Alt+Num 0',code:'Numpad0',mods:'Ctrl+Alt+',cmd:'view.camera_here',run:{viewer:()=>c3CameraHere()},do:{viewer:'Camera to the free 3D view'}},
  {verb:'Lock axis',k:'Z',do:{viewer:'While moving, scaling or rotating a 3D layer: lock to Z'}});
KM_MOUSE.push(['Shift+middle drag','Viewer: orbit in the free 3D view']);
ViewTools.onChange(id=>{if(id!=='select')c3FreeSet(false)}); // the tools draw in the picture
c3Ready=true;
