// ---------- Paths 1/1: the maths and the drawing shared by vector shapes and masks (Magnus 2026-12-22) ----------
// A path is {c: closed, p: [[x, y, inX, inY, outX, outY, feather], ...]}; handles are relative to their point.
// A path is NEVER changed in place: every edit makes a new one, so undo and keyframes can keep the old one.
// A shape's values (vector.js) go through these steps, in this order:
//   path / polygon / star -> round corners -> shapes that add or cut -> offset -> trim -> repeater
// Bezier curves are kept as long as possible; add/cut, offset and trim work on fine polylines (Clipper), made for the size on screen.

const VP_K=.5522847498; // a quarter of a circle as a curve
const vpPt=(x,y,ix=0,iy=0,ox=0,oy=0,f=0)=>[x,y,ix,iy,ox,oy,f];
const vpLerp=(a,b,t)=>a+(b-a)*t;
// between two keyframes. Edits keep the number of points the same in every key; if they ever differ the first one holds
function vpMix(a,b,t){if(!a||!b||a.p.length!==b.p.length)return t<1?a:b;return {c:a.c,p:a.p.map((q,i)=>q.map((v,k)=>vpLerp(v,b.p[i][k]||0,t)))}}
const vpRect=(w,h)=>({c:true,p:[[-w/2,-h/2],[w/2,-h/2],[w/2,h/2],[-w/2,h/2]].map(([x,y])=>vpPt(x,y))});
function vpEllipse(w,h){const a=w/2,b=h/2,k=VP_K;return {c:true,p:[vpPt(0,-b,-a*k,0,a*k,0),vpPt(a,0,0,-b*k,0,b*k),vpPt(0,b,a*k,0,-a*k,0),vpPt(-a,0,0,b*k,0,-b*k)]}}
function vpPolygon(n,rx,ry=rx,inner=null){n=Math.max(3,Math.round(n));const p=[],m=inner===null?n:n*2;
  for(let i=0;i<m;i++){const a=-Math.PI/2+i/m*Math.PI*2,q=inner!==null&&i%2?inner:1;p.push(vpPt(Math.cos(a)*rx*q,Math.sin(a)*ry*q))}return {c:true,p}}

// ---------- segments ----------
const vpSegs=P=>P.p.length<2?0:P.c?P.p.length:P.p.length-1;
// segment i as [x0,y0, x1,y1, x2,y2, x3,y3]
function vpSeg(P,i){const a=P.p[i],b=P.p[(i+1)%P.p.length];return [a[0],a[1],a[0]+a[4],a[1]+a[5],b[0]+b[2],b[1]+b[3],b[0],b[1]]}
const vpStraight=s=>{const l=(x,y)=>Math.abs((x-s[0])*(s[7]-s[1])-(y-s[1])*(s[6]-s[0]))<1e-6*(1+Math.hypot(s[6]-s[0],s[7]-s[1])**2);return l(s[2],s[3])&&l(s[4],s[5])};
function vpAt(s,t){const u=1-t,a=u*u*u,b=3*u*u*t,c=3*u*t*t,d=t*t*t;return [a*s[0]+b*s[2]+c*s[4]+d*s[6],a*s[1]+b*s[3]+c*s[5]+d*s[7]]}
function vpSplitSeg(s,t){const m=(i,j,q)=>[vpLerp(q[i],q[j],t),vpLerp(q[i+1],q[j+1],t)],a=m(0,2,s),b=m(2,4,s),c=m(4,6,s),d=m(0,2,[...a,...b]),e=m(0,2,[...b,...c]),f=m(0,2,[...d,...e]);
  return [[s[0],s[1],...a,...d,...f],[...f,...e,...c,s[6],s[7]]]}
// points along a segment, close enough for `tol` (path px); without the last one
function vpFlatSeg(s,tol,out,ts){if(vpStraight(s)){out.push([s[0],s[1]]);if(ts)ts.push(0);return}
  const dd=Math.max(Math.hypot(s[0]-2*s[2]+s[4],s[1]-2*s[3]+s[5]),Math.hypot(s[2]-2*s[4]+s[6],s[3]-2*s[5]+s[7])),n=Math.min(256,Math.max(2,Math.ceil(Math.sqrt(.75*dd/Math.max(tol,1e-6)))));
  for(let i=0;i<n;i++){out.push(vpAt(s,i/n));if(ts)ts.push(i/n)}}
function vpFlat(P,tol){const out=[];const n=vpSegs(P);for(let i=0;i<n;i++)vpFlatSeg(vpSeg(P,i),tol,out);if(!P.c&&P.p.length){const q=P.p[P.p.length-1];out.push([q[0],q[1]])}return {c:P.c,l:out}}
// the closest spot on the path: {i: segment, t, x, y, d}
function vpNear(P,x,y,tf=q=>q){let best=null;const n=vpSegs(P);
  for(let i=0;i<n;i++){const s=vpSeg(P,i);const try1=t=>{const q=tf(vpAt(s,t)),d=Math.hypot(q[0]-x,q[1]-y);if(!best||d<best.d)best={i,t,d}};
    for(let k=0;k<=24;k++)try1(k/24);if(best&&best.i===i)for(let st=1/48;st>1e-4;st/=2){const t=best.t;if(t-st>0)try1(t-st);if(t+st<1)try1(t+st)}}
  if(best){const q=vpAt(vpSeg(P,best.i),best.t);best.x=q[0];best.y=q[1]}return best}
// a point on segment i at t; the curve keeps its form
function vpInsert(P,i,t){const n=P.p.length;if(i>=vpSegs(P))return P;const [a,b]=vpSplitSeg(vpSeg(P,i),t),p=P.p.map(q=>[...q]),j=(i+1)%n,A=p[i],B=p[j];
  A[4]=a[2]-a[0];A[5]=a[3]-a[1];B[2]=b[4]-b[6];B[3]=b[5]-b[7];p.splice(i+1,0,vpPt(b[0],b[1],a[4]-a[6],a[5]-a[7],b[2]-b[0],b[3]-b[1],vpLerp(A[6]||0,B[6]||0,t)));return {c:P.c,p}}
const vpDrop=(P,set)=>{const p=P.p.filter((_,i)=>!set.has(i));return {c:P.c&&p.length>2,p}};
// smooth = the two handles lie on one line; a corner has none, or two that are free of each other
const vpSmooth=q=>{const a=Math.hypot(q[2],q[3]),b=Math.hypot(q[4],q[5]);return a>1e-6&&b>1e-6&&Math.abs(q[2]*q[5]-q[3]*q[4])<1e-3*a*b&&q[2]*q[4]+q[3]*q[5]<0};
const vpCorner=q=>Math.hypot(q[2],q[3])<1e-6&&Math.hypot(q[4],q[5])<1e-6;
// a corner gets handles along the line between its neighbours
function vpMakeSmooth(P,i){const n=P.p.length,q=[...P.p[i]],a=P.p[(i-1+n)%n],b=P.p[(i+1)%n],pa=P.c||i>0?a:q,pb=P.c||i<n-1?b:q;let dx=pb[0]-pa[0],dy=pb[1]-pa[1];const l=Math.hypot(dx,dy)||1;dx/=l;dy/=l;
  const la=Math.hypot(q[0]-pa[0],q[1]-pa[1])/3,lb=Math.hypot(pb[0]-q[0],pb[1]-q[1])/3;q[2]=-dx*la;q[3]=-dy*la;q[4]=dx*lb;q[5]=dy*lb;return q}
const vpReverse=P=>({c:P.c,p:[...P.p].reverse().map(q=>[q[0],q[1],q[4],q[5],q[2],q[3],q[6]||0])});
// box of points
function vpBox(ps){let a=Infinity,b=Infinity,c=-Infinity,d=-Infinity;for(const q of ps){if(q[0]<a)a=q[0];if(q[0]>c)c=q[0];if(q[1]<b)b=q[1];if(q[1]>d)d=q[1]}return a>c?null:[a,b,c,d]}
const vpUnite=(a,b)=>!a?b:!b?a:[Math.min(a[0],b[0]),Math.min(a[1],b[1]),Math.max(a[2],b[2]),Math.max(a[3],b[3])];

// ---------- round corners: every sharp corner gets a circle's arc, like in Illustrator ----------
function vpRound(P,r){const n=P.p.length,ns=vpSegs(P);if(!(r>0)||n<3)return P;
  const len=s=>{let l=0,q=[s[0],s[1]];for(let i=1;i<=12;i++){const w=vpAt(s,i/12);l+=Math.hypot(w[0]-q[0],w[1]-q[1]);q=w}return l},
    tAt=(s,d)=>{if(vpStraight(s)&&Math.hypot(s[2]-s[0],s[3]-s[1])<1e-9&&Math.hypot(s[4]-s[6],s[5]-s[7])<1e-9){ // a plain line: its curve speed is not even
        const f=clamp(d/(Math.hypot(s[6]-s[0],s[7]-s[1])||1),0,1);let a=0,b=1;for(let i=0;i<40;i++){const m=(a+b)/2;m*m*(3-2*m)<f?a=m:b=m}return (a+b)/2}
      let l=0,q=[s[0],s[1]];for(let i=1;i<=64;i++){const w=vpAt(s,i/64),e=Math.hypot(w[0]-q[0],w[1]-q[1]);if(l+e>=d)return (i-1+(d-l)/(e||1))/64;l+=e;q=w}return 1};
  const segs=Array.from({length:ns},(_,i)=>vpSeg(P,i)),L=segs.map(len),cut=[];
  for(let i=0;i<n;i++){cut[i]=null;if(!P.c&&(i===0||i===n-1)||vpSmooth(P.p[i]))continue;const si=(i-1+ns)%ns,a=segs[si],b=segs[i%ns];
    const din=vpAt(a,1-1e-3),dou=vpAt(b,1e-3),u=[din[0]-a[6],din[1]-a[7]],v=[dou[0]-b[0],dou[1]-b[1]],lu=Math.hypot(...u)||1,lv=Math.hypot(...v)||1,cs=clamp((u[0]*v[0]+u[1]*v[1])/(lu*lv),-1,1),th=Math.acos(cs);
    if(th>Math.PI-.02||th<1e-3)continue;const d=Math.min(r/Math.tan(th/2),L[si]/2*.999,L[i%ns]/2*.999);cut[i]={d,h:4/3*Math.tan((Math.PI-th)/4)*d*Math.tan(th/2)}}
  const out=[];
  for(let i=0;i<n;i++){const q=P.p[i],k=cut[i];
    if(!k){out.push({q:[...q]});continue}
    const A=segs[(i-1+ns)%ns],B=segs[i%ns],ta=1-tAt([A[6],A[7],A[4],A[5],A[2],A[3],A[0],A[1]],k.d),tb=tAt(B,k.d),a=vpSplitSeg(A,ta)[0],b=vpSplitSeg(B,tb)[1];
    const dir=(x,y,fx,fy)=>{const l=Math.hypot(x,y);return l>1e-6?[x/l,y/l]:[fx/(Math.hypot(fx,fy)||1),fy/(Math.hypot(fx,fy)||1)]},ua=dir(a[6]-a[4],a[7]-a[5],q[0]-a[6],q[1]-a[7]),ub=dir(b[2]-b[0],b[3]-b[1],b[0]-q[0],b[1]-q[1]);
    const zero=s=>Math.hypot(s[2]-s[0],s[3]-s[1])<1e-9&&Math.hypot(s[4]-s[6],s[5]-s[7])<1e-9;
    out.push({ta,q:vpPt(a[6],a[7],0,0,ua[0]*k.h,ua[1]*k.h,q[6]||0)},{tb,q:vpPt(b[0],b[1],-ub[0]*k.h,-ub[1]*k.h,0,0,q[6]||0)});out[out.length-2].z=zero(A);out[out.length-1].z=zero(B);out[out.length-1].i=i;out[out.length-2].i=i}
  // what is left of each side between two cuts keeps its curve
  const m=out.length,first=Array(n),last=Array(n);{let k=0;for(let i=0;i<n;i++){first[i]=k;last[i]=cut[i]?k+1:k;k=last[i]+1}}
  for(let i=0;i<ns;i++){const s=segs[i],j=(i+1)%n,a=out[last[i]],b=out[first[j]];if(vpStraight(s)&&Math.hypot(s[2]-s[0],s[3]-s[1])<1e-9&&Math.hypot(s[4]-s[6],s[5]-s[7])<1e-9){a.q[4]=a.q[5]=0;b.q[2]=b.q[3]=0;continue}
    const t0=a.tb||0,t1=b.ta??1,mid=vpSplitSeg(vpSplitSeg(s,t1)[0],t1?t0/t1:0)[1];a.q[4]=mid[2]-mid[0];a.q[5]=mid[3]-mid[1];b.q[2]=mid[4]-mid[6];b.q[3]=mid[5]-mid[7]}
  return {c:P.c,p:out.map(o=>o.q)}}

// ---------- polylines: {c, l:[[x,y],...]} ----------
const vpLines=(gs,tol)=>gs.map(g=>g.l?g:vpFlat(g,tol));
const vpTf=(m,x,y)=>[m[0]*x+m[2]*y+m[4],m[1]*x+m[3]*y+m[5]];
const vpMove=(gs,m)=>gs.map(g=>g.l?{c:g.c,l:g.l.map(q=>vpTf(m,q[0],q[1]))}:{c:g.c,p:g.p.map(q=>{const v=(x,y)=>[m[0]*x+m[2]*y,m[1]*x+m[3]*y];return [...vpTf(m,q[0],q[1]),...v(q[2],q[3]),...v(q[4],q[5]),q[6]||0]})});
const VP_INT=1024; // Clipper counts in whole numbers
const vpToC=gs=>gs.filter(g=>g.l.length>1).map(g=>g.l.map(q=>({X:Math.round(q[0]*VP_INT),Y:Math.round(q[1]*VP_INT)})));
const vpFromC=ps=>ps.map(p=>({c:true,l:p.map(q=>[q.X/VP_INT,q.Y/VP_INT])}));
{const s=document.createElement('script');s.src='vector/clipper.js';s.onload=()=>{vpC++;dirty=true};document.head.append(s)}
let vpC=0; // changes when Clipper is there: pictures made without it are drawn again
const vpHasC=()=>typeof ClipperLib!=='undefined';
// a and b are areas; op: add | subtract | intersect | exclude
function vpBool(a,b,op){if(!vpHasC())return a;const K=ClipperLib,c=new K.Clipper(),out=new K.Paths(),nz=K.PolyFillType.pftNonZero;
  const solid=x=>K.Clipper.SimplifyPolygons(vpToC(x),K.PolyFillType.pftEvenOdd); // one path crossing itself fills like it does on screen
  c.AddPaths(solid(a),K.PolyType.ptSubject,true);c.AddPaths(solid(b),K.PolyType.ptClip,true);
  c.Execute({add:K.ClipType.ctUnion,subtract:K.ClipType.ctDifference,intersect:K.ClipType.ctIntersection,exclude:K.ClipType.ctXor}[op],out,nz,nz);return vpFromC(out)}
function vpOffset(gs,d,join,tol){if(!vpHasC()||!d)return gs;const K=ClipperLib,J=K.JoinType,o=new K.ClipperOffset(4,Math.max(8,tol*VP_INT)),out=new K.Paths(),jt={round:J.jtRound,miter:J.jtMiter,bevel:J.jtSquare}[join]??J.jtRound;
  const shut=gs.filter(g=>g.c),open=gs.filter(g=>!g.c); // an open line has no inside: it stays as it is
  if(!shut.length)return gs;o.AddPaths(K.Clipper.SimplifyPolygons(vpToC(shut),K.PolyFillType.pftEvenOdd),jt,K.EndType.etClosedPolygon);o.Execute(out,d*VP_INT);return [...vpFromC(out),...open]}
// the part from a to b (0..1, may run past 1 on a closed line), measured along all of them together
function vpTrim(gs,a,b){if(b<a)[a,b]=[b,a];if(b-a>=1-1e-9)return gs;if(b-a<=1e-9)return [];const sh=Math.floor(a);a-=sh;b-=sh;
  const ls=gs.map(g=>{const l=g.c?[...g.l,g.l[0]]:g.l,at=[0];for(let i=1;i<l.length;i++)at.push(at[i-1]+Math.hypot(l[i][0]-l[i-1][0],l[i][1]-l[i-1][1]));return {c:g.c,l,at,n:at[at.length-1]}}),all=ls.reduce((n,g)=>n+g.n,0);if(!all)return [];
  const cut=(g,p,q)=>{const out=[],pos=d=>{let i=1;while(i<g.at.length-1&&g.at[i]<d)i++;const f=(d-g.at[i-1])/(g.at[i]-g.at[i-1]||1);return [vpLerp(g.l[i-1][0],g.l[i][0],f),vpLerp(g.l[i-1][1],g.l[i][1],f)]};out.push(pos(p));for(let i=0;i<g.l.length;i++)if(g.at[i]>p+1e-9&&g.at[i]<q-1e-9)out.push(g.l[i]);out.push(pos(q));return out};
  const res=[];for(const [p,q] of b>1?[[a,1],[0,b-1]]:[[a,b]]){let at=0;for(const g of ls){const s=Math.max(0,p*all-at),e=Math.min(g.n,q*all-at);at+=g.n;if(e-s>1e-9)res.push({g,s,e,l:cut(g,s,e)})}}
  // the end and the start of a closed line are one piece
  const out=[];for(const r of res){const w=r.g.c&&out.find(o=>o.g===r.g&&Math.abs(o.e-r.g.n)<1e-6&&r.s<1e-9);if(w){w.l=[...w.l,...r.l.slice(1)];w.e=r.e}else out.push(r)}
  return out.map(r=>({c:r.s<1e-9&&Math.abs(r.e-r.g.n)<1e-6&&r.g.c,l:r.l}))}

// ---------- drawing ----------
function vpTrace(g,gs){for(const s of gs){if(s.l){if(!s.l.length)continue;g.moveTo(s.l[0][0],s.l[0][1]);for(let i=1;i<s.l.length;i++)g.lineTo(s.l[i][0],s.l[i][1])}
    else{if(!s.p.length)continue;g.moveTo(s.p[0][0],s.p[0][1]);for(let i=0,n=vpSegs(s);i<n;i++){const q=vpSeg(s,i);vpStraight(q)?g.lineTo(q[6],q[7]):g.bezierCurveTo(q[2],q[3],q[4],q[5],q[6],q[7])}}
    if(s.c)g.closePath()}}
