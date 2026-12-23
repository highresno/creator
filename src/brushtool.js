// ---------- Paint 3/4: BRUSH (B) and ERASER (E) in the viewer (Magnus 2026-12-23) ----------
// Both are entries in ViewTools (tools.js). Keys only while one of them is the tool, as in Imagine: Shift = straight line (a Shift
// click goes on from the last stroke), Alt+click = pick a colour, Alt+right-drag = size, Ctrl+right-drag = hardness, right-click =
// the settings. Pen pressure = size. Sizes are comp px; a stroke stores them in its layer's px, so it looks the same on a scaled layer.
// The pointer is the shared one; the brush only adds a ring in its size around the tip.
const PD_KEY='create.proto.brush';
const pdSet=(()=>{const d={size:24,hard:100,op:100,flow:100,smooth:20};let s={};try{s=JSON.parse(localStorage.getItem(PD_KEY)||'{}')}catch(e){}
  return {color:s.color||'#FFFFFF',brush:{...d,...s.brush},eraser:{...d,size:60,...s.eraser}}})(); // tokens-ok: content colour
const pdKeep=()=>{try{localStorage.setItem(PD_KEY,JSON.stringify(pdSet))}catch(e){}};
const pdErase=()=>ViewTools.cur==='eraser',pdNow=()=>pdErase()?pdSet.eraser:pdSet.brush;

// ---------- the ring ----------
const pdRing=el('div','pdring');pdRing.hidden=true;pdRing.append(el('i'),el('b'));$('viewerHost').append(pdRing);
let pdRingAt=null; // {x,y} on the page
function pdRingDraw(){pdRing.hidden=!pdRingAt||pdPicking;if(pdRing.hidden)return;const r=$('viewerHost').getBoundingClientRect(),d=Math.max(3,pdNow().size*shown(performance.now()).zoom/dpr);
  pdRing.style.width=pdRing.style.height=d+'px';pdRing.style.transform=`translate(${pdRingAt.x-r.left-d/2}px,${pdRingAt.y-r.top-d/2}px)`}
const pdRingTo=ev=>{pdRingAt=ev?{x:ev.clientX,y:ev.clientY}:null;pdRingDraw()};

// ---------- a colour from the picture ----------
let pdPicking=null; // [screen x, y]; read in the paint, before anything is drawn over the picture
function pdPickRead(){if(!pdPicking)return;const [x,y]=pdPicking,p=new Uint8Array(4);gl.readPixels(clamp(Math.round(x),0,W-1),clamp(H-1-Math.round(y),0,H-1),1,1,gl.RGBA,gl.UNSIGNED_BYTE,p);
  pdSet.color='#'+[...p.slice(0,3)].map(v=>v.toString(16).padStart(2,'0')).join('').toUpperCase();pdPopLive.forEach(f=>f())}
function pdPick(p){const was=pdSet.color,go=p=>{pdPicking=[p.sx,p.sy];dirty=true};go(p);pdRingDraw();
  const end=()=>requestAnimationFrame(()=>requestAnimationFrame(()=>{pdPicking=null;pdKeep();pdRingDraw()}));
  return {move:(ev,p)=>go(p),up:end,cancel(){pdPicking=null;pdSet.color=was;pdPopLive.forEach(f=>f());pdRingDraw()}}}

// ---------- painting ----------
// where the next stroke goes: {M, src} a brush source in the active mask, {empty} = the picked Mask effect has no mask yet (maskui.js), {L} a paint layer, {over} = a new layer right above this one, {} = a new layer on top, {no} = why not
function pdTarget(){const mk=mskReady&&mskPaintAt();if(mk)return mk;
  const L=sel&&sel!==comp&&layers.includes(sel)?sel:null;
  if(pdIs(L)){if(tlLocked(L))return {no:'Track is locked'};if(!inTime(L))return {no:T>=L.in&&T<L.out?'Layer is hidden':'Playhead is outside the paint layer'};return {L}}
  if(pdErase())return {no:'No paint layer selected'};
  return L&&inTime(L)&&!L.audioOnly?{over:L}:{}}
let pdLast=null; // where the last stroke ended, in comp px, for Shift+click
function pdDown(ev,p){if(ev.altKey)return pdPick(p);
  play(false);const to=pdTarget();if(to.no){toast(to.no);return null}
  const L=to.L||null,mk=to.M&&mskPaintIn(to,p),b=pdNow(),k=mk?mk.k:L?1/pdScale(L):1,at=p=>mk?mk.at(p.x,p.y):L?worldToLocal(L,p.x,p.y):[p.x,p.y],pen=e=>e.pointerType==='pen'?clamp(e.pressure||.05,.05,1):1;
  const s={erase:mk?mk.erase:pdErase(),size:b.size*k,hard:b.hard/100,op:b.op/100,flow:b.flow/100,color:pdSet.color};
  const pts=[],w=()=>Strokes.walker(s),live=pdLive={L,M:to.M,src:mk&&mk.src,s,w:w(),where:L?pdWhere(L,s.erase):{id:null,ids:[]}},ease=1-b.smooth/100*.93;
  const put=(x,y,q)=>{pts.push(x,y,q);live.w.to(x,y,q)},line=ev.shiftKey,first=line&&pdLast&&pdLast.comp===COMPS[compCur]?pdLast:null;let from=p,end=p,q0=pen(ev),x,y,q,moved=false;
  // a straight line is drawn again from its start for every move
  const straight=(a,z,pr)=>{pts.length=0;live.w=w();live.geo='';for(const c of [a,z]){const [u,v]=at(c);put(u,v,pr)}live.w.end();dirty=true};
  if(first)straight(first,p,q0);else{[x,y]=at(p);q=q0;put(x,y,q);dirty=true}
  const near=pw=>{const r=cv.getBoundingClientRect();return e=>{const [cx,cy]=worldAt((e.clientX-r.left)*dpr,(e.clientY-r.top)*dpr);return {x:cx,y:cy}}};
  return {move(e,p){pdRingTo(e);
      if(line){if(!moved&&Math.hypot(p.sx-from.sx,p.sy-from.sy)<3*dpr)return;moved=true;end=p;straight(from,p,pen(e));return}
      const f=near(),list=e.getCoalescedEvents?.()||[];for(const c of list.length?list:[e]){const [tx,ty]=at(f(c)),pr=pen(c);if(Math.hypot(tx-x,ty-y)<.05*k)continue;x+=(tx-x)*ease;y+=(ty-y)*ease;q+=(pr-q)*Math.max(.35,ease);put(x,y,q)}
      end=p;dirty=true},
    up(e,p){pdLive=null;if(!line){const [tx,ty]=at(end);if(pts.length>3&&Math.hypot(tx-x,ty-y)>.05*k)put(tx,ty,q)} // smoothing lags behind: the end is where you let go
      const last=line?(moved?end:from):end;pdLast={x:last.x,y:last.y,comp:COMPS[compCur]};s.pts=pts;if(mk)mskPaintDone(to.M,mk.src,s);else if(to.empty)mskPaintNew(to.empty,s);else pdCommit(L,to.over,s);pdLast.comp=COMPS[compCur]},
    cancel(){pdLive=null;dirty=true}}}
// one stroke = one undo step, with the layer or the drawing it may have started
function pdCommit(L,over,s){const label=s.erase?'erase':'brush stroke',add=L=>{const w=pdWhere(L,s.erase);s.pts=Float32Array.from(s.pts);Strokes.add(s);pdPlace(L,w,[...w.ids,s.id])};
  if(L){pdStep(L,label,()=>add(L));return}
  AppHistory.group(label,()=>lyMake('Paint',L=>{L.effects=[newInstance('paint')];if(over){L.in=over.in;L.out=over.out;if(c3On(over)){c3Set(L,true);L.parent=over.uid;L.px=L.ax;L.py=L.ay}else if(over.kind!=='Adjustment')lySetParent(L,over.uid)} // on a 3D layer the paint lies in its plane
    const k=1/pdScale(L);for(let i=0;i<s.pts.length;i+=3)[s.pts[i],s.pts[i+1]]=worldToLocal(L,s.pts[i],s.pts[i+1]);s.size*=k;add(L)},{over:over||null,span:over?[over.in,over.out]:null}))}

// ---------- size and hardness by dragging: the ring stays where the drag began ----------
function pdDrag(ev,what){const b=pdNow(),was=b[what],x0=ev.clientX,out=pdRing.lastChild,z=shown(performance.now()).zoom/dpr;pdRingTo(ev);
  const show=()=>{out.textContent=Math.round(b[what])+(what==='size'?' px':' %');pdRing.classList.add('num');pdRing.firstChild.style.inset=what==='hard'?(50-b.hard/2)+'%':'';pdRing.classList.toggle('hard',what==='hard');pdRingDraw();pdPopLive.forEach(f=>f())};show();
  const end=e=>{pdRing.classList.remove('num','hard');pdKeep();pdRingTo(e||null)};
  return {move(e){const d=e.clientX-x0;b[what]=what==='size'?clamp(Math.round((was+d*2/z)*10)/10,1,2000):clamp(Math.round(was+d*100/385),0,100);show()},up:end,cancel(){b[what]=was;end()}}}

// ---------- the settings: a small popover at the pointer ----------
const PD_ROWS=[['size','Size',txaNum('size','px',24,{min:1,hardMax:2000,decimals:0,step:1})],['hard','Hardness',txaNum('hard','%',100,TXA_PCT)],['op','Opacity',txaNum('op','%',100,TXA_PCT)],['flow','Flow',txaNum('flow','%',100,TXA_PCT)],['smooth','Smoothing',txaNum('smooth','%',20,TXA_PCT)]];
let pdPop=null,pdPopLive=[];
function pdPopClose(){if(!pdPop)return;pdPop.remove();pdPop=null;pdPopLive=[];removeEventListener('pointerdown',pdPopOut,true);removeEventListener('keydown',pdPopKey,true)}
const pdPopOut=e=>{if(pdPop.contains(e.target)||e.target.closest&&e.target.closest('#cpPop'))return;pdPopClose();if(e.target===cv&&e.button===0){e.stopPropagation();e.preventDefault()}};
const pdPopKey=e=>{if(e.key==='Escape'&&!e.target.closest?.('#cpPop,input')){e.preventDefault();e.stopPropagation();pdPopClose()}};
function pdPopOpen(x,y){pdPopClose();closeMenu();const b=pdNow(),box=pdPop=el('div','menu c-menu pdpop');box.setAttribute('role','dialog');box.setAttribute('aria-label',pdErase()?'Eraser':'Brush');
  const row=(label,p,get,set,def)=>{const ctx={p,label,get,base:()=>def,begin(){},set(v){set(v);pdRingDraw();up()},commit:pdKeep,change(v){ctx.set(v);pdKeep()},reset:()=>ctx.change(def)};
    const c=CONTROLS[p.type](ctx),r=el('div','prow'),l=el('span','plabel');l.innerHTML='<span></span>';l.firstChild.textContent=label;r.append(l,c.el);const up=()=>c.update();up();pdPopLive.push(up);
    r.addEventListener('pointerenter',()=>{hoverReset=ctx.reset});r.addEventListener('pointerleave',()=>{hoverReset=null});box.append(r)};
  if(!pdErase())row('Colour',{id:'fill',type:'color'},()=>pdSet.color,v=>{pdSet.color=v[0]==='#'?v:'#'+v},'#FFFFFF'); // tokens-ok: content colour
  for(const [id,label,p] of PD_ROWS)row(label,p,()=>b[id],v=>{b[id]=v},p.default);
  document.body.append(box);const r=box.getBoundingClientRect();box.style.left=clamp(x,8,innerWidth-r.width-8)+'px';box.style.top=clamp(y,8,innerHeight-r.height-8)+'px';
  addEventListener('pointerdown',pdPopOut,true);addEventListener('keydown',pdPopKey,true)}

// ---------- the two tools ----------
const pdTool={group:'paint',quiet:true,down:pdDown,hover:pdRingTo,leave:()=>pdRingTo(null),
  right:ev=>ev.altKey&&!ev.ctrlKey?pdDrag(ev,'size'):ev.ctrlKey&&!ev.altKey?pdDrag(ev,'hard'):null,menu:ev=>pdPopOpen(ev.clientX,ev.clientY),
  on(){if(document.elementFromPoint(...lastPtr)===cv)pdRingTo({clientX:lastPtr[0],clientY:lastPtr[1]})},off(){pdPopClose();pdRingTo(null)},overlay:pdRingDraw};
ViewTools.add({...pdTool,id:'brush',label:'Brush',icon:cmdIcon('paint.brush'),key:'B',cmd:'paint.brush',name:'Brush',aliases:['paint','draw','pen','pencil','stroke','colour'],does:'Brush'});
ViewTools.add({...pdTool,id:'eraser',label:'Eraser',icon:cmdIcon('paint.eraser'),key:'E',cmd:'paint.eraser',name:'Eraser',aliases:['paint','erase','rubber','remove','clear'],does:'Eraser'});
