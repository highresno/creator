// ---------- New layer types, parenting and copy drivers (Magnus 2026-12-21, grill "Planlegg nye lagtyper fra timeline") ----------
// Layer types: Adjustment (its effects act on everything below it), Empty (an invisible null, a small cross in the viewer,
// never rendered) and Solid (one colour, comp size). Added only from search or right-click on empty timeline, right above
// the selected layer (none = top), spanning Start..End. No keys.
// Parenting: L.parent = uid of another layer in the comp. A child inherits Transform only (position, scale, rotation,
// anchor): its own transform lives in the parent's layer space. Setting a parent keeps the child where it is (AE).
// Copy drivers: L.drv = {key: {u: master layer uid, k: master key}}. Pure 1:1 copy of the DISPLAYED value, any number
// value in the same comp. The driven field is purple (--driver) and locked; the master gets a small dot.

var lyReady=false; // the paint loop and panelRefresh may run before this script part has run

// ---------- parenting: matrices ----------
// a 2D affine [a,b,c,d,e,f]: x' = a x + c y + e, y' = b x + d y + f
const LY_I=[1,0,0,1,0,0];
const lyMul=(m,n)=>[m[0]*n[0]+m[2]*n[1],m[1]*n[0]+m[3]*n[1],m[0]*n[2]+m[2]*n[3],m[1]*n[2]+m[3]*n[3],m[0]*n[4]+m[2]*n[5]+m[4],m[1]*n[4]+m[3]*n[5]+m[5]];
const lyInv=m=>{const d=m[0]*m[3]-m[1]*m[2]||1e-12;return [m[3]/d,-m[1]/d,-m[2]/d,m[0]/d,(m[2]*m[5]-m[3]*m[4])/d,(m[1]*m[4]-m[0]*m[5])/d]};
const lyApply=(m,x,y)=>[m[0]*x+m[2]*y+m[4],m[1]*x+m[3]*y+m[5]];
// layer px (u,v) -> its parent's space (the comp when it has no parent)
function lyLocal(L){const c=Math.cos(L.rot*D2R),s=Math.sin(L.rot*D2R),a=c*L.sx,b=s*L.sx,cc=-s*L.sy,d=c*L.sy;return [a,b,cc,d,L.px-(a*L.ax+cc*L.ay),L.py-(b*L.ax+d*L.ay)]}
function lyByUid(u){return !u?null:String(u).startsWith('ng:')?ngById(u.slice(3))?ngKeyHolder(u.slice(3)):null:layers.find(o=>o.uid===u)||null} // ng: a graph, for values inside it (nodedrive.js)
// the parent chain's matrix: the parent's layer px -> comp px (identity without a parent)
function lyPM(L,depth=0){if(L&&L._pm)return L._pm();/* handles on a shape (vectortool.js) */const P=L&&L.parent&&depth<32?lyByUid(L.parent):null;if(!P||P===L)return LY_I;return lyMul(lyPM(P,depth+1),lyLocal(P))}
const lyToWorld=(L,x,y)=>L&&L.parent?lyApply(lyPM(L),x,y):[x,y];   // parent space -> comp
const lyFromWorld=(L,x,y)=>L&&L.parent?lyApply(lyInv(lyPM(L)),x,y):[x,y]; // comp -> parent space
function lyDelta(L,d){if(!L||!L.parent)return d;const m=lyInv(lyPM(L));return [m[0]*d[0]+m[2]*d[1],m[1]*d[0]+m[3]*d[1]]} // a comp-space move in the parent's space
function lyChildren(L){return layers.filter(o=>o.parent===L.uid)}
function lyDescends(o,L){for(let p=o,i=0;p&&i<32;i++){if(p===L)return true;p=lyByUid(p.parent)}return false} // o is L or below it
// set the parent and keep the layer where it is on screen (AE): the old world matrix in the new parent's space
function lySetParent(L,uid){if(L.d3&&c3On(L))return c3SetParent(L,uid);
  const W0=lyMul(lyPM(L),lyLocal(L));L.parent=uid||null;if(!L.parent)delete L.parent;
  const M=lyMul(lyInv(lyPM(L)),W0),sx=Math.hypot(M[0],M[1])||1e-6,sy=(M[0]*M[3]-M[1]*M[2])/sx;
  let r=Math.atan2(M[1],M[0])/D2R;r+=Math.round((L.rot-r)/360)*360; // closest to the old value: no 360° jump
  const [px,py]=lyApply(M,L.ax,L.ay);
  L.px=Math.round(px*10)/10;L.py=Math.round(py*10)/10;L.rot=Math.round(r*10)/10;L.sx=Math.round(sx*1000)/1000;L.sy=Math.round(sy*1000)/1000}
const lyParState=L=>({parent:L.parent||null,px:L.px,py:L.py,rot:L.rot,sx:L.sx,sy:L.sy,...(L.d3&&{pz:L.pz,rx:L.rx,ry:L.ry,sz:L.sz})});
function lyParentTo(list,uid){const ok=list.filter(L=>!(uid&&lyDescends(lyByUid(uid),L))); // never under itself or its own child
  const mods=[];for(const L of ok){if((L.parent||null)===(uid||null))continue;const from=lyParState(L);lySetParent(L,uid);if(!L.parent)L.parent=null;mods.push({L,from,to:lyParState(L)})}
  if(!mods.length)return;pushMulti(mods,uid?'parent':'clear parent');afterLayerEdit()}

// ---------- new layers ----------
const LY_KINDS={Adjustment:{id:'adjustment',name:'Adjustment'},Empty:{id:'empty',name:'Empty'},Solid:{id:'solid',name:'Solid'},Camera:{id:'camera',name:'Camera'}};
const LY_SOLID_KEY='create.proto.solidcolor';
const lySolidLast=()=>{try{return localStorage.getItem(LY_SOLID_KEY)||'#ffffff'}catch(e){return '#ffffff'}}; // tokens-ok: content colour, first solid is white (Magnus)
function lyCanvas(w,h,fill){const c=document.createElement('canvas');c.width=Math.max(1,w);c.height=Math.max(1,h);if(fill){const x=c.getContext('2d');x.fillStyle=fill;x.fillRect(0,0,c.width,c.height)}return c}
function lySolidPaint(L){upload(L,lyCanvas(L.w,L.h,L.solid));L.solidUp=L.solid;L.fxKey='';dirty=true}
// the picture of a new or restored layer of one of these kinds
function lySource(L){if(L.kind==='Solid')lySolidPaint(L);else upload(L,lyCanvas(1,1,null))}
function lyName(kind){let n=1;const base=LY_KINDS[kind].name;while(layers.some(o=>o.name===base+' '+n))n++;return base+' '+n}
// a copy: a name the app gave (Solid 1) takes the lowest free number, a name you wrote stays (Magnus 2026-12-23). Call it before the copy is in layers
function lyCopyName(L,N){N.name=L.name;if(!LY_KINDS[L.kind]||L.kind==='Text')return; // a text layer is named by its text
  delete N.name0; // reset gives the copy a number of its own
  if(!L.nameOwn&&new RegExp('^'+LY_KINDS[L.kind].name+' \\d+$').test(L.name))N.name=lyName(L.kind)}
// one undo step, with the comp it may have to make first
function lyNew(kind,init){AppHistory.group('new '+LY_KINDS[kind].name.toLowerCase(),()=>lyMake(kind,init))}
// room on track tr from a to b: whatever is there and above moves up one track, with the tracks' own settings
function tlLift(tr,a,b){if(trackFree(tr,a,b,null))return;for(const o of layers)if(o.track>=tr)o.track++;
  const keys=Object.keys(tlTrk).map(Number).filter(k=>k>=tr).sort((x,y)=>y-x);for(const k of keys){tlTrk[k+1]=tlTrk[k];delete tlTrk[k]}}
// o.over = the layer it goes right above (null = on top), o.span = [in, out]: the room it takes on that track (brushtool.js)
function lyMake(kind,init,o={}){ // init(L): the rest of a new layer (text.js), inside the same undo step
  if(typeof compEnsure==='function')compEnsure({w:comp.w,h:comp.h,video:null}); // no comp yet: one with the default size
  const tracksBefore=JSON.stringify(tlTrk);
  const before=[...layers],sb=[...selSet],mods=[],[a,b]=o.span||[comp.rs||0,comp.re!=null?comp.re+1:comp.dur];
  const s=o.over!==undefined?o.over:kind!=='Camera'&&sel&&sel!==comp&&layers.includes(sel)?sel:null;let tr; // a camera always on top: the topmost one is the view
  if(s){tr=s.track+1;const up=layers.filter(o=>o.track>=tr).map(o=>({L:o,from:stateOf(o)})); // right above the selected layer
    tlLift(tr,a,b);for(const m of up)mods.push({...m,to:stateOf(m.L)})}
  else tr=usedMax(); // nothing selected: on top
  const small=kind==='Empty'||kind==='Camera',w=small?100:comp.w,h=small?100:comp.h;
  const L=addLayer(lyName(kind),lyCanvas(1,1,null),w,h,(comp.w-w)/2,(comp.h-h)/2);
  L.kind=kind;L.track=tr;L.in=a;L.out=b;L.srcRef={ly:LY_KINDS[kind].id};L.colorAuto=true;
  if(kind==='Solid')L.solid=lySolidLast();
  lySource(L);if(init)init(L);tlSort();selList([L]);pushStruct(before,sb,mods,'new '+LY_KINDS[kind].name.toLowerCase(),tracksBefore);afterLayerEdit()}
// Solid colour: one row in the Layer block, the one colour picker (Magnus); clicking the thumbnail in the Properties head opens it too
// Several selected: all of them get the colour (Magnus 2026-12-23), one on a locked track only when it is the one you picked
// lyInk: the colour of a layer that is made of one. Solid: its own. Vector: the picked shapes' fill, else the top fill and every shape
// that shares it; a layer of lines only: the line's colour the same way. null = no colour of its own (a gradient, a picture)
function lyInk(L){if(!L)return null;
  if(L.kind==='Solid')return {hex:L.solid,set:hex=>{L.solid=hex;lySolidPaint(L)},state:()=>({solid:L.solid}),keep:hex=>{try{localStorage.setItem(LY_SOLID_KEY,hex)}catch(e){}}};
  if(L.kind!=='Vector')return null;const es=vcShapes(L).filter(e=>e.enabled&&vcTone(e.values)),mine=es.filter(e=>vcPicked(L).includes(e.uid));
  for(const from of mine.length?[mine]:[es])for(const [how,k] of [['sh_fill','sh_color'],['sh_stroke','sh_scolor']]){const on=from.filter(e=>e.values[how]==='color'),top=on.at(-1);if(!top)continue;const hex=top.values[k];
    const all=mine.length?on:on.filter(e=>e.values[k].toLowerCase()===hex.toLowerCase());return {hex,set:c=>{for(const e of all)e.values[k]=c;dirty=true},state:()=>stateOf(L),keep:c=>vcKeep(k,c)}}
  return null}
function lyPickSolid(L,anchor,show,closed){if(!window.CreatePicker||!lyInk(L))return closed&&closed();
  const was=(selSet.has(L)?[...selSet]:[L]).filter(o=>o===L||!tlLocked(o)).map(o=>({L:o,ink:lyInk(o)})).filter(m=>m.ink).map(m=>({...m,from:m.ink.state(),old:m.ink.hex})),own=was.find(m=>m.L===L);
  const thumb=o=>{const t=tracks.querySelector(`.tl-bar[data-uid="${o.uid}"] .tl-th`);if(t)tlThumb(t,o);if(sel===o){drawThumb(o);document.querySelector('#props .lysw')?.style.setProperty('--sw',o.solid)}};
  const set=(m,hex)=>{m.ink.set(hex);if(m.L.kind==='Solid')thumb(m.L);else if(sel===m.L)panelRefresh()}; // a Vector layer draws its thumbnail itself (vector.js)
  let moved=false,now=own.old;const paint=hex=>{if(!moved&&hex.toLowerCase()===own.old.toLowerCase())return; /* the picker only opened */moved=true;now=hex;for(const m of was)set(m,hex);show&&show(hex)};
  CreatePicker.open({anchor,hex:own.old,title:L.kind==='Solid'?'Solid colour':'Fill colour',onChange:paint,
    onClose:ok=>{closed&&closed();
      if(!ok||!moved){for(const m of was)set(m,m.old);show&&show(own.old);return}
      own.ink.keep(now);pushMulti(was.map(m=>({L:m.L,from:m.from,to:m.L.kind==='Solid'?m.ink.state():autoKey(m.L,m.from,m.ink.state())})),L.kind==='Solid'?'solid colour':'fill colour');panelBuild();if(typeof tlRender==='function')tlRender(true)}})}
document.addEventListener('click',e=>{const t=e.target.closest&&e.target.closest('.thumb');if(!t||!t.closest('#props')||!lyInk(sel))return;e.stopPropagation();lyPickSolid(sel,t)});
// double-click the thumbnail of a Solid or Vector layer in the timeline (Magnus 2026-12-23). The first click picks only that clip, so the selection it had is put back
var lyTap={uid:null,t:0,sel:[]};
function lyThumbTap(L,was){const now=performance.now(),two=L&&lyInk(L)&&lyTap.uid===L.uid&&now-lyTap.t<400,list=two&&lyTap.sel.includes(L)?lyTap.sel.filter(o=>layers.includes(o)):[];
  lyTap={uid:two||!L?null:L.uid,t:now,sel:was};if(!two)return false;
  if(list.length>1){selList(list);sel=L;tlRender(true)}
  const th=tracks.querySelector(`.tl-bar[data-uid="${L.uid}"] .tl-th`);if(!th)return false;
  const r=th.getBoundingClientRect(),a=el('div','tl-pickat');a.style.cssText=`left:${r.left}px;top:${r.top}px;width:${r.width}px;height:${r.height}px`;document.body.append(a); // the clip is drawn again while the picker is open
  lyPickSolid(L,a,null,()=>a.remove());return true}

function lySolidRow(L){const row=el('div','prow lysolid'),lab=el('span','plabel');lab.innerHTML='<span class="dot" aria-hidden="true"></span><span>Colour</span>';
  const b=el('button','lysw');b.setAttribute('aria-label','Solid colour');b.dataset.tip='Colour';b.style.setProperty('--sw',L.solid);
  b.addEventListener('click',()=>lyPickSolid(L,b,hex=>b.style.setProperty('--sw',hex)));
  const w=el('div','pbool');w.append(b);row.append(lab,w);return row}

// ---------- Adjustment layers: everything drawn so far goes through the layer's effects ----------
// The effects see the comp's frame as one layer (their Edges, Crop, Gradient ... count from it, at any zoom), and the result
// shows only inside the adjustment layer's own shape: its transform and its parents. The edge is sharp, unless a blur has Clip to
// layer off: then the shape itself is blurred the same way (Magnus 2026-12-23).
const LY_SHAPE='uniform vec4 u_m;uniform vec2 u_o,u_size;float shape(vec2 s,float px){vec2 d=s-u_o,l=vec2(dot(u_m.xy,d),dot(u_m.zw,d)),e=min(l,u_size-l)/vec2(length(u_m.xy),length(u_m.zw))*px;return clamp(min(e.x,e.y)+.5,0.,1.);}'; // s = screen px, px = pixels here per screen px
FX_FS.ly_cover=LY_SHAPE+'uniform vec4 u_v;void main(){o=vec4(shape(u_v.xy+gl_FragCoord.xy*u_v.z,1./u_v.z));}'; // the shape over the comp's frame
FX_FS.ly_adjust=LY_SHAPE+`uniform sampler2D u_a,u_t,u_cov;uniform int u_soft;uniform vec2 u_frame;uniform vec4 u_view,u_fx;uniform vec2 u_comp;uniform float u_h,u_op;uniform int u_own,u_hasm;uniform sampler2D u_msk;
  void main(){ivec2 i=ivec2(gl_FragCoord.xy);vec2 s=gl_FragCoord.xy;if(u_h>0.)s.y=u_h-s.y; // screen px from the top
    vec2 p=(s-u_view.xy)/u_view.z; // comp px
    bool inComp=all(greaterThanEqual(p,vec2(0.)))&&all(lessThan(p,u_comp));
    vec4 fx=texture(u_t,(p+u_fx.xy)/u_fx.zw);float k=u_op;if(u_hasm==1)k*=texture(u_msk,(p+u_fx.xy)/u_fx.zw).r; // its Mask effects (mask.js)
    if(u_own==1)fx=texelFetch(u_t,i,0);
    o=mix(texelFetch(u_a,i,0),fx,inComp?(u_soft==1?texture(u_cov,p/u_frame).a:shape(s,1.))*k:0.);}`; // takes the place of what was below, see-through parts too
let lyScr=null,lyAhead=null,lyAdjVer=0;const lyAdjOwn=new WeakMap(); // lyScr = the stand-in that is the comp's frame; lyAdjOwn = one per layer
const lyAdjusts=L=>L.kind==='Adjustment'&&L.op>0&&inTime(L)&&(L.preview||L.effects).some(e=>e.enabled&&RENDERERS[e.effect]);
const lyInView=(c,ox,oy)=>ox>=0&&oy>=0&&ox+comp.w*c.zoom<=W&&oy+comp.h*c.zoom<=H;
function lyCopy(key,x,y,w,h,flip){const d=target(key+(ncFB?'_nc':''),w,h);gl.bindFramebuffer(gl.READ_FRAMEBUFFER,SCENE.fb);gl.bindFramebuffer(gl.DRAW_FRAMEBUFFER,d.fb);
  gl.blitFramebuffer(x,y,x+w,y+h,0,flip?h:0,w,flip?0:h,gl.COLOR_BUFFER_BIT,gl.NEAREST);gl.bindFramebuffer(gl.FRAMEBUFFER,SCENE.fb);return d}
// the effects on what SCENE holds now; the whole comp must be in it
function lyAdjustFx(L,P,c,ox,oy){const z=c.zoom,w=Math.max(1,Math.floor(comp.w*z+1e-6)),h=Math.max(1,Math.floor(comp.h*z+1e-6)), // whole pixels only, or Edges would pull in a half see-through one
    b=lyCopy('below',ox,ncFB?oy:H-oy-h,w,h,!ncFB);
  Object.assign(P,{tex:b.tex,w:w/z,h:h/z,pw:w,ph:h,effects:L.effects,preview:L.preview,fxRest:L.fxRest,srcVer:++lyAdjVer});runEffects(P,z);L.fxRest=P.fxRest;return P}
const lyStandIn=()=>({uid:'adj',effects:[],linTex:true,ax:0,ay:0,px:0,py:0,sx:1,sy:1,rot:0});
// zoomed in, SCENE holds a part of the comp only: the layers up to the last Adjustment are first drawn once more, as a whole
// comp (never sharper than its own pixels), and each Adjustment layer keeps its result for the real drawing
var lyCut=0; // > 0: only the first lyCut layers are drawn (c3Stack); the list itself stays whole, for the cameras and parents above
function lyAdjustAhead(c,ox,oy){lyAhead=null;if(c3FreeNow())return;const n=layers.findLastIndex(lyAdjusts);if(n<0||lyInView(c,ox,oy)||!fxInit())return;
  const was={W,H,ncFB,ncFlip,SCENE},z=Math.min(1,c.zoom,FX_MAX/Math.max(comp.w,comp.h)),got=new Map();
  try{W=Math.max(1,Math.floor(comp.w*z+1e-6));H=Math.max(1,Math.floor(comp.h*z+1e-6));SCENE=target('adj_comp',W,H);ncFB=SCENE.fb;ncFlip=-1;lyAhead=got;lyCut=n+1;
    gl.bindFramebuffer(gl.FRAMEBUFFER,SCENE.fb);gl.viewport(0,0,W,H);gl.clearColor(0,0,0,0);gl.clear(gl.COLOR_BUFFER_BIT);drawStack({...c,zoom:z},0,0)}
  finally{lyCut=0;({W,H,ncFB,ncFlip,SCENE}=was);gl.bindFramebuffer(gl.FRAMEBUFFER,SCENE.fb);gl.viewport(0,0,W,H)}}
// the layer's shape over the comp's frame, softened by each blur that has Clip to layer off (the very same blur, on the shape). Extend, so
// a layer that covers the comp stays whole at the comp's edge. null = no such blur, the edge is sharp. m, o = the shape in screen px
function lyCover(L,P,m,o,ox,oy,z){const soft=(L.preview||L.effects).filter(e=>e.enabled&&e.values.clip===false&&e.values.blur_alpha!==false&&fxHasClip(e.effect)&&kmFxOn(L,e));if(!soft.length)return null;
  const w=P.pw,h=P.ph,res=w/P.w,was=[FXR.rect,FXR.host],first=target('ly_cov',w,h);let t=first;pass('ly_cover',t,{u_m:m,u_o:o,u_size:[L.w,L.h],u_v:[ox,oy,z/res,0]});
  FXR.rect=[0,0,1,1];FXR.host=P;
  try{for(const e of soft)t=RENDERERS[e.effect](t,{effect:e.effect,values:{...e.values,edges:'extend',blend:'normal',amount:e.values.amount>0?100:0,highlights:0}},w,h,t===RT.ly_cov0?'ly_cov1':'ly_cov0',res)}
  finally{[FXR.rect,FXR.host]=was}
  return t===first?null:t}
function lyAdjust(L,c,ox,oy){
  if(!lyAdjusts(L)||!fxInit())return;
  const z=c.zoom,at=(u,v)=>{const w=localToWorld(L,u,v);return [ox+w[0]*z,oy+w[1]*z]},o=at(0,0),u=at(1,0),v=at(0,1),ux=u[0]-o[0],uy=u[1]-o[1],vx=v[0]-o[0],vy=v[1]-o[1],D=ux*vy-uy*vx;
  let P=lyAhead&&lyAhead.get(L);
  if(!P){if(lyAhead){P=lyAdjOwn.get(L);if(!P)lyAdjOwn.set(L,P=lyStandIn());lyAhead.set(L,P)}else P=lyScr||(lyScr=lyStandIn());lyAdjustFx(L,P,c,ox,oy)}
  const lp=()=>{gl.bindFramebuffer(gl.FRAMEBUFFER,SCENE.fb);gl.viewport(0,0,W,H);gl.useProgram(LP.p);gl.bindBuffer(gl.ARRAY_BUFFER,unitQuad);gl.enableVertexAttribArray(LP.a);gl.vertexAttribPointer(LP.a,2,gl.FLOAT,false,0,0);
    gl.enable(gl.BLEND);gl.activeTexture(gl.TEXTURE0)};
  if(!P.fxOut||Math.abs(D)<1e-9){lp();return}
  const a=lyCopy('adj_a',0,0,W,H),own=!!L.blend&&L.blend!=='normal',fw=P.w+2*P.fxGrow[0],fh=P.h+2*P.fxGrow[1];let t=P.fxOut;
  if(own){lp();gl.bindTexture(gl.TEXTURE_2D,t.tex);gl.uniform2f(LP.u.tscale,t.w/fw,t.h/fh);gl.uniform2f(LP.u.grow,...P.fxGrow);cpLayer(P,true);gl.uniform1f(LP.u.op,1); // the result over what is below, in the layer's blend mode
    gl.uniform2f(LP.u.size,P.w,P.h);gl.uniform2f(LP.u.pos,0,0);gl.uniform2f(LP.u.anc,0,0);gl.uniform2f(LP.u.scl,1,1);gl.uniform2f(LP.u.rot,1,0);
    gl.uniform2f(LP.u.pad,0,0);gl.uniform1f(LP.u.ezoom,0);gl.uniform1f(LP.u.grid,0);gl.uniform3f(LP.u.pm0,1,0,0);gl.uniform3f(LP.u.pm1,0,1,0);
    layerQuad(L.blend);t=lyCopy('adj_t',0,0,W,H)}
  gl.disable(gl.BLEND);fxTriBind();const mk=mskAdjust(L,P),m=[vy/D,-vx/D,-uy/D,ux/D],cov=lyCover(L,P,m,o,ox,oy,z);
  pass('ly_adjust',SCENE,{u_a:a.tex,u_t:t.tex,u_m:m,u_o:o,u_soft:{i:cov?1:0},u_frame:[P.w,P.h],...(cov?{u_cov:cov.tex}:{}),u_size:[L.w,L.h],u_comp:[comp.w,comp.h],u_view:[ox,oy,z,0],u_fx:[...P.fxGrow,fw,fh],u_h:ncFB?0:H,u_op:L.op,u_own:{i:own?1:0},u_hasm:{i:mk?1:0},...(mk?{u_msk:mk.tex}:{})});
  lp()}
// per layer in the draw loop: the parent matrix (identity without a parent)
function lyUniforms(L){const m=lyReady?lyPM(L):[1,0,0,1,0,0];gl.uniform3f(LP.u.pm0,m[0],m[2],m[4]);gl.uniform3f(LP.u.pm1,m[1],m[3],m[5])}

// ---------- Empty: a small cross in its label colour, hidden with the overlays (N) ----------
const lyColCache={};
function lyCss(v){if(lyColCache[v])return lyColCache[v];const p=el('i');p.style.color=v;document.body.append(p);const c=getComputedStyle(p).color;p.remove();return lyColCache[v]=c}
function lyOverlay(c,ox,oy){if(!lyReady||clean)return;const k=Math.round(8*dpr),lw=Math.max(1,Math.round(dpr));
  for(const L of layers){if(L.kind!=='Empty'||!inTime(L)||c3NoBox(L)||c3On(L)&&c3Behind(L))continue;const [wx,wy]=c3Anc(L),x=Math.round(ox+wx*c.zoom)+.5,y=Math.round(oy+wy*c.zoom)+.5;
    oc.strokeStyle=lyCss(L.color?labelCss(L.color):'var(--accent)');oc.lineWidth=(selSet.has(L)?2:1)*lw;
    oc.beginPath();oc.moveTo(x-k,y);oc.lineTo(x+k,y);oc.moveTo(x,y-k);oc.lineTo(x,y+k);oc.stroke()}}

// ---------- Parent in Properties: a row in the head with a searchable dropdown + a pick-whip ----------
function lyParentRow(L){const ln=$('layerName').parentNode;
  const r=el('div','srcname lypar'),a=el('span'),b=el('span','v edit lypv'),w=el('button','lywhip');a.textContent='Parent';
  const P=lyByUid(L.parent);b.textContent=P?P.name:'None';b.dataset.tip='Parent';
  w.innerHTML=cmdIcon('layer.parent')||'';w.setAttribute('aria-label','Pick parent');w.dataset.tip='Drag onto a layer';
  b.addEventListener('click',e=>{e.stopPropagation();const rc=b.getBoundingClientRect();lyParentDrop([...selSet].length?[...selSet]:[L],rc.right-220,rc.bottom+4)});
  w.addEventListener('pointerdown',e=>{if(e.button!==0)return;e.preventDefault();e.stopPropagation();lyWhip(e,[...selSet].length?[...selSet]:[L])});
  r.append(a,b,w);const kids=[...ln.querySelectorAll('.srcname')];(kids[1]||null)?ln.insertBefore(r,kids[1]):ln.append(r)}
function lyParentDrop(list,x,y){closeMenu();const box=el('div','menu c-menu ngdrop');box.style.minWidth='220px';
  const inp=el('input','ngq');inp.spellcheck=false;inp.placeholder='Search';inp.setAttribute('aria-label','Search layers');const lst=el('div','ngl');box.append(inp,lst);
  const close=()=>{box.remove();removeEventListener('pointerdown',out,true)};const out=ev=>{if(!box.contains(ev.target))close()};
  const cur=list.length===1?list[0].parent||null:undefined;
  const draw=()=>{lst.innerHTML='';
    const add=(label,uid)=>{const it=el('button','mi'+(cur===uid?' cur':''));it.innerHTML=`<span></span>`;it.firstChild.textContent=label;it.addEventListener('click',()=>{close();lyParentTo(list,uid)});lst.append(it)};
    for(const o of SearchMatch.list(inp.value,[{name:'None',uid:null},...[...layers].reverse().filter(o=>!list.some(L=>lyDescends(o,L)))],o=>o.name))add(o.name,o.uid)};
  inp.addEventListener('input',draw);inp.addEventListener('keydown',ev=>{ev.stopPropagation();if(ev.key==='Escape')close();if(ev.key==='Enter'){const f=lst.querySelector('.mi');if(f)f.click()}});
  document.body.append(box);draw();box.style.left=Math.max(8,Math.min(x,innerWidth-box.offsetWidth-8))+'px';box.style.top=Math.max(8,Math.min(y,innerHeight-box.offsetHeight-8))+'px';inp.focus();
  setTimeout(()=>addEventListener('pointerdown',out,true),0)}
// the layer under a screen point: a clip in the timeline or a layer in the viewer
function lyLayerAt(x,y){const t=document.elementFromPoint(x,y);if(!t)return null;
  const bar=t.closest&&t.closest('.tl-bar');if(bar)return lyByUid(bar.dataset.uid);
  if(t===cv||t===ov){const r=cv.getBoundingClientRect(),[wx,wy]=worldAt((x-r.left)*dpr,(y-r.top)*dpr);return hit(wx,wy)}return null}
function lyWhip(e,list){const ln=document.createElementNS('http://www.w3.org/2000/svg','svg');ln.classList.add('lywhipline');ln.innerHTML='<line/>';document.body.append(ln);
  const x0=e.clientX,y0=e.clientY,line=ln.firstChild;document.body.classList.add('lywhipping');let tgt=null;
  const mv=ev=>{line.setAttribute('x1',x0);line.setAttribute('y1',y0);line.setAttribute('x2',ev.clientX);line.setAttribute('y2',ev.clientY);
    const L=lyLayerAt(ev.clientX,ev.clientY);tgt=L&&!list.some(o=>lyDescends(L,o))?L:null;ln.classList.toggle('ok',!!tgt)};
  const done=ok=>{removeEventListener('pointermove',mv,true);removeEventListener('pointerup',up,true);removeEventListener('keydown',kd,true);ln.remove();document.body.classList.remove('lywhipping');opCancel=null;
    if(ok&&tgt)lyParentTo(list,tgt.uid)};
  const up=ev=>{if(ev.button===0)done(true)},kd=ev=>{if(ev.key==='Escape'){ev.preventDefault();ev.stopPropagation();done(false)}};
  opCancel=()=>done(false); // right-click cancels (Magnus)
  addEventListener('pointermove',mv,true);addEventListener('pointerup',up,true);addEventListener('keydown',kd,true)}

// ---------- copy drivers ----------
// a value's address: {u: layer uid, k}. k = a transform key (ax ay px py sx sy rot op vol) or 'fx.<effect uid>.<param id>'.
// Drivers copy the value as it is SHOWN (opacity and scale in %), so any number can drive any other 1:1.
const DRV_ID={anchor_x:'ax',anchor_y:'ay',position_x:'px',position_y:'py',scale_x:'sx',scale_y:'sy',rotation:'rot',rotation_turns:'rot',rotation_deg:'rot',opacity:'op',volume:'vol'};
const DRV_PCT={sx:1,sy:1,op:1};
const drvSame=(a,b)=>!!a&&!!b&&a.u===b.u&&a.k===b.k;
function drvAddrOf(ctx,L){if(ctx?.ng)return ctx.p.type==='number'?ctx.ng:null;if(!L||L===comp||!ctx||!ctx.p||ctx.p.type!=='number')return null;
  if(ctx.inst)return {u:L.uid,k:'fx.'+ctx.inst.uid+'.'+ctx.p.id};const k=DRV_ID[ctx.p.id];return k?{u:L.uid,k}:null}
function drvFx(L,k){const f=fxKG(k);if(f&&L.ng)return {e:ngInst(L,f.uid),pid:f.pid};return f&&L.effects?{e:L.effects.find(x=>x.uid===f.uid),pid:f.pid}:null}
function drvGet(a){const L=lyByUid(a.u);if(!L)return undefined;
  if(L.ng)return ngDrvGet(L,a.k);
  if(a.k.startsWith('fx.')){const f=drvFx(L,a.k);if(!f||!f.e)return undefined;const v=f.e.values[f.pid];if(v!==undefined)return v;
    const p=typeof fxParams==='function'?fxParams(f.e).find(x=>x.id===f.pid):null;return p&&p.ngIn&&typeof fxVal==='function'?fxVal(f.e,f.pid):undefined}
  const v=a.k==='vol'?(L.vol||0):L[a.k];return DRV_PCT[a.k]?v*100:v}
function drvSet(L,k,v){if(typeof v!=='number'||!isFinite(v))return;
  if(L.ng){ngDrvSet(L,k,v);return}
  if(k.startsWith('fx.')){const f=drvFx(L,k);if(f&&f.e)f.e.values[f.pid]=v;return}
  if(k==='ax'||k==='ay'){setAnchorKeep(L,k==='ax'?v:L.ax,k==='ay'?v:L.ay);return}
  L[k]=DRV_PCT[k]?v/100:v}
const drvOf=a=>{const L=a&&lyByUid(a.u),d=L&&L.drv&&L.drv[a.k];return d&&lyByUid(d.u)?d:null}; // a deleted master frees the field (undo brings it back)
const drvIsMaster=a=>!!a&&drvHolders().some(L=>L.drv&&Object.values(L.drv).some(m=>drvSame(m,a)));
// every frame and every panel refresh: driven values follow their master
function drvApply(){if(!lyReady)return;for(const L of drvHolders()){if(!L.drv)continue;for(const k in L.drv){const v=drvGet(L.drv[k]);if(v!==undefined)drvSet(L,k,v)}}}
// dv: the number the field held itself, which the driver writes over; applyState puts it back with drvBack
const drvHeld=(L,k)=>{const v=drvGet({u:L.uid,k});return v===undefined?{}:{dv:{[k]:v}}};
function drvBack(L,dv){for(const k in dv)drvSet(L,k,dv[k])}
// the driver part of an undo step: keys + drivers of each touched layer
const drvState=L=>({drv:L.drv?JSON.parse(JSON.stringify(L.drv)):null,kj:L.keys?JSON.stringify(L.keys):''});
// Paste as driver (Magnus): the target follows the master 1:1. Its own keys of that value go (no hidden state);
// fields that followed the target now follow the real master (no chains).
const drvEach=(t,label,fn)=>{const L=lyByUid(t.u);if(!L||L.ng)return fn(t);fwEach(L,label,o=>{if(o===L)return fn(t);const g=t.k.startsWith('fx.')?t.k:Object.keys(KGROUPS).find(g=>!fxKG(g)&&KGROUPS[g].includes(t.k)),h=fwGroup(L,g,o);if(h)fn({u:o.uid,k:fxKG(h)?h:t.k})})}; // the same value on every selected layer
function drvPaste(t,m){if(t&&m)drvEach(t,'paste as driver',t=>drvPasteOne(t,m))}
function drvPasteOne(t,m){if(!t||!m||drvSame(t,m))return;const T0=lyByUid(t.u);if(!T0)return;
  const touched=new Map(),note=L=>{if(!touched.has(L))touched.set(L,drvState(L))};note(T0);Object.assign(touched.get(T0),drvHeld(T0,t.k));
  if(T0.keys){if(t.k.startsWith('fx.')){delete T0.keys[T0.ng?t.k.slice(3):t.k]}
    else for(const g in T0.keys){if(!(KGROUPS[g]||[]).includes(t.k))continue;for(const kf of T0.keys[g])delete kf.v[t.k];if(T0.keys[g].every(kf=>!Object.keys(kf.v).length))delete T0.keys[g]}
    if(T0.keys&&!Object.keys(T0.keys).length)T0.keys=null}
  for(const L of drvHolders())if(L.drv)for(const k in L.drv)if(drvSame(L.drv[k],t)){note(L);L.drv[k]={u:m.u,k:m.k}}
  T0.drv={...T0.drv,[t.k]:{u:m.u,k:m.k}};
  pushMulti([...touched].map(([L,from])=>({L,from,to:drvState(L)})),'paste as driver');drvApply();afterLayerEdit()}
function drvRemove(t){drvEach(t,'remove driver',drvRemoveOne)}
function drvRemoveOne(t){const L=lyByUid(t.u);if(!L||!L.drv||!L.drv[t.k])return;const from=drvState(L),held=drvHeld(L,t.k);delete L.drv[t.k];if(L.drv&&!Object.keys(L.drv).length)L.drv=null;
  pushMulti([{L,from,to:{...drvState(L),...held}}],'remove driver');afterLayerEdit()} // the value stays where it is on this frame
function drvSelectDriven(m){const ls=layers.filter(L=>L.drv&&Object.values(L.drv).some(x=>drvSame(x,m)));
  {const g=ngTarget()?.g,ns=g?g.nodes.filter(n=>n.drv&&Object.values(n.drv).some(x=>drvSame(x,m))):[];if(ns.length){ngSel=new Set(ns.map(n=>n.id));ngDraw(true)}}
  if(!ls.length)return;selList(ls);afterLayerEdit()}
// a field: knows its address, refuses edits while driven, shows purple (driven) or a dot (master)
function drvWire(ctx,L,elx){const a=drvAddrOf(ctx,L);ctx.addr=a;if(!a)return;
  for(const k of ['begin','set','change','commit','reset']){const f=ctx[k];if(typeof f==='function')ctx[k]=(...x)=>{if(drvOf(a))return;return f(...x)}}
  if(elx){elx.addEventListener('pointerdown',e=>{if(drvOf(a)&&e.button===0){e.stopImmediatePropagation();e.preventDefault()}},true);
    elx.addEventListener('keydown',e=>{if(drvOf(a)&&e.key!=='Tab'){e.stopImmediatePropagation();e.preventDefault()}},true);
    elx.addEventListener('pointerenter',()=>{drvHover=ctx})}}
function drvMark(elx,ctx){if(!elx||!ctx||!ctx.addr)return;const d=drvOf(ctx.addr);elx.classList.toggle('drv',!!d);elx.classList.toggle('drvm',!d&&drvIsMaster(ctx.addr));
  if(d)elx.dataset.tip='Driven by '+drvLabel(d);else if(elx.dataset.tip&&elx.dataset.tip.startsWith('Driven by'))delete elx.dataset.tip}
const DRV_NAME={ax:'Anchor X',ay:'Anchor Y',px:'Position X',py:'Position Y',sx:'Scale width',sy:'Scale height',rot:'Rotation',op:'Opacity',vol:'Volume'};
function drvLabel(a){const L=lyByUid(a.u),pre=L?L.name+' · ':'';
  if(a.k.startsWith('fx.')){const f=drvFx(L||{},a.k),p=f&&f.e&&typeof fxParams==='function'?fxParams(f.e).find(x=>x.id===f.pid):null;
    return pre+(f&&f.e?fxName(f.e)+' ':'')+(p&&p.ngName?p.ngName:lbl('param.'+(f?f.pid:'')))}
  return pre+(DRV_NAME[a.k]||a.k)}
let drvHover=null,drvClip=null; // the field under the pointer (for the commands), the copied master
function drvMenuItems(ctx){const a=ctx&&ctx.addr;if(!a)return [];const d=drvOf(a),master=d||a,
    canPaste=!!drvClip&&drvClip.comp===compCur&&!drvSame(drvClip.a,a)&&!(d&&drvSame(d,drvClip.a))&&!!lyByUid(drvClip.a.u);
  return ['sep',{label:'Paste as driver',disabled:!canPaste,caption:canPaste?drvLabel(drvClip.a):'',action:()=>drvPaste(a,drvClip.a)},
    {label:'Remove driver',disabled:!d,action:()=>drvRemove(a)},{label:'Select driven',disabled:!drvIsMaster(master),action:()=>drvSelectDriven(master)}]}
function drvCopy(ctx){const a=ctx&&ctx.addr;if(!a)return;drvClip={a:drvOf(a)||a,comp:compCur}} // a driven field hands on its real master

// ---------- commands (search + right-click; no keys) ----------
COMMANDS.push(
  {id:'layer.new_adjustment',name:'New adjustment layer',aliases:['adjustment','layer','new','add','effects','grade'],panels:['timeline','viewer'],run:()=>lyNew('Adjustment')},
  {id:'layer.new_empty',name:'New empty',aliases:['empty','null','new','add','parent','control'],panels:['timeline','viewer'],run:()=>lyNew('Empty')},
  {id:'layer.new_solid',name:'New solid',aliases:['solid','colour','color','new','add','background','fill'],panels:['timeline','viewer'],run:()=>lyNew('Solid')},
  {id:'layer.parent',name:'Set parent…',aliases:['parent','link','child','attach','follow'],panels:['timeline','viewer','properties'],run:()=>{const ls=[...selSet];if(ls.length)lyParentDrop(ls,ptrCss.x,ptrCss.y)}},
  {id:'layer.clear_parent',name:'Clear parent',aliases:['parent','unlink','detach','unparent'],panels:['timeline','viewer','properties'],run:()=>lyParentTo([...selSet],null)},
  {id:'value.copy_value',name:'Copy value',aliases:['copy','value','driver','master'],panels:['properties','timeline','nodes'],run:()=>{if(drvHover){drvCopy(drvHover);toast('Copied '+drvLabel(drvHover.addr))}}},
  {id:'value.paste_driver',name:'Paste as driver',aliases:['driver','link','paste','follow','copy driver'],panels:['properties','timeline','nodes'],run:()=>{if(drvHover&&drvHover.addr&&drvClip)drvPaste(drvHover.addr,drvClip.a)}},
  {id:'value.remove_driver',name:'Remove driver',aliases:['driver','unlink','remove'],panels:['properties','timeline','nodes'],run:()=>{if(drvHover&&drvHover.addr)drvRemove(drvHover.addr)}},
  {id:'value.select_driven',name:'Select driven',aliases:['driver','driven','select','followers'],panels:['properties','timeline','nodes'],run:()=>{if(drvHover&&drvHover.addr)drvSelectDriven(drvOf(drvHover.addr)||drvHover.addr)}});
const LY_NEW_ITEMS=()=>['layer.new_adjustment','layer.new_empty','layer.new_solid','layer.new_vector','text.new','layer.new_camera'].map(cmd=>({cmd}));
lyReady=true;
