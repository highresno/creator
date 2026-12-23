// ---------- Transform node (Magnus 2026-12-22): a transform of its own on top of the layer's, like After Effects' Transform ----------
// It never reads or changes the layer's own Transform. Position 0, 0 = not moved, Anchor 0, 0 = the middle of the layer (a
// pure pivot: moving it does not move the picture), Scale 100, Rotation 0, Opacity 100. In layer pixels, so a graph means the
// same on every layer. The rows are the ones in Properties: the same fields (XF_VALS), the same link button, turns + degrees.
// A picture on one of its values counts as its average (one: true), because the picture moves as a whole.
// A param with row:'position' shares one row with the others of that row; the fields of the row come from NG_XF.
var NG_XF={
  opacity:XF_VALS.opacity,
  anchor:XF_VALS.anchor.map((d,i)=>{const a=i?'ay':'ax',b=i?'ax':'ay',f=[...d];f[6]=(L,v)=>{if(L.alink)L[b]=round1(L[b]+v-L[a]);L[a]=round1(v)};return f}), // no picture to hold still
  position:XF_VALS.position,scale:XF_VALS.scale,rotation:XF_VALS.rotation};
var NG_XF_IDS=[['opacity','op','opacity',100],['anchor_x','ax','anchor',1],['anchor_y','ay','anchor',1],['position_x','px','position',1],['position_y','py','position',1],
  ['scale_x','sx','scale',100],['scale_y','sy','scale',100],['rotation','rot','rotation',1]]; // param id, the layer field it stands for, row, factor
var ngXfParams=()=>NG_XF_IDS.map(([id,,row,k])=>{const d=NG_XF[row].find(d=>d[0]===id)||NG_XF[row][1],p=xfParam({w:comp.w,h:comp.h},d);
  return {...p,id,row,one:true,default:k,...(k===1?{default:0}:{})}});
// the node's values under the names a layer has, so the fields of Properties read and write them. A linked value stays
function ngXfView(e,n,g,link){const o={};
  for(const [id,f,,k] of NG_XF_IDS)Object.defineProperty(o,f,{get:()=>ngVal(e,n,id,g)/k,set:v=>{if(!n.vin[id])n.values[id]=+(v*k).toFixed(4)}});
  for(const [row,[key]] of Object.entries(XF_LINK))Object.defineProperty(o,key,{get:()=>n.links?.[row]??key==='slink',set:v=>(link||ngEdit)((v?'link ':'unlink ')+row,()=>{n.links={...n.links,[row]:v}})});
  o.ng=true;return o}
// one row of the node: [{param, field}]. link = the button between the two
function ngXfRow(e,n,g,row,link){const view=ngXfView(e,n,g,link),ids=NG_XF_IDS.filter(x=>x[2]===row).map(x=>x[0]),ps=ngXfParams();
  return {view,link:XF_LINK[row]&&[...XF_LINK[row],view],
    fields:NG_XF[row].map((d,i)=>{const id=ids[i]||ids[0],p=ps.find(p=>p.id===id);
      return {pid:id,p:ids.length===NG_XF[row].length?p:{...xfParam({w:0,h:0},d),default:0},get:()=>d[5](view),set:v=>d[6](view,v),base:()=>ids.length===NG_XF[row].length?p.default:0}})}}
// where the node puts a point, from the middle of the layer: [a, b, c, d, x, y]
function ngXfMat(v){const a=v.rotation*Math.PI/180,c=Math.cos(a),s=Math.sin(a),sx=v.scale_x/100,sy=v.scale_y/100,m=[c*sx,s*sx,-s*sy,c*sy];
  return [...m,v.anchor_x+v.position_x-m[0]*v.anchor_x-m[2]*v.anchor_y,v.anchor_y+v.position_y-m[1]*v.anchor_x-m[3]*v.anchor_y]}
FX_FS.ng_xf=`uniform sampler2D u_t;uniform vec4 u_m;uniform vec4 u_o;uniform vec2 u_px;uniform float u_op;
  void main(){vec2 d=(uv-.5)*u_o.zw,q=vec2(u_m.x*d.x+u_m.z*d.y+u_o.x,u_m.y*d.x+u_m.w*d.y+u_o.y); // back to the source, in layer px
    vec2 e=(.5*u_o.zw-abs(q))*u_px+.5; // the cut edge of the source, one pixel soft
    o=texture(u_t,clamp(q/u_o.zw+.5,0.,1.))*clamp(e.x,0.,1.)*clamp(e.y,0.,1.)*u_op;}`;
NODE_TYPES.transform={label:'Transform',ins:['in'],out:true,icon:'nodes.add_transform',params:ngXfParams,
  draw:c=>{const A=c.img('in');if(!A)return null;
    const v=Object.fromEntries(NG_XF_IDS.map(([id])=>[id,c.val(id)])),L=FXR.host,r=FXR.rect,m=ngXfMat(v),op=Math.min(1,Math.max(0,v.opacity/100));
    if(op===1&&m.every((x,i)=>Math.abs(x-[1,0,0,1,0,0][i])<1e-9))return A;
    if(op===0||Math.abs(m[0]*m[3]-m[1]*m[2])<1e-9)return c.solid('none',[0,0,0,0]);
    const tg=L.txg||[0,0],W=(L.w+2*tg[0])/(r[2]-r[0]),H=(L.h+2*tg[1])/(r[3]-r[1]);
    return c.keep([m,op,c.rev(A),W,H],d=>{
      // smaller than half: halve the source first, so no pixels are skipped
      const halves=s=>Math.max(0,Math.floor(Math.log2(1/Math.max(Math.abs(s)/100,1e-4))));let src=A,w=A.w,h=A.h;
      for(let i=0,kx=halves(v.scale_x),ky=halves(v.scale_y);i<Math.max(kx,ky)&&w*h>1;i++){if(i<kx)w=Math.max(1,Math.ceil(w/2));if(i<ky)h=Math.max(1,Math.ceil(h/2));const t=target(`d${w}x${h}`,w,h);pass('copy',t,{u_t:src.tex});src=t}
      const b=lyInv(m);pass('ng_xf',d,{u_t:src.tex,u_m:b.slice(0,4),u_o:[b[4],b[5],W,H],u_px:[Math.abs(v.scale_x)/100*d.w/W,Math.abs(v.scale_y)/100*d.h/H],u_op:op})})}};
NG_ALIASES.transform=['move','position','scale','rotate','rotation','anchor','opacity','translate','offset'];
ngCmd('nodes.add_transform','Add Transform node',[...NG_ALIASES.transform,'node'],()=>{ngSelPrev=new Set(ngSel);ngAddNode('transform')});
// ---------- how far a graph reaches past the layer: the buffer grows by that, so nothing is cut ----------
var ngMoved=(g,n)=>{const by=x=>x.type==='transform'&&!kmNgBypass(g,x);return [...ngUp(g,n)].some(by)||g.nodes.some(x=>x.type==='repeat_out')&&ngZonesOf(g).some(z=>z.body.has(n.id)&&g.nodes.some(x=>z.body.has(x.id)&&by(x)))}; // in a Repeat: also one later in the round
// What a Transform moves off the comp can not be seen, so it does not grow the buffer (unless layers outside the comp are
// shown, or another Transform may bring it back: then at most by the size of the layer).
function ngSeenPast(L){if(S.outside||c3On(L))return [L.w,L.h]; // a 3D layer: a camera may show it anywhere
  const M=lyInv(ngWorldM(L)),q=[[0,0],[comp.w,0],[0,comp.h],[comp.w,comp.h]].map(p=>lyApply(M,...p)),step=v=>Math.max(0,Math.ceil(v/64)*64);
  return [0,1].map(i=>{const v=q.map(p=>p[i]),s=i?L.h:L.w;return step(Math.max(-Math.min(...v),Math.max(...v)-s))})}
FX_GROW.effect_nodes=(v,e,had=[0,0])=>ngGrow(ngExpanded(ngOf(e),true),e,had);
// later = another Transform comes after this graph, spread = what blurs after it add
function ngGrow(g,e,had,later=false,spread=[0,0]){
  const L=FXR.host,out=g?.nodes.find(n=>n.type==='out');if(!out)return [0,0];
  const need=[...had],busy=new Set();let seen=null;
  const reach=(ref,again,blurs)=>{ // the picture at ref: how far it goes past the layer. again = a Transform comes later
    const n=ngRefNode(g,ref);if(!n||busy.has(n))return had;busy.add(n);
    const off=kmNgBypass(g,n),move=!off&&n.type==='transform';let add=[0,0];
    const vals={};if(!off&&(move||FX_GROW[n.type]))for(const p of nodeParams(n)){const top=p.type==='number'&&!p.one&&ngImgLink(g,n,p.id)&&ngPicNum(e,g,n.vin[p.id],'range');vals[p.id]=top?ngConv(top[1],p):ngVal(e,n,p.id,g)}
    if(!off&&!move&&FX_GROW[n.type]){const v=FXR.moved||ngMoved(g,n)?fxSpreads(vals):vals;add=FX_GROW[n.type](v)}
    const from=ngRefs(n).map(r=>reach(r,again||move,blurs.map((b,i)=>b+add[i])));
    let far=[0,1].map(i=>Math.max(0,...from.map(f=>f[i]))+add[i]);
    if(ngIsIo(n))far=[...had];
    if(n.type==='repeat_out'){const start=ngZoneStart(g,n);if(start&&!ngZoneOff(g,{start,end:n})){const N=ngZoneCount(e,g,start),v0=ngZoneVals(e,g,start),most=ngSeenPast(L); // what one round adds, as many times: at most what can be seen
      const base=reach(start.id,again,blurs),one=i=>ngRoundDo(start.id,{i,vals:v0,last:true},()=>ngRefs(n).map(r=>reach(r,again||N>1,blurs))); // a round comes back in the next one
      if(N){const all=[...one(0),...one(N-1)];far=[0,1].map(i=>{const top=Math.max(0,...all.map(f=>f[i])),d=top-base[i];return Math.max(top,Math.min(base[i]+d*N,Math.max(most[i],[L.w,L.h][i])))})}else far=base}}
    if(move){const m=ngXfMat(vals),hx=L.w/2+far[0],hy=L.h/2+far[1],s=[L.w,L.h],most=again?s:(seen=seen||ngSeenPast(L)).map((c,i)=>c+blurs[i]);
      far=[Math.abs(m[0])*hx+Math.abs(m[2])*hy+Math.abs(m[4]),Math.abs(m[1])*hx+Math.abs(m[3])*hy+Math.abs(m[5])].map((x,i)=>Math.min(most[i],Math.max(0,x-s[i]/2)))}
    for(const i of [0,1])need[i]=Math.max(need[i],far[i]);
    busy.delete(n);return far};
  reach(g.view||out.id,later,spread);
  return need.map((x,i)=>x-had[i])}
// ---------- Transform as an effect on a layer (Magnus 2026-12-22): the very same node, as a graph of its own ----------
// Same values, same drawing, same rows, no Mix and no Blend mode. On an Adjustment layer the layer is the comp's frame, so it
// moves, scales and fades everything below; the result shows inside the Adjustment layer's shape (lyAdjust).
var ngXfGraph=e=>({id:'',inputs:[],nodes:[{id:'in',type:'in',values:{},inp:{},vin:{}},{id:'xf',type:'transform',values:e.values,inp:{in:'in'},vin:{}},{id:'out',type:'out',values:{},inp:{in:'xf'},vin:{}}]});
LABELS['effect.transform']='Transform';
EFFECTS.transform={version:1,category:'utility',kind:'transform',main:null,noShell:true,aliases:NG_ALIASES.transform,params:ngXfParams(),body:ngXfBody};
FX_GROW.transform=(v,e,had=[0,0],later,spread)=>ngGrow(ngXfGraph(e),e,had,later,spread);
RENDERERS.transform=(inT,e,w,h,k,res)=>{FXR.rect=FXR.layer;const out=ngWalk(e,ngXfGraph(e),inT,w,h,res,FXR.tag||'',FXR.root).ev('xf')||inT;FXR.rect=[0,0,1,1];FXR.past=true;return out};
function ngXfBody(e,box){const as=e=>({get values(){return e.values},vin:{},get links(){return e.links},set links(v){e.links=v}}),n=as(e),g={id:''},L=sel,at=pid=>'fx.'+e.uid+'.'+pid;
  for(const row in NG_XF){const xf=ngXfRow(e,n,g,row,(label,fn)=>pChange(label,fn,true)),label=lbl('param.'+row);
    const peer=i=>o=>{const t=fwTwin(L.effects,e,o),x=t&&ngXfRow(t,as(t),g,row,(l,f)=>f()).fields[i];return x&&{inst:t,p:x.p,get:x.get,set:x.set,base:x.base}}; // the same field on another selected layer
    const ctxs=xf.fields.map((x,i)=>{const name=lbl('param.'+x.p.id).toLowerCase();fxKReg(at(x.pid),lbl('param.'+x.pid));
      return {p:x.p,label:name,peer:peer(i),ng:{u:sel.uid,k:at(x.pid)},get:x.get,base:x.base,set:v=>{x.set(v);panelRefresh()},begin:pBegin,commit:()=>pCommit(name),change:v=>pChange(name,()=>x.set(v)),reset:()=>pChange('reset '+name,()=>x.set(x.base()))}});
    box.append(makeRow(label,'',ctxs,ctxs.length>1?{kgs:xf.fields.map(x=>at(x.pid)),link:xf.link}:{kg:at(xf.fields[0].pid)}))}}
