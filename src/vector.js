// ---------- Vector shapes 1/3: the data, the picture and the Vector layer (Magnus 2026-12-22, thread "Build masks and vector shapes") ----------
// A HOST holds shapes in host.effects: a Vector layer (L.kind 'Vector') or a mask (mask.js), which is built like a layer.
// A shape = an entry {effect:'vshape'} in that list. It is no effect (no renderer, no Mix), but because it lives there undo, keys,
// drivers, expressions, timeline rows, names, sorting, copies and saving treat its values like every other value.
//   sh_form      rect | ellipse | polygon | star (made from numbers) or path (sh_path, points: vecpath.js)
//   sh_combine   own = a picture of its own; add / subtract / intersect / exclude = works on the nearest 'own' shape above it in the list
//   sh_mods      which of trim, repeat, offset it has; their values are always there, so removing one keeps nothing visible but loses nothing
// All sizes are layer px. A shape's own Scale stretches the form, never its stroke or its round corners.
// Later in the list = drawn on top. The picture is drawn like text: at the size on screen, into the layer's own texture.
var vcReady=false; // the first paints run before this file

const VC_PCT={min:0,hardMax:100,decimals:0},VC_ZOOM={min:-1e4,hardMax:1e4},VC_FORMS=['rect','ellipse','polygon','star','path'],VC_PAINT=['none','color','linear','radial'],VC_SRC=['gradient','brush','layer']; // VC_SRC: only in a mask, a source that is no drawn form (mask.js)
const vcEnum=(id,options,def=options[0])=>({id,type:'enum',default:def,options});
EFFECTS.vshape={version:1,category:'vector',kind:'vector',main:null,noShell:true,hidden:true,aliases:[],body:(e,box)=>vcBody(sel,e,box),params:[
  vcEnum('sh_form',[...VC_FORMS,...VC_SRC]),{id:'sh_path',type:'vpath',default:{c:false,p:[]}},
  txaNum('sh_w','px',400,{min:0,drag:1,snap:10}),txaNum('sh_h','px',400,{min:0,drag:1,snap:10}),
  txaNum('sh_sides','',5,{min:3,hardMax:100,step:1,drag:.05,snap:1,decimals:0}),txaNum('sh_inner','%',50,VC_PCT),txaNum('sh_round','px',0,{min:0,snap:5}),
  vcEnum('sh_combine',['own','add','subtract','intersect','exclude']),
  vcEnum('sh_fill',VC_PAINT,'color'),{id:'sh_color',type:'color',default:'#FFFFFF'},{id:'sh_ramp',type:'ramp',default:FXC_RAMP_ID()},txaNum('sh_fill_op','%',100,VC_PCT), // tokens-ok: content colour
  vcEnum('sh_stroke',VC_PAINT),{id:'sh_scolor',type:'color',default:'#FFFFFF'},{id:'sh_sramp',type:'ramp',default:FXC_RAMP_ID()},txaNum('sh_width','px',10,{min:0,hardMax:1e4,drag:.2,snap:1}), // tokens-ok: content colour
  vcEnum('sh_pos',['center','inside','outside']),vcEnum('sh_join',['miter','round','bevel']),vcEnum('sh_cap',['butt','round','square']),
  txaNum('sh_dash','px',0,{min:0}),txaNum('sh_gap','px',0,{min:0}),txaNum('sh_doff','px',0),
  ...[['sh_gx0',-50],['sh_gy0',0],['sh_gx1',50],['sh_gy1',0]].map(([id,d])=>txaNum(id,'%',d)), // the gradient's line, in % of the shape's box from its middle
  txaNum('sh_x','px',0,{drag:1,snap:10}),txaNum('sh_y','px',0,{drag:1,snap:10}),txaNum('sh_sx','%',100,VC_ZOOM),txaNum('sh_sy','%',100,VC_ZOOM),txaNum('sh_rot','°',0,{snap:15}),txaNum('sh_op','%',100,VC_PCT),
  {id:'sh_ids',type:'drawings',default:[]},{id:'sh_link',type:'bool',default:true},{id:'sh_mods',type:'list',default:[]},
  txaNum('sh_t0','%',0,VC_PCT),txaNum('sh_t1','%',100,VC_PCT),txaNum('sh_toff','%',0),
  txaNum('sh_n','',3,{min:0,hardMax:1000,step:1,drag:.05,snap:1,decimals:0}),txaNum('sh_rx','px',100,{drag:1,snap:10}),txaNum('sh_ry','px',0,{drag:1,snap:10}),txaNum('sh_rrot','°',0,{snap:15}),txaNum('sh_rs','%',100,VC_ZOOM),txaNum('sh_rop','%',100,VC_PCT),
  {id:'sh_layer',type:'layer',default:null},vcEnum('sh_use',['alpha','luma']),vcEnum('sh_gtype',['linear','radial']),
  txaNum('sh_off','px',20,{snap:5}),vcEnum('sh_ojoin',['round','miter','bevel']),
]};
Object.assign(LABELS,{'effect.vshape':'Shape','category.vector':'Vector','param.sh_form':'Type','param.sh_path':'Path','param.sh_w':'Width','param.sh_h':'Height','param.sh_sides':'Points','param.sh_inner':'Inner radius','param.sh_round':'Round corners','param.sh_combine':'Combine',
  'param.sh_fill':'Fill','param.sh_color':'Fill colour','param.sh_ramp':'Fill gradient','param.sh_fill_op':'Fill opacity','param.sh_stroke':'Stroke','param.sh_scolor':'Stroke colour','param.sh_sramp':'Stroke gradient','param.sh_width':'Stroke width','param.sh_pos':'Stroke position','param.sh_join':'Stroke corners','param.sh_cap':'Stroke ends',
  'param.sh_dash':'Dash','param.sh_gap':'Gap','param.sh_doff':'Dash offset','param.sh_gx0':'Gradient start X','param.sh_gy0':'Gradient start Y','param.sh_gx1':'Gradient end X','param.sh_gy1':'Gradient end Y',
  'param.sh_x':'Position X','param.sh_y':'Position Y','param.sh_sx':'Scale width','param.sh_sy':'Scale height','param.sh_rot':'Rotation','param.sh_op':'Opacity',
  'param.sh_t0':'Trim start','param.sh_t1':'Trim end','param.sh_toff':'Trim offset','param.sh_n':'Copies','param.sh_rx':'Copy offset X','param.sh_ry':'Copy offset Y','param.sh_rrot':'Copy rotation','param.sh_rs':'Copy scale','param.sh_rop':'Last copy opacity','param.sh_off':'Offset','param.sh_ojoin':'Offset corners',
  'enum.sh_form.rect':'Rectangle','enum.sh_form.ellipse':'Ellipse','enum.sh_form.polygon':'Polygon','enum.sh_form.star':'Star','enum.sh_form.path':'Path','enum.sh_form.gradient':'Gradient','enum.sh_form.brush':'Brush','enum.sh_form.layer':'Layer','param.sh_layer':'Layer','param.sh_use':'Use','enum.sh_use.alpha':'Alpha','enum.sh_use.luma':'Brightness','param.sh_gtype':'Gradient','enum.sh_gtype.linear':'Linear','enum.sh_gtype.radial':'Radial',
  'enum.sh_combine.own':'None','enum.sh_combine.add':'Add','enum.sh_combine.subtract':'Subtract','enum.sh_combine.intersect':'Intersect','enum.sh_combine.exclude':'Exclude',
  'enum.sh_pos.center':'Centre','enum.sh_pos.inside':'Inside','enum.sh_pos.outside':'Outside','enum.sh_cap.butt':'Flat','enum.sh_cap.round':'Round','enum.sh_cap.square':'Square'});
for(const p of ['sh_fill','sh_stroke'])Object.assign(LABELS,{['enum.'+p+'.none']:'None',['enum.'+p+'.color']:'Colour',['enum.'+p+'.linear']:'Linear gradient',['enum.'+p+'.radial']:'Radial gradient'});
for(const p of ['sh_join','sh_ojoin'])Object.assign(LABELS,{['enum.'+p+'.miter']:'Sharp',['enum.'+p+'.round']:'Round',['enum.'+p+'.bevel']:'Bevel'});
LY_KINDS.Vector={id:'vector',name:'Vector'};

const vcIs=L=>!!L&&(L.kind==='Vector'||!!L.mask);
const vcShapes=H=>vcIs(H)?H.effects.filter(e=>e.effect==='vshape'):[];
const vcFixed=e=>!!e&&(!!EFFECTS[e.effect].fixed||e.effect==='vshape'); // stands above the divider in Properties and is not an effect
const vcHas=(v,m)=>v.sh_mods.includes(m);
const vcTone=v=>v.sh_combine==='own'; // it has a fill and a stroke of its own
// the values that count for a shape as it is now, in the order they are shown (fxParams: rows, keys, search, expressions)
function vcParams(e){const v=e.values,out=new Set(['sh_form']),add=(...a)=>a.forEach(x=>out.add(x)),grad=v.sh_fill==='linear'||v.sh_fill==='radial'||v.sh_stroke==='linear'||v.sh_stroke==='radial';
  const by=new Map(EFFECTS.vshape.params.map(p=>[p.id,p])),list=()=>[...out].map(id=>by.get(id));
  if(v.sh_form==='layer'){add('sh_layer','sh_use','sh_combine','sh_op');return list()}
  if(v.sh_form==='brush'){add('sh_combine','sh_t0','sh_t1','sh_x','sh_y','sh_sx','sh_sy','sh_rot','sh_op');return list()} // painted strokes (sh_ids), in the shape's own px
  if(v.sh_form==='gradient'){add('sh_gtype','sh_w','sh_h','sh_combine','sh_gx0','sh_gy0','sh_gx1','sh_gy1','sh_x','sh_y','sh_sx','sh_sy','sh_rot','sh_op');return list()}
  if(v.sh_form==='path')add('sh_path');else add('sh_w','sh_h');
  if(v.sh_form==='polygon'||v.sh_form==='star')add('sh_sides');if(v.sh_form==='star')add('sh_inner');if(v.sh_form!=='ellipse')add('sh_round');add('sh_combine');
  if(vcTone(v)){add('sh_fill');if(v.sh_fill==='color')add('sh_color');else if(v.sh_fill!=='none')add('sh_ramp');if(v.sh_fill!=='none')add('sh_fill_op');
    add('sh_stroke');if(v.sh_stroke==='color')add('sh_scolor');else if(v.sh_stroke!=='none')add('sh_sramp');
    if(v.sh_stroke!=='none')add('sh_width','sh_pos','sh_join','sh_cap','sh_dash','sh_gap','sh_doff');if(grad)add('sh_gx0','sh_gy0','sh_gx1','sh_gy1')}
  add('sh_x','sh_y','sh_sx','sh_sy','sh_rot','sh_op');
  if(vcHas(v,'offset'))add('sh_off','sh_ojoin');if(vcHas(v,'trim'))add('sh_t0','sh_t1','sh_toff');if(vcHas(v,'repeat'))add('sh_n','sh_rx','sh_ry','sh_rrot','sh_rs','sh_rop');
  return list()}

// ---------- geometry ----------
// the outline in the shape's own px, around its middle
const VC_NONE={c:true,p:[]},vcSrc=v=>VC_SRC.includes(v.sh_form),vcDots=v=>vcSrc(v)?VC_NONE:vcBase(v); // vcDots: the points you can pick
function vcBase(v){const f=v.sh_form;if(f==='path')return v.sh_path;if(f==='layer')return VC_NONE;if(f==='brush'){const [a,b,c,d]=Strokes.bounds(v.sh_ids);return a>c?VC_NONE:{c:true,p:[[a,b],[c,b],[c,d],[a,d]].map(q=>vpPt(...q))}}const w=v.sh_w,h=v.sh_h;
  return f==='ellipse'?vpEllipse(w,h):f==='rect'||f==='gradient'?vpRect(w,h):vpPolygon(clamp(v.sh_sides,3,100),w/2,h/2,f==='star'?v.sh_inner/100:null)}
// the shape's own px -> host px
function vcMat(v){const c=Math.cos(v.sh_rot*D2R),s=Math.sin(v.sh_rot*D2R),x=v.sh_sx/100,y=v.sh_sy/100;return [c*x,s*x,-s*y,c*y,v.sh_x,v.sh_y]}
const vcOutline=v=>{const g=vpMove([vcBase(v)],vcMat(v))[0];return v.sh_round>0?vpRound(g,v.sh_round):g};
// the copies of a Repeater: [{m, a}]; every step moves, turns (around the shape's middle) and scales once more
function vcCopies(v,cx,cy){if(!vcHas(v,'repeat'))return [{m:LY_I,a:1}];const n=Math.round(clamp(v.sh_n,0,1000)),c=Math.cos(v.sh_rrot*D2R),s=Math.sin(v.sh_rrot*D2R),k=v.sh_rs/100,a=[c*k,s*k,-s*k,c*k,0,0];
  const st=lyMul([1,0,0,1,cx+v.sh_rx,cy+v.sh_ry],lyMul(a,[1,0,0,1,-cx,-cy])),out=[];let m=LY_I;for(let i=0;i<n;i++){out.push({m,a:n>1?vpLerp(1,v.sh_rop/100,i/(n-1)):1});m=lyMul(m,st)}return out}
const vcPts=(gs,tol)=>gs.flatMap(g=>g.l||vpFlat(g,tol).l);
// every picture on the host: [{e, v, gs, box, copies}] bottom to top. tol = how far a straight piece may be from the curve, host px
const vcGeos=new WeakMap();
function vcGeo(H,tol){const was=vcGeos.get(H);tol??=was?was.tol:.5;
  const es=vcShapes(H).filter(e=>e.enabled&&kmFxOn(H,e)),sig=JSON.stringify([vpC,tol,es.map(e=>[e.uid,e.values])]);if(was&&was.sig===sig)return was;
  const out=[];
  for(const e of es){const v=e.values,lead=out[out.length-1];let gs=[vcOutline(v)];
    if(!vcTone(v)&&lead&&!H.mask){let ls=vpLines(gs,tol).map(g=>({c:true,l:g.l}));if(vcHas(v,'offset'))ls=vpOffset(ls,v.sh_off,v.sh_ojoin,tol);
      const all=vcCopies(v,v.sh_x,v.sh_y).flatMap(c=>vpMove(ls,c.m));lead.gs=vpBool(vpLines(lead.gs,tol),all,v.sh_combine);continue}
    out.push({e,v,gs})}
  let box=null;
  for(const g of out){const v=g.v;if(vcHas(v,'offset'))g.gs=vpOffset(vpLines(g.gs,tol),v.sh_off,v.sh_ojoin,tol);
    g.box=vpBox(vcPts(g.gs,tol))||[v.sh_x,v.sh_y,v.sh_x,v.sh_y];if(vcHas(v,'trim'))g.gs=vpTrim(vpLines(g.gs,tol),(v.sh_t0+v.sh_toff)/100,(v.sh_t1+v.sh_toff)/100);
    const b=g.box;g.copies=vcCopies(v,v.sh_x,v.sh_y);for(const c of g.copies)box=vpUnite(box,vpBox([[b[0],b[1]],[b[2],b[1]],[b[2],b[3]],[b[0],b[3]]].map(q=>vpTf(c.m,...q))))}
  const geo={sig,tol,list:out,box};vcGeos.set(H,geo);return geo}
// the box the handles stand on: the shapes of a Vector layer, the whole layer for everything else
var boxOf=L=>L.box||(vcReady&&L.kind==='Vector'?vcGeo(L).box:null)||[0,0,L.w,L.h];

// ---------- the picture ----------
const vcTrace=(gs)=>{const p=new Path2D();vpTrace(p,gs);return p};
function vcInk(g,v,how,color,ramp,b){if(how==='color')return color;const cx=(b[0]+b[2])/2,cy=(b[1]+b[3])/2,w=b[2]-b[0],h=b[3]-b[1],P=(x,y)=>[cx+w*x/100,cy+h*y/100],a=P(v.sh_gx0,v.sh_gy0),c=P(v.sh_gx1,v.sh_gy1);
  const q=how==='linear'?g.createLinearGradient(...a,...c):g.createRadialGradient(...a,0,...a,Math.max(1e-3,Math.hypot(c[0]-a[0],c[1]-a[1])));for(const s of ramp.stops)q.addColorStop(clamp(s.p,0,1),s.c);return q}
// g is set up so that 1 unit = 1 host px
function vcPaint(g,geo){for(const it of geo.list){const v=it.v,b=it.box,path=it.path||(it.path=vcTrace(it.gs)),sw=v.sh_width;
    for(const c of it.copies){g.save();g.transform(...c.m);g.globalAlpha=c.a*v.sh_op/100;const a0=g.globalAlpha;
      if(v.sh_fill!=='none'){g.globalAlpha=a0*v.sh_fill_op/100;g.fillStyle=vcInk(g,v,v.sh_fill,v.sh_color,v.sh_ramp,b);g.fill(path)}
      if(v.sh_stroke!=='none'&&sw>0){g.globalAlpha=a0;g.strokeStyle=vcInk(g,v,v.sh_stroke,v.sh_scolor,v.sh_sramp,b);g.lineJoin=v.sh_join;g.lineCap=v.sh_cap;g.miterLimit=10;
        if(v.sh_dash>0){g.setLineDash([v.sh_dash,v.sh_gap||v.sh_dash]);g.lineDashOffset=-v.sh_doff}
        const pos=it.gs.every(q=>q.c)?v.sh_pos:'center';g.lineWidth=pos==='center'?sw:sw*2; // an open line has no inside
        if(pos==='inside')g.clip(path);else if(pos==='outside'){const o=new Path2D(),m=sw*8+10;o.rect(b[0]-m,b[1]-m,b[2]-b[0]+2*m,b[3]-b[1]+2*m);o.addPath(path);g.clip(o,'evenodd')}
        g.stroke(path)}
      g.restore()}}}
const vcState=new WeakMap(); // layer -> {cv, thumb, sig, k}
const vcSt=L=>{let s=vcState.get(L);if(!s){s={cv:document.createElement('canvas'),thumb:document.createElement('canvas')};s.thumb.width=s.thumb.height=1;vcState.set(L,s);if(!L.nc)L.src=s.thumb}return s};
// how far the ink reaches past the layer's edge, never further than the comp shows
function vcReach(L,geo){if(!geo.box)return [0,0];let r=0;for(const {v,copies} of geo.list)if(v.sh_stroke!=='none')r=Math.max(r,v.sh_width*(v.sh_join==='miter'?5:1)*Math.max(...copies.map(c=>Math.hypot(c.m[0],c.m[1])),0));
  if(c3On(L)){const q=geo.box;return [Math.max(r-q[0],q[2]+r-L.w,0),Math.max(r-q[1],q[3]+r-L.h,0)].map((v,i)=>Math.ceil(Math.min(v,i?comp.h:comp.w)/32)*32)} // in space there is no edge of the comp to stop at
  const b=geo.box,c=[[0,0],[comp.w,0],[comp.w,comp.h],[0,comp.h]].map(p=>worldToLocal(L,...p)),m=Math.max(L.w,L.h)*.02+64,xs=c.map(p=>p[0]),ys=c.map(p=>p[1]);
  const gx=Math.min(Math.max(r-b[0],b[2]+r-L.w,0),Math.max(0,m+Math.max(-Math.min(...xs),Math.max(...xs)-L.w))),gy=Math.min(Math.max(r-b[1],b[3]+r-L.h,0),Math.max(0,m+Math.max(-Math.min(...ys),Math.max(...ys)-L.h)));
  return [Math.ceil(gx/32)*32,Math.ceil(gy/32)*32]}
// before every paint: draw the Vector layers whose picture changed
function vcUpdate(zoom,moving){for(const L of layers){if(L.kind!=='Vector')continue;const s=vcSt(L);if(!inTime(L)&&!mskFeeds(L))continue;
    const pm=lyPM(L),up=Math.max(Math.hypot(pm[0],pm[1]),Math.hypot(pm[2],pm[3]));let k=Math.max(1/64,zoom*(c3On(L)?c3Mag(L):up*Math.max(Math.abs(L.sx),Math.abs(L.sy))));
    if(moving&&s.k&&k/s.k<2&&k/s.k>.4)k=s.k; // the view is zooming: sharp again when it lands
    const geo=vcGeo(L,.2/k),[gx,gy]=vcReach(L,geo),W2=L.w+2*gx,H2=L.h+2*gy;
    const sig=geo.sig+'|'+[k,gx,gy];if(sig===s.sig)continue;s.sig=sig;s.k=k;k=Math.min(k,TX_MAX/W2,TX_MAX/H2);
    const w=Math.max(1,Math.ceil(W2*k)),h=Math.max(1,Math.ceil(H2*k)),c=s.cv;if(c.width!==w||c.height!==h){c.width=w;c.height=h}
    const g=c.getContext('2d');g.setTransform(1,0,0,1,0,0);g.clearRect(0,0,w,h);L.txg=[w/k/2-L.w/2,h/k/2-L.h/2];g.setTransform(k,0,0,k,L.txg[0]*k,L.txg[1]*k);vcPaint(g,geo);
    txPut2D(L,c);vcThumb(L,s,geo)}}
function vcThumb(L,s,geo){if(L.nc||s.thumbSig===geo.sig||s.thumbT)return;s.thumbT=setTimeout(()=>{s.thumbT=0;const geo=vcGeo(L);s.thumbSig=geo.sig;const t=s.thumb,b=geo.box||[0,0,L.w,L.h],q=Math.max(b[2]-b[0],b[3]-b[1],1)*1.1,k=128/q;t.width=t.height=128; // the shapes fill the square
  const g=t.getContext('2d');g.setTransform(k,0,0,k,64-(b[0]+b[2])/2*k,64-(b[1]+b[3])/2*k);vcPaint(g,geo);L.src=t;if(sel===L)drawThumb(L);const n=tracks.querySelector(`.tl-bar[data-uid="${L.uid}"] .tl-th`);if(n)tlThumb(n,L)},200)}

// ---------- what lies under a point (host px): a line first, then the fills, the top one first ----------
const vcScratch=document.createElement('canvas').getContext('2d');
function vcShapeAt(H,x,y,tol){const es=vcShapes(H).filter(e=>e.enabled&&kmFxOn(H,e)),g=vcScratch;g.setTransform(1,0,0,1,0,0);
  for(const e of [...es].reverse()){g.lineWidth=tol*2;if(g.isPointInStroke(vcTrace([vcOutline(e.values)]),x,y))return e}
  const f=vcInkAt(H,x,y,tol);if(f)return f;
  if(H.mask)for(const e of [...es].reverse())if(e.values.sh_form==='brush'?Strokes.hit(e.values.sh_ids,...lyApply(lyInv(vcMat(e.values)),x,y),tol):g.isPointInPath(vcTrace([vcOutline(e.values)]),x,y))return e; // a mask has no ink: the area counts
  return null}
function vcInkAt(H,x,y,tol){const g=vcScratch;if(H.mask)return null;
  for(const it of [...vcGeo(H).list].reverse())for(const c of [...it.copies].reverse()){const m=c.m;if(Math.abs(m[0]*m[3]-m[1]*m[2])<1e-9)continue;const q=lyApply(lyInv(m),x,y),p=it.path||(it.path=vcTrace(it.gs));
    if(it.v.sh_fill!=='none'&&g.isPointInPath(p,...q))return it.e;if(it.v.sh_stroke!=='none'){g.lineWidth=Math.max(it.v.sh_width*(it.v.sh_pos==='center'?1:2),tol*2);if(g.isPointInStroke(p,...q))return it.e}}
  return null}
// is this comp point on the layer's ink? (inside() for a Vector layer: what is under an empty part of it can still be clicked)
function vcInside(L,u,v){const z=cam.zoom*(c3On(L)?c3Mag(L):Math.max(1e-6,Math.abs(L.sx)));return !!vcInkAt(L,u,v,4*dpr/z)}

// ---------- making shapes ----------
const vcLast=(k,d)=>{try{return JSON.parse(localStorage.getItem('create.proto.veclast')||'{}')[k]??d}catch(e){return d}};
const vcKeep=(k,v)=>{try{const s=JSON.parse(localStorage.getItem('create.proto.veclast')||'{}');s[k]=v;localStorage.setItem('create.proto.veclast',JSON.stringify(s))}catch(e){}};
const VC_KEPT=['sh_fill','sh_color','sh_stroke','sh_scolor','sh_width']; // a new shape looks like the last one you set
function vcFreeName(H,form){let n=1;const base=lbl('enum.sh_form.'+form);while(vcShapes(H).some(e=>e.name===base+' '+n))n++;return base+' '+n}
function vcMakeShape(H,form,vals){const e=newInstance('vshape'),v=e.values;if(!H.mask)for(const k of VC_KEPT)v[k]=vcLast(k,v[k]);else v.sh_combine='add';Object.assign(v,{sh_form:form},vals);e.name=vcFreeName(H,form);
  if(form==='path'&&!H.mask&&!vals.sh_path.c&&v.sh_stroke==='none'){v.sh_stroke='color';v.sh_scolor=v.sh_color;v.sh_fill='none'} // a line nobody can see is no use
  return e}
// one undo step: a shape in host H, or in a new Vector layer when H is null. vals is a function of the host it lands in
function vcAddShape(H,form,vals,label){let e;AppHistory.group(label||'new '+lbl('enum.sh_form.'+form).toLowerCase(),()=>{
    if(!H){lyNew('Vector',L=>{H=L;L.ax=comp.w/2;L.ay=comp.h/2;L.px=comp.w/2;L.py=comp.h/2;e=vcMakeShape(L,form,vals(L));L.effects=[e];const b=vcGeo(L).box;if(b&&b[2]>b[0]&&b[3]>b[1])setAnchorKeep(L,round1((b[0]+b[2])/2),round1((b[1]+b[3])/2))})}
    else{const from=stateOf(H);e=vcMakeShape(H,form,vals(H));const at=H.effects.reduce((n,x,i)=>x.effect==='vshape'?i+1:n,0);H.effects.splice(at,0,e);pushUndo(H,from,stateOf(H),label||'new shape','drawn on this layer')}});
  vcPick(H,[e.uid]);return {H,e}}

// ---------- which shapes are picked ----------
// on a Vector layer: the picked rows of its list (L.pick). On a mask: its own list (view state, never saved)
const vcMaskPick=new WeakMap();
function vcPicked(H){if(!H)return [];const ids=H.mask?vcMaskPick.get(H)||[]:(H.pick||[]).includes(P.selected)||H!==sel?H.pick||[]:[P.selected];return vcShapes(H).filter(e=>ids.includes(e.uid)).map(e=>e.uid)}
function vcPick(H,uids){if(H.mask)vcMaskPick.set(H,uids);else{if(sel!==H)selOnly(H);H.pick=uids.length?[...uids]:['transform'];P.selected=uids[uids.length-1]||null;H.view=P.selected;panelFor=H}
  panelBuild();dirty=true;tlRender(true)}
const vcShape=(H,uid)=>H&&H.effects.find(e=>e.uid===uid);
// the host whose shapes the viewer shows and the tools work on now
var vcHost=()=>sel&&sel!==comp&&layers.includes(sel)&&!tlLocked(sel)?mskActive()||(sel.kind==='Vector'?sel:null):null;

// ---------- changes to a path: the same points in every keyframe, so the shape never jumps (Magnus 2026-12-22) ----------
const vcPathKeys=(H,e)=>(H.keys&&H.keys['fx.'+e.uid+'.sh_path'])||[];
// fn(path) -> path, for a change of the points themselves (add, remove, close); runs on the value and on every key
function vcPathAll(H,e,fn){e.values.sh_path=fn(e.values.sh_path);for(const k of vcPathKeys(H,e))k.v={v:fn(k.v.v)}}
// a rectangle, ellipse, polygon or star becomes points you can edit; its keyed numbers become keys on the path
const VC_FORMV=['sh_w','sh_h','sh_sides','sh_inner'];
function vcToPath(H,e){const v=e.values;if(v.sh_form==='path'||vcSrc(v))return;const ks=VC_FORMV.map(p=>[p,H.keys&&H.keys['fx.'+e.uid+'.'+p]]).filter(x=>x[1]&&x[1].length),fs=[...new Set(ks.flatMap(x=>x[1].map(k=>k.f)))].sort((a,b)=>a-b);
  const sides=v.sh_sides,at=f=>{const w={...v};for(const [p,a] of ks)w[p]=keyValue(a,f).v;w.sh_sides=sides;return vcBase(w)}; // the number of points is one for all keys
  const now=vcBase(v),keys=fs.map(f=>({f,v:{v:at(f)}}));for(const [p] of ks)delete H.keys['fx.'+e.uid+'.'+p];
  if(H.exp)for(const p of VC_FORMV)if(H.exp['fx.'+e.uid+'.'+p])exPut(H,'fx.'+e.uid+'.'+p,null);
  v.sh_path=now;v.sh_form='path';if(keys.length)H.keys['fx.'+e.uid+'.sh_path']=keys;if(H.keys&&!Object.keys(H.keys).length)H.keys=null}
// a path keeps its middle at its own 0,0 (so it turns and scales around itself). Only while nothing is keyed
function vcCentre(H,e){const v=e.values;if(vcPathKeys(H,e).length||['sh_x','sh_y'].some(p=>animated(H,'fx.'+e.uid+'.'+p)))return;const b=vpBox(vpFlat(v.sh_path,1).l);if(!b)return;const cx=(b[0]+b[2])/2,cy=(b[1]+b[3])/2;if(Math.hypot(cx,cy)<1e-6)return;
  const q=lyApply(vcMat(v),cx,cy);v.sh_path={c:v.sh_path.c,p:v.sh_path.p.map(p=>[p[0]-cx,p[1]-cy,...p.slice(2)])};v.sh_x=q[0];v.sh_y=q[1]}
vcReady=true;
