// ---------- Masks 1/2: the data and the picture (Magnus 2026-12-20 and 2026-12-22, thread "Build masks and vector shapes") ----------
// comp.masks = [M]. A mask is shared: any effect on any layer may point at it (values.mask = M.uid). The Mask effect cuts its layer at
// its own place in the list; every other effect only works inside the mask in its Mask field.
//   M = {mask:true, uid:'mask3', name, parent, ax..rot, effects:[sources], keys}. It is built like a layer, so parenting, keys, undo and
//   the shape editor (vector.js) take it as it is. Its px are the parent's px (the layer it was drawn on), or comp px without a parent.
//   Shared by all users: the sources, their mode (sh_combine) and their animation. Local, on each user: feather, expand, invert, opacity.
//   Sources: drawn forms, 'gradient', 'brush' (strokes, paintstroke.js) and 'layer' (another layer's alpha or brightness). New kind: a sh_form in VC_SRC + mskItem below.
// RULE: comp.masks is never changed in place. Make a new array (and a new M for a change that is not a pushUndo on M): the next undo step
// takes the difference along by itself (mskTake in stepPush, patch_mask.py).
var mskReady=false,mskSeen=null; // mskSeen: comp.masks as the last undo step left it
const MSK_MODES=['add','subtract','intersect','exclude'],MSK_ENDS={stops:[{p:0,c:'#FFFFFF'},{p:1,c:'#000000'}]}; // tokens-ok: the ends of a gradient mask, white = seen
const MASK_PARAMS=[{id:'mask',type:'mask',default:null},txaNum('mask_feather','px',0,{min:0,snap:5}),txaNum('mask_expand','px',0,{snap:5}),{id:'mask_invert',type:'bool',default:false},txaNum('mask_op','%',100,VC_PCT)].map(p=>({...p,msk:true})); // msk: not on a node, a mask limits an effect in a layer's list
const MSK_LOCAL=new Set(MASK_PARAMS.slice(1).map(p=>p.id));
Object.assign(LABELS,{'effect.mask':'Mask','category.mask':'Mask','param.mask':'Mask','param.mask_feather':'Feather','param.mask_expand':'Expand','param.mask_invert':'Invert','param.mask_op':'Opacity'});
EFFECTS.mask={version:1,category:'mask',kind:'mask',main:null,noShell:true,aliases:['mask','matte','cut out','hide','reveal','roto','shape','stencil'],params:MASK_PARAMS,body:(e,box)=>mskBody(e,box)};
// what an effect has now: the local values only count once a mask is picked
const mskParams=(e,list)=>e.effect==='mask'?list:list.filter(p=>!MSK_LOCAL.has(p.id)||e.values.mask);

const mskAll=()=>comp.masks||[];
const mskGet=uid=>uid?mskAll().find(M=>M.uid===uid)||null:null;
const mskOf=e=>e&&e.values?mskGet(e.values.mask):null;
const mskFx=e=>e.effect!=='vshape'&&e.effect!=='text'&&e.effect!=='text_animator';
function mskUsers(M){return layers.flatMap(L=>(L.effects||[]).filter(e=>e.values.mask===M.uid).map(e=>({L,e})))}
const mskCan=L=>!L.audioOnly&&!['Empty','Camera'].includes(L.kind); // it has a picture to cut
var mskN=0;
function mskMake(o){const nums=COMPS.flatMap(c=>ncFields(c).masks||[]).map(M=>+M.uid.slice(4)||0);mskN=Math.max(mskN,...nums)+1;let n=1;while(mskAll().some(M=>M.name==='Mask '+n))n++;
  return {mask:true,uid:'mask'+mskN,name:'Mask '+n,parent:null,ax:0,ay:0,px:0,py:0,sx:1,sy:1,rot:0,op:1,effects:[],keys:null,exp:null,...o}}
// the change since the last undo step, for stepPush
function mskTake(){const from=mskSeen,to=comp.masks;if(from===to||!from&&!(to&&to.length))return null;mskSeen=to;return {from:from||[],to}}
// the mask whose shapes the viewer shows and the tools work on: the picked effect's
var mskActive=()=>{if(!mskReady||!sel||!P.selected||!sel.effects)return null;const e=sel.effects.find(x=>x.uid===P.selected);return e&&mskFx(e)?mskOf(e):null};
function mskEval(t){for(const M of mskAll())evalAnim(M,t)}
{const f=ngKeysEval;ngKeysEval=function(t){f(t);mskEval(t)}} // everywhere keys are read at a moment

// ---------- the picture of a mask, as one user sees it ----------
const MSK_MAX=2048,mskCv=document.createElement('canvas'),mskC2=document.createElement('canvas');
const mskPainting=(M,e)=>!!pdLive&&pdLive.M===M&&pdLive.src===e; // the stroke being painted now lies in this source
const mskLive=M=>(pdLive&&pdLive.M===M&&!M.effects.includes(pdLive.src)?[...M.effects,pdLive.src]:M.effects).filter(e=>{const v=e.values;if(!e.enabled||!kmFxOn(M,e))return false;return v.sh_form==='path'?v.sh_path.c&&v.sh_path.p.length>2:v.sh_form==='layer'?!!lyByUid(v.sh_layer):v.sh_form==='brush'?v.sh_ids.length>0||mskPainting(M,e):true}); // an open path does not cut yet
const mskSrcOf=e=>e.values.sh_form==='layer'?lyByUid(e.values.sh_layer):null;
// the layers a mask reads: they are drawn first, also when they are hidden
const mskNeeds=e=>{const M=mskOf(e);return M?mskLive(M).map(mskSrcOf).filter(Boolean):[]};
function mskFeeds(L){if(!mskReady||!comp.masks||!comp.masks.length)return false;return comp.masks.some(M=>M.effects.some(e=>e.enabled&&mskSrcOf(e)===L))&&T>=L.in&&T<L.out}
const mskRound=m=>m.map(x=>+x.toPrecision(7));
// the mask does not lie in the layer's own plane: it is seen on it in perspective
const mskFar=(L,M)=>M.parent===L.uid?null:c3Rel(L,M);
// everything the picture depends on, but the size it is drawn at
function mskSig(L,e){const M=mskOf(e);if(!M)return 0;const es=mskLive(M);if(!es.length)return 0;const v=e.values;
  return [vpC,mskFar(L,M)?c3RelSig(L,M):mskRound(lyMul(lyInv(ngWorldM(L)),vcFlat(M))),es.map(x=>x.values.sh_form==='brush'?[x.uid,x.values,Strokes.rev,mskPainting(M,x)?pdLive.w.d.length+'/'+pdLive.geo:0]:[x.uid,x.values]),v.mask_feather,v.mask_expand,v.mask_invert,v.mask_op,mskScale(L),
    ...es.map(mskSrcOf).filter(Boolean).map(O=>[O.uid,O!==L&&c3RelSig(L,O),O.srcVer,cpKey(O),fxRevisions?fxRevisions.get(O):0])]}
const mskScale=L=>{const m=ngWorldM(L);return +Math.sqrt(Math.max(1e-12,Math.abs(m[0]*m[3]-m[1]*m[2]))).toPrecision(5)}; // comp px per layer px: feather and expand are comp px

// a path with feather on its points: rings from the outer edge in, each a bit more opaque
function mskRings(g,m,P){const n=vpSegs(P),out=[],k=m.h?Math.hypot(...vcBy(m,P.p[0][0],P.p[0][1],1,0)):Math.hypot(m[0],m[1]);let area=0;
  for(let i=0;i<n;i++){const s=vpSeg(P,i),a=P.p[i][6]||0,b=P.p[(i+1)%P.p.length][6]||0,N=vpStraight(s)?a===b?1:12:24;for(let j=0;j<N;j++){const t=j/N,q=vpAt(s,t);out.push([...vcAp(m,q[0],q[1]),vpLerp(a,b,t*t*(3-2*t))*k])}}
  for(let i=0;i<out.length;i++){const a=out[i],b=out[(i+1)%out.length];area+=a[0]*b[1]-b[0]*a[1]}
  const w=area<0?-1:1,nr=out.map((p,i)=>{const a=out[(i+out.length-1)%out.length],b=out[(i+1)%out.length];let x=b[1]-a[1],y=a[0]-b[0];const l=Math.hypot(x,y)||1;return [x/l*w,y/l*w]});
  const max=Math.max(...out.map(p=>p[2])),R=Math.max(2,Math.min(48,Math.ceil(max)));
  for(let r=0;r<=R;r++){const f=1-r/R,at=c=>c*c*(3-2*c),a=at((r+1)/(R+1)),b=at(r/(R+1));g.globalAlpha=(a-b)/(1-b);g.beginPath();out.forEach((p,i)=>g[i?'lineTo':'moveTo'](p[0]+nr[i][0]*p[2]*f,p[1]+nr[i][1]*p[2]*f));g.closePath();g.fill()}
  g.globalAlpha=1}
const mskFeathered=v=>v.sh_form==='path'&&v.sh_path.p.some(p=>p[6]>0);
// one drawn source, white on nothing. K = the mask's px -> canvas px
function mskItem(g,M,it,K,w,h){const v=it.v;g.fillStyle='#fff'; // tokens-ok: a mask is white
  if(v.sh_form==='gradient'){const b=it.box,X=x=>(b[0]+b[2])/2+(b[2]-b[0])*x/100,Y=y=>(b[1]+b[3])/2+(b[3]-b[1])*y/100,a=[X(v.sh_gx0),Y(v.sh_gy0)],c=[X(v.sh_gx1),Y(v.sh_gy1)];
    const q=v.sh_gtype==='linear'?g.createLinearGradient(...a,...c):g.createRadialGradient(...a,0,...a,Math.max(1e-3,Math.hypot(c[0]-a[0],c[1]-a[1])));q.addColorStop(0,'rgba(255,255,255,1)');q.addColorStop(1,'rgba(255,255,255,0)'); // tokens-ok: a mask is white
    g.setTransform(...K);g.fillStyle=q;const I=lyInv(K),cs=[[0,0],[w,0],[w,h],[0,h]].map(p=>lyApply(I,...p)),xs=cs.map(p=>p[0]),ys=cs.map(p=>p[1]),x=Math.min(...xs),y=Math.min(...ys);g.fillRect(x,y,Math.max(...xs)-x,Math.max(...ys)-y);return}
  const soft=mskFeathered(v)&&!v.sh_mods.length;
  for(const c of it.copies){if(soft){g.setTransform(1,0,0,1,0,0);mskRings(g,lyMul(K,lyMul(c.m,vcMat(v))),v.sh_path);continue}
    g.setTransform(...lyMul(K,c.m));g.globalAlpha=c.a;g.fill(it.path||(it.path=vcTrace(it.gs)));g.globalAlpha=1}}
// strokes, over the canvas as it lies now. all = everything they touched, erased or painted
const mskPics=new Map();
function mskStrokes(g,id,M,e,K,w,h,all){const v=e.values,m=lyMul(K,vcMat(v)),k=+Math.max(Math.hypot(m[0],m[1]),Math.hypot(m[2],m[3])).toPrecision(4);if(Math.abs(m[0]*m[3]-m[1]*m[2])<1e-9)return;
  const I=lyInv(m),cs=[[0,0],[w,0],[w,h],[0,h]].map(p=>lyApply(I,...p)),xs=cs.map(p=>p[0]),ys=cs.map(p=>p[1]),x=Math.min(...xs),y=Math.min(...ys),live=mskPainting(M,e)?pdLive:null,q=Math.min(k,PD_MAX/(Math.max(...xs)-x),PD_MAX/(Math.max(...ys)-y));
  const key=id+'/'+e.uid+(all?'/all':'');let p=mskPics.get(key)||Strokes.pic();mskPics.delete(key);mskPics.set(key,p);if(mskPics.size>8)mskPics.delete(mskPics.keys().next().value);
  const c=p.draw({ids:v.sh_ids,w:Math.max(1,Math.ceil((Math.max(...xs)-x)*q)),h:Math.max(1,Math.ceil((Math.max(...ys)-y)*q)),k:q,gx:-x,gy:-y,start:live?0:Math.min(v.sh_t0,v.sh_t1),end:live?100:Math.max(v.sh_t0,v.sh_t1),live,all});
  g.setTransform(...lyMul(m,[1/q,0,0,1/q,x,y]));g.drawImage(c,0,0)}
// the eraser reaches what lies below too, as if the whole mask was painted: below x (1 - all it touched) + what is painted
const mskWipes=(M,e)=>e.values.sh_form==='brush'&&e.values.sh_combine==='add'&&(e.values.sh_ids.some(id=>Strokes.get(id)?.erase)||mskPainting(M,e)&&pdLive.s.erase);
FX_FS.msk_in='uniform sampler2D u_t;uniform float u_how;void main(){vec4 c=texture(u_t,uv);o=vec4(u_how<.5?c.a:pow(clamp(dot(c.rgb,vec3(.2126,.7152,.0722)),0.,1.),1./2.2));}'; // brightness as you see it
// a mask from another plane: its canvas lies on the layer through u_m0..2 (ngOnto). Past its edge it goes on as at the edge
FX_FS.msk_far='uniform sampler2D u_t;uniform vec4 u_m0;uniform vec4 u_m1;uniform vec4 u_m2;float at(vec2 p){vec3 q=vec3(u_m0.x*p.x+u_m0.z*p.y+u_m1.x,u_m0.y*p.x+u_m0.w*p.y+u_m1.y,u_m2.x*p.x+u_m2.y*p.y+u_m2.z);return texture(u_t,q.z<=0.?vec2(0):clamp(q.xy/q.z,0.,1.)).a;}void main(){vec2 d=vec2(dFdx(uv.x),dFdy(uv.y))*.25;o=vec4((at(uv+vec2(d.x,d.y))+at(uv+vec2(-d.x,d.y))+at(uv+vec2(d.x,-d.y))+at(uv-d))*.25);}';
// the piece of such a mask that the layer needs, flat: {K: its px -> canvas px, w, h, m: the layer's buffer uv -> canvas uv}. T = that uv -> its px
function mskPlane(M,es,geo,T,bw,bh){const at=(x,y)=>{const w=T[2]*x+T[5]*y+T[8];return w>1e-9?[(T[0]*x+T[3]*y+T[6])/w,(T[1]*x+T[4]*y+T[7])/w,w]:null},det=Math.abs(T[0]*(T[4]*T[8]-T[5]*T[7])-T[3]*(T[1]*T[8]-T[2]*T[7])+T[6]*(T[1]*T[5]-T[2]*T[4])),N=24;
  let b=geo.box,all=false;for(const e of es){const v=e.values;if(v.sh_form==='gradient'||mskPainting(M,e))all=true;else if(v.sh_form==='brush'&&v.sh_ids.length){const s=Strokes.bounds(v.sh_ids);if(s[2]>s[0])b=vpUnite(b,vpBox([[s[0],s[1]],[s[2],s[1]],[s[2],s[3]],[s[0],s[3]]].map(p=>lyApply(vcMat(v),...p))))}}
  b=b||[0,0,1,1];const soft=Math.max(0,...es.flatMap(e=>e.values.sh_form==='path'?e.values.sh_path.p.map(p=>p[6]||0):[])),far=all?20*Math.max(comp.w,comp.h):soft+2,lim=[b[0]-far,b[1]-far,b[2]+far,b[3]+far];
  let x0=1e9,y0=1e9,x1=-1e9,y1=-1e9,k=0;for(let i=0;i<=N;i++)for(let j=0;j<=N;j++){const p=at(i/N,j/N);if(!p)continue;const x=clamp(p[0],lim[0],lim[2]),y=clamp(p[1],lim[1],lim[3]);x0=Math.min(x0,x);y0=Math.min(y0,y);x1=Math.max(x1,x);y1=Math.max(y1,y);
    if(x===p[0]&&y===p[1])k=Math.max(k,Math.sqrt(bw*bh*p[2]**3/Math.max(det,1e-30)))} // canvas px per mask px where it is seen largest
  if(x1<x0){x0=lim[0];y0=lim[1];x1=lim[2];y1=lim[3]}
  // between the points looked at there can be a little more
  const mx=(x1-x0)/N+1,my=(y1-y0)/N+1;x0=Math.max(lim[0],x0-mx);x1=Math.min(lim[2],x1+mx);y0=Math.max(lim[1],y0-my);y1=Math.min(lim[3],y1+my);const W=Math.max(1,x1-x0),H=Math.max(1,y1-y0);k=Math.min(k||bw/W,MSK_MAX/W,MSK_MAX/H);
  const w=Math.max(2,Math.ceil(W*k)),h=Math.max(2,Math.ceil(H*k)),K=[w/W,0,0,h/H,-x0*w/W,-y0*h/H];return {K,w,h,m:c3Mul9([1/w,0,0,1/h,0,0],K,T)}}
FX_FS.msk_join='uniform sampler2D u_a;uniform sampler2D u_b;uniform float u_k;uniform int u_op;void main(){float a=texture(u_a,uv).r,b=texture(u_b,uv).r*u_k;o=vec4(u_op==0?a+b-a*b:u_op==1?a*(1.-b):u_op==2?a*b:u_op==3?a+b-2.*a*b:a+b);}';
// grow or shrink by a ring: a few steps with smaller and smaller rings make a round one of any size
FX_FS.msk_grow='uniform sampler2D u_t;uniform vec2 u_r;uniform vec2 u_s;void main(){float m=texture(u_t,uv).r;for(int i=0;i<16;i++){float a=(float(i)+u_s.y)*.392699;float v=texture(u_t,uv+vec2(cos(a),sin(a))*u_r).r;m=u_s.x>0.?max(m,v):min(m,v);}o=vec4(m);}';
FX_FS.msk_out='uniform sampler2D u_t;uniform vec4 u_c;uniform vec2 u_v;void main(){float m=texture(u_t,u_c.xy+uv*u_c.zw).r;o=vec4((u_v.x>.5?1.-m:m)*u_v.y);}';
FX_FS.msk_cut='uniform sampler2D u_t;uniform sampler2D u_m;void main(){o=texture(u_t,uv)*texture(u_m,uv).r;}';
FX_FS.msk_mix='uniform sampler2D u_a;uniform sampler2D u_b;uniform sampler2D u_m;void main(){o=mix(texture(u_a,uv),texture(u_b,uv),texture(u_m,uv).r);}';
const mskTexs=new Map();let mskUp=null; // user -> {sig, t}: kept, so a mask that stands still costs nothing
function mskPut(c){if(!mskUp)mskUp=gl.createTexture();gl.activeTexture(gl.TEXTURE0);gl.bindTexture(gl.TEXTURE_2D,mskUp);gl.texImage2D(gl.TEXTURE_2D,0,gl.RGBA,gl.RGBA,gl.UNSIGNED_BYTE,c);
  for(const [k,v] of [[gl.TEXTURE_MIN_FILTER,gl.LINEAR],[gl.TEXTURE_MAG_FILTER,gl.LINEAR],[gl.TEXTURE_WRAP_S,gl.CLAMP_TO_EDGE],[gl.TEXTURE_WRAP_T,gl.CLAMP_TO_EDGE]])gl.texParameteri(gl.TEXTURE_2D,k,v);return mskUp}
// the mask of effect e, over the effect buffer (w x h) of the layer that is drawn now; null = it limits nothing
function mskTex(e,w,h){const L=FXR.host,M=mskOf(e);if(!M||!L)return null;const es=mskLive(M);if(!es.length)return null;
  const id=L.uid+(ncOn?'@'+ncOn:'')+'/'+e.uid,sig=JSON.stringify([w,h,L.w,L.h,L.fxGrow,mskSig(L,e)]);let was=mskTexs.get(id);if(was&&was.sig===sig){mskTexs.delete(id);mskTexs.set(id,was);return was.t}
  const v=e.values,g0=L.fxGrow||[0,0],GW=L.w+2*g0[0],GH=L.h+2*g0[1],s=w/GW/mskScale(L),fe=Math.max(0,v.mask_feather||0)*s,ex=(v.mask_expand||0)*s;
  const pad0=Math.ceil(fe+Math.abs(ex)+1),q=Math.min(1,MSK_MAX/Math.max(w+2*pad0,h+2*pad0)),pw=Math.round(w*q),ph=Math.round(h*q),pad=Math.min(Math.ceil(pad0*q),MSK_MAX),cw=pw+2*pad,ch=ph+2*pad;
  const B=[pw/GW,0,0,ph/GH,pad+g0[0]*pw/GW,pad+g0[1]*ph/GH],toL=lyInv(ngWorldM(L)),far=mskFar(L,M),K0=far?B:lyMul(B,lyMul(toL,vcFlat(M))),geo=vcGeo(M,.25/Math.max(1e-6,Math.hypot(K0[0],K0[1]))),
    ofL=lyMul(lyInv(B),[cw,0,0,ch,0,0]),F=far?mskPlane(M,es,geo,c3Mul9(far,ofL),cw,ch):null,{K,w:dw,h:dh}=F||{K:K0,w:cw,h:ch}; // ofL: buffer uv -> the layer's px. dw, dh: the canvas the shapes are drawn on
  const into=t=>F?pass('msk_far',t,{u_t:mskPut(mskCv),...ngOnto(F.m)}):pass('msk_in',t,{u_t:mskPut(mskCv),u_how:0});
  const full=e=>['subtract','intersect'].includes(e.values.sh_combine),mode=e=>Math.max(0,MSK_MODES.indexOf(e.values.sh_combine));
  const COMP=['source-over','destination-out','destination-in','xor'];
  for(const c of [mskCv,mskC2])if(c.width!==dw||c.height!==dh){c.width=dw;c.height=dh}
  const g=mskCv.getContext('2d'),g2=mskC2.getContext('2d'),clear=(x,on)=>{x.setTransform(1,0,0,1,0,0);x.globalAlpha=1;x.globalCompositeOperation='source-over';x.clearRect(0,0,dw,dh);if(on){x.fillStyle='#fff';x.fillRect(0,0,dw,dh)}}; // tokens-ok: a mask is white
  const one2=(x,e,op,all)=>{clear(g2);if(e.values.sh_form==='brush')mskStrokes(g2,id,M,e,K,dw,dh,all);else{const it=geo.list.find(o=>o.e===e);if(!it)return;mskItem(g2,M,it,K,dw,dh)}
    x.setTransform(1,0,0,1,0,0);x.globalAlpha=e.values.sh_op/100;x.globalCompositeOperation=op;x.drawImage(mskC2,0,0);x.globalAlpha=1;x.globalCompositeOperation='source-over'};
  const draw=(x,e)=>{if(mskWipes(M,e)){one2(x,e,'destination-out',true);one2(x,e,'lighter')}else one2(x,e,COMP[mode(e)])};
  let i=0,A=target('msk_a',cw,ch),Bt=target('msk_b',cw,ch);const swap=()=>{[A,Bt]=[Bt,A]};
  clear(g,full(es[0]));while(i<es.length&&!mskSrcOf(es[i]))draw(g,es[i++]);into(A);
  for(;i<es.length;i++){const e2=es[i],O=mskSrcOf(e2),one=target('msk_c',cw,ch);
    if(O){const pic=target('msk_d',cw,ch),src=!O.fxOut||O===L?{tex:O.tex,g:O.txg||[0,0]}:{tex:O.fxOut.tex,g:O.fxGrow||[0,0],done:true};if(!src.tex)continue;
      const R=O===L?null:c3Rel(L,O),ow=O.w+2*src.g[0],oh=O.h+2*src.g[1],on=[1/ow,0,0,1/oh,src.g[0]/ow,src.g[1]/oh],m=R?c3Mul9(on,R,ofL):lyMul(on,lyMul(lyInv(ngWorldM(O)),lyMul(lyInv(toL),ofL)));
      pass('ng_layer',pic,{u_t:src.tex,...cpUni(O,src.done),...ngOnto(m)});pass('msk_in',one,{u_t:pic.tex,u_how:e2.values.sh_use==='luma'?1:0})}
    else{const wipe=mskWipes(M,e2);if(wipe){clear(g);one2(g,e2,'source-over',true);into(one);pass('msk_join',Bt,{u_a:A.tex,u_b:one.tex,u_k:1,u_op:{i:1}});swap()}
      clear(g);one2(g,e2,'source-over');into(one);if(wipe){pass('msk_join',Bt,{u_a:A.tex,u_b:one.tex,u_k:1,u_op:{i:4}});swap();continue}}
    pass('msk_join',Bt,{u_a:A.tex,u_b:one.tex,u_k:O?e2.values.sh_op/100:1,u_op:{i:mode(e2)}});swap()}
  for(let r=Math.abs(ex)*q,n=0;r>.05&&n<12;n++){const st=r<1.5?r:r/2;pass('msk_grow',Bt,{u_t:A.tex,u_r:[st/cw,st/ch],u_s:[ex>0?1:-1,n%2?.5:0]});swap();r-=st}
  if(fe*q>.3){const rc=FXR.rect;FXR.rect=[0,0,1,1];try{A=gaussianBlur(A,{values:{radius:fe*q,dimensions:'both',edges:'extend',blur_alpha:true,linear_light:true,amount:100,blend:'normal'}},cw,ch,A===RT.msk_a?'msk_b':'msk_a',1)}finally{FXR.rect=rc}}
  if(!was||was.t.w!==pw||was.t.h!==ph){if(was)freeTarget(was.t);was={t:makeTarget(pw,ph)}}
  pass('msk_out',was.t,{u_t:A.tex,u_c:[pad/cw,pad/ch,pw/cw,ph/ch],u_v:[v.mask_invert?1:0,(v.mask_op??100)/100]});was.sig=sig;mskTexs.delete(id);mskTexs.set(id,was);
  while(mskTexs.size>16){const [k,x]=mskTexs.entries().next().value;freeTarget(x.t);mskTexs.delete(k)}
  return was.t}
// an Adjustment layer has no picture of its own to cut: its Mask effects limit where all its effects show (mskAdjust)
const mskAdj=()=>FXR.host.uid==='adj';
RENDERERS.mask=(inT,e,w,h,key)=>{if(mskAdj())return inT;const m=mskTex(e,w,h);if(!m)return inT;const d=target(key,w,h);pass('msk_cut',d,{u_t:inT.tex,u_m:m.tex});return d};
// every effect in a layer's list is drawn through here (runEffects, ngInputAt)
function mskRender(e,cur,w,h,key,res){const out=RENDERERS[e.effect](cur,e,w,h,key,res);if(e.effect==='mask'||out===cur||!e.values.mask)return out;const m=mskTex(e,w,h);if(!m)return out;
  const d=target(key+'_msk',w,h);pass('msk_mix',d,{u_a:cur.tex,u_b:out.tex,u_m:m.tex});return d}
// layers.js, in the mix with what lies below: all Mask effects of the Adjustment layer together (P = its stand-in, the comp's frame); null = none
function mskAdjust(L,P){if(!mskReady||!P.fxOut)return null;const {w,h}=P.fxOut,was=FXR.host;let out=null,n=0;FXR.host=P;try{for(const e of L.preview||L.effects){if(e.effect!=='mask'||!e.enabled||!kmFxOn(L,e))continue;const m=mskTex(e,w,h);if(!m)continue;
    if(!out)out=m;else{const d=target('msk_f'+(n++%2),w,h);pass('msk_cut',d,{u_t:out.tex,u_m:m.tex});out=d}}}finally{FXR.host=was}return out}
mskReady=true;
