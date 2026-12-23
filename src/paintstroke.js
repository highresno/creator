// ---------- Paint 1/4: STROKES, how they are kept and drawn (Magnus 2026-12-23, thread "Build an animatable paint brush") ----------
// A stroke is data, never pixels: {id, t, erase, size, hard, op, flow, color, pts:Float32Array[x,y,pressure, …]}. size = diameter,
// size and points in the px of the layer it lies on; hard, op, flow 0..1. A stroke never changes after it is made, so everybody
// (undo, copies, split clips, nested comps, masks) shares it by its id. The strokes live in the browser's IndexedDB; the
// project holds only their ids, in painted order.
//   Strokes.add(s)                    keeps a new stroke, gives it its id
//   Strokes.load(ids), .get(id), .rev   rev grows when strokes arrive
//   Strokes.pic().draw({ids, w, h, k, gx, gy, start, end, live})   -> a canvas (premultiplied by the browser as usual)
//        w x h px, k = canvas px per layer px, gx/gy = room left of and above the layer, start/end = 0..100 % of the
//        painted length. all = everything a stroke touched, erased or painted. Keep one pic per place that shows them: it only draws what is new.
//   Strokes.bounds(ids), .hit(ids,x,y)
var Strokes=(()=>{
  const all=new Map(),asked=new Set(),shape=new WeakMap(),sprites=new Map();let rev=0,told=false;
  // ---------- the browser's store ----------
  const open=()=>new Promise((ok,no)=>{const r=indexedDB.open('create.paint',1);r.onupgradeneeded=()=>r.result.createObjectStore('s');r.onsuccess=()=>ok(r.result);r.onerror=()=>no(r.error)});
  let base=null;const db=()=>base||(base=open());
  const run=(mode,fn)=>db().then(d=>new Promise((ok,no)=>{const t=d.transaction('s',mode),out=fn(t.objectStore('s'));t.oncomplete=()=>ok(out);t.onerror=t.onabort=()=>no(t.error)}));
  function add(s){s.id=Array.from(crypto.getRandomValues(new Uint8Array(8)),b=>(b%36).toString(36)).join('')+(all.size%1296).toString(36);s.t=Date.now();all.set(s.id,s);
    run('readwrite',o=>{o.put(s,s.id)}).catch(()=>{if(!told){told=true;toast('Paint could not be saved. Check browser storage.')}});return s}
  function load(ids){const want=[...new Set(ids)].filter(id=>!all.has(id)&&!asked.has(id));if(!want.length)return Promise.resolve();for(const id of want)asked.add(id);
    return run('readonly',o=>want.map(id=>o.get(id))).then(rs=>{let gone=0;rs.forEach((r,i)=>{if(r.result)all.set(want[i],r.result);else gone++});rev++;dirty=true;if(gone)toast('Some paint strokes are missing')}).catch(()=>toast('Could not read the paint strokes'))}
  // strokes no project uses any more; a day old, so nothing another tab is just painting
  const tidy=used=>run('readwrite',o=>{const r=o.openCursor();r.onsuccess=()=>{const c=r.result;if(!c)return;if(!used.has(c.key)&&Date.now()-(c.value.t||0)>864e5)c.delete();c.continue()}}).catch(()=>{});

  // ---------- points -> dabs ----------
  // hard and full flow: one shape with a clean edge at any size. Else soft dabs that build up
  const solid=s=>s.flow>=1&&s.hard>=.985;
  // the curve runs through the middles between the points, so a fast mouse still gives a round line. d = [x,y,radius,length so far, …]
  function walker(s){const d=[],gap=solid(s)?.2:.1;let n=0,ax,ay,ap,cx,cy,cp,len=0,next=0;
    const put=(x,y,p)=>{const r=Math.max(.05,s.size/2*p);d.push(x,y,r,len);next=len+Math.max(.35,r*2*gap)};
    const line=(x,y,p)=>{const L=Math.hypot(x-ax,y-ay);if(L<1e-6)return;const l0=len;while(next<=l0+L){const t=(next-l0)/L;len=next;put(ax+(x-ax)*t,ay+(y-ay)*t,ap+(p-ap)*t)}len=l0+L;ax=x;ay=y;ap=p};
    return {d,get len(){return len},
      to(x,y,p){if(!n++){ax=cx=x;ay=cy=y;ap=cp=p;put(x,y,p);return}
        const mx=(cx+x)/2,my=(cy+y)/2,mp=(cp+p)/2,x0=ax,y0=ay,p0=ap,m=Math.min(24,Math.ceil((Math.hypot(cx-x0,cy-y0)+Math.hypot(mx-cx,my-cy))/Math.max(1,s.size*.1)));
        for(let i=1;i<=m;i++){const t=i/m,u=1-t;line(u*u*x0+2*u*t*cx+t*t*mx,u*u*y0+2*u*t*cy+t*t*my,u*u*p0+2*u*t*cp+t*t*mp)}cx=x;cy=y;cp=p},
      end(){if(n>1){line(cx,cy,cp);const i=d.length-4;if(Math.hypot(d[i]-cx,d[i+1]-cy)>1e-3)put(cx,cy,cp)}}}}
  function box(d){let x0=1e9,y0=1e9,x1=-1e9,y1=-1e9;for(let i=0;i<d.length;i+=4){const r=d[i+2]+1;if(d[i]-r<x0)x0=d[i]-r;if(d[i]+r>x1)x1=d[i]+r;if(d[i+1]-r<y0)y0=d[i+1]-r;if(d[i+1]+r>y1)y1=d[i+1]+r}return [x0,y0,x1,y1]}
  function shapeOf(s){let q=shape.get(s);if(!q){const w=walker(s),p=s.pts;for(let i=0;i<p.length;i+=3)w.to(p[i],p[i+1],p[i+2]);w.end();q={d:Float32Array.from(w.d),len:Math.max(1,w.len)};q.box=box(q.d);shape.set(s,q)}return q}

  // ---------- dabs -> pixels ----------
  function sprite(s,rpx){const S=2**Math.min(9,Math.max(3,Math.ceil(Math.log2(rpx*2+2)))),h=Math.max(0,Math.min(s.hard,1-1/Math.max(1,rpx))),key=[S,Math.round(h*200),s.color].join();let c=sprites.get(key);if(c)return c;
    c=document.createElement('canvas');c.width=c.height=S;const g=c.getContext('2d'),R=S/2,f=g.createRadialGradient(R,R,0,R,R,R),hex=s.color.replace('#','').slice(0,6),col=[0,2,4].map(i=>parseInt(hex.slice(i,i+2),16)||0).join();
    const at=(t,v)=>f.addColorStop(t,`rgba(${col},${v.toFixed(4)})`);at(0,1);for(let i=0;i<=16;i++)at(h+(1-h)*i/16,.5+.5*Math.cos(Math.PI*i/16)); // tokens-ok: content colour
    g.fillStyle=f;g.fillRect(0,0,S,S);if(sprites.size>80)sprites.clear();sprites.set(key,c);return c}
  // the dabs from index i0 whose length lies in a..b, onto g
  function ink(g,s,d,k,gx,gy,a,b,i0=0){g.save();g.setTransform(k,0,0,k,gx*k,gy*k);
    if(solid(s)){const pts=[],at=(i,l)=>{const t=(l-d[i+3])/((d[i+7]-d[i+3])||1);return [d[i]+(d[i+4]-d[i])*t,d[i+1]+(d[i+5]-d[i+1])*t,d[i+2]+(d[i+6]-d[i+2])*t]};let even=true;
      const dab=(x,y,r,keep)=>{const q=pts[pts.length-1];if(q&&!keep&&Math.hypot(x-q[0],y-q[1])*k<.7&&Math.abs(r-q[2])*k<.1)return;if(q&&Math.abs(r-q[2])>1e-3)even=false;pts.push([x,y,r])}; // closer than a pixel says nothing new
      for(let i=Math.max(0,i0-4);i<d.length;i+=4){const l=d[i+3],more=i+4<d.length;if(l<a){if(more&&d[i+7]>a)dab(...at(i,a),true);continue}if(l>b)break;dab(d[i],d[i+1],d[i+2],!more);if(more&&d[i+7]>b)dab(...at(i,b),true)} // starts and stops between two dabs, so it grows evenly
      g.fillStyle=g.strokeStyle='#'+s.color.replace('#','').slice(0,6);
      if(even&&pts.length>1){g.lineWidth=pts[0][2]*2;g.lineCap=g.lineJoin='round';g.beginPath();pts.forEach((q,i)=>i?g.lineTo(q[0],q[1]):g.moveTo(q[0],q[1]));g.stroke()}
      else{const p=new Path2D();let q=null;for(const [x,y,r] of pts){p.moveTo(x+r,y);p.arc(x,y,r,0,Math.PI*2);if(q){const l=Math.hypot(x-q[0],y-q[1]);if(l>1e-6){const nx=(y-q[1])/l,ny=(q[0]-x)/l; // same turn as the circles, so the shapes add up
            p.moveTo(q[0]+nx*q[2],q[1]+ny*q[2]);p.lineTo(x+nx*r,y+ny*r);p.lineTo(x-nx*r,y-ny*r);p.lineTo(q[0]-nx*q[2],q[1]-ny*q[2]);p.closePath()}}q=[x,y,r]}g.fill(p)}}
    else{g.globalAlpha*=s.flow;for(let i=i0;i<d.length;i+=4){if(d[i+3]<a)continue;if(d[i+3]>b)break;const r=d[i+2],e=r<.5/k?.5/k:r;g.drawImage(sprite(s,e*k),d[i]-e,d[i+1]-e,e*2,e*2)}}
    g.restore()}
  const canvas=()=>{const c=document.createElement('canvas');c.width=c.height=1;return c},fit=(c,w,h)=>{if(c.width!==w||c.height!==h){c.width=w;c.height=h}else{const g=c.getContext('2d');g.setTransform(1,0,0,1,0,0);g.clearRect(0,0,w,h)}return c.getContext('2d')};
  const mode=(s,o)=>s.erase&&!o.all?'destination-out':'source-over';
  function lay(g,s,q,o,a,b,tmp){ // a whole stroke over what is there: its opacity counts once, however often it crosses itself
    if(s.op>=1){g.save();g.globalCompositeOperation=mode(s,o);ink(g,s,q.d,o.k,o.gx,o.gy,a,b);g.restore();return}
    const x=Math.max(0,Math.floor((q.box[0]+o.gx)*o.k)),y=Math.max(0,Math.floor((q.box[1]+o.gy)*o.k)),w=Math.min(o.w,Math.ceil((q.box[2]+o.gx)*o.k))-x,h=Math.min(o.h,Math.ceil((q.box[3]+o.gy)*o.k))-y;if(w<1||h<1)return;
    const t=fit(tmp,w,h);ink(t,s,q.d,o.k,o.gx-x/o.k,o.gy-y/o.k,a,b);g.save();g.globalAlpha=s.op;g.globalCompositeOperation=mode(s,o);g.drawImage(tmp,x,y);g.restore()}
  function pic(){const base=canvas(),out=canvas(),tmp=canvas();let geo='',done=[];
    return {draw(o){const ss=o.ids.map(id=>all.get(id)).filter(Boolean),qs=ss.map(shapeOf),live=o.live,g2=[o.w,o.h,o.k,o.gx,o.gy].join();
      let sum=0;for(const q of qs)sum+=q.len;const a=(o.start??0)/100*sum,b=(o.end??100)/100*sum;
      let full=0,l=0;if(a<=0)while(full<ss.length&&l+qs[full].len<=b+1e-3)l+=qs[full++].len; // the whole strokes from the first on stay on `base`
      if(geo!==g2||done.length>full||done.some((id,i)=>id!==ss[i].id)){fit(base,o.w,o.h);geo=g2;done=[]}
      const g=base.getContext('2d');for(let i=done.length;i<full;i++){lay(g,ss[i],qs[i],o,-1,1e9,tmp);done.push(ss[i].id)}
      if(full===ss.length&&!live)return base;
      const u=fit(out,o.w,o.h);if(full)u.drawImage(base,0,0);
      for(let i=full;i<ss.length&&b>a;i++){if(l<b&&l+qs[i].len>a)lay(u,ss[i],qs[i],o,a-l,b-l,tmp);l+=qs[i].len}
      if(live){if(live.geo!==g2){live.geo=g2;live.n=0;live.cv??=canvas();fit(live.cv,o.w,o.h)} // two pics of the same size share it
        ink(live.cv.getContext('2d'),live.s,live.w.d,o.k,o.gx,o.gy,-1,1e9,live.n);live.n=live.w.d.length;
        u.save();u.globalAlpha=live.s.op;u.globalCompositeOperation=mode(live.s,o);u.drawImage(live.cv,0,0);u.restore()}
      return out}}}
  const known=ids=>ids.map(id=>all.get(id)).filter(Boolean);
  return {add,load,tidy,pic,walker,box,get:id=>all.get(id),get rev(){return rev},
    bounds:ids=>known(ids).filter(s=>!s.erase).reduce((o,s)=>{const b=shapeOf(s).box;return [Math.min(o[0],b[0]),Math.min(o[1],b[1]),Math.max(o[2],b[2]),Math.max(o[3],b[3])]},[1e9,1e9,-1e9,-1e9]),
    hit:(ids,x,y,near=0)=>known(ids).some(s=>{if(s.erase)return false;const q=shapeOf(s),b=q.box;if(x<b[0]-near||x>b[2]+near||y<b[1]-near||y>b[3]+near)return false;
      for(let i=0;i<q.d.length;i+=4)if(Math.hypot(q.d[i]-x,q.d[i+1]-y)<=q.d[i+2]+near)return true;return false})}})();
