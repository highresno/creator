// ---------- Colour effects (Magnus 2026-12-21): Curves, Gradient Map, Map Range ----------
// Blender convention everywhere: black = 0, white = 1, in display values (what you see), so image data can drive values.
// Direct manipulation: Curves = one graph, all channels overlaid, chips pick the channel you edit; click adds a point,
// drag moves it, drag it off the graph removes it. Gradient Map = one ramp: click adds a stop, drag moves it, drag it off
// removes it, double-click a stop picks its colour. The picked point/stop shows its numbers under the widget to type them.
// Every plain number (Map Range, Mix) is a normal field: keyable and exposable in Nodes. Curve shapes and ramps are
// too: one key holds the whole shape (fxcMix), and the widget sits in Properties when they are exposed.

// ---------- shared maths ----------
// monotone cubic through the points (Fritsch-Carlson): never overshoots, flat past the ends
function fxcSpline(pts){const n=pts.length;if(!n)return x=>x;if(n===1)return ()=>pts[0][1];
  const xs=pts.map(p=>p[0]),ys=pts.map(p=>p[1]),d=[],m=[];
  for(let i=0;i<n-1;i++)d.push((ys[i+1]-ys[i])/Math.max(1e-6,xs[i+1]-xs[i]));
  m[0]=d[0];m[n-1]=d[n-2];for(let i=1;i<n-1;i++)m[i]=d[i-1]*d[i]<=0?0:(d[i-1]+d[i])/2;
  for(let i=0;i<n-1;i++){if(d[i]===0){m[i]=m[i+1]=0;continue}const a=m[i]/d[i],b=m[i+1]/d[i],s=a*a+b*b;if(s>9){const t=3/Math.sqrt(s);m[i]=t*a*d[i];m[i+1]=t*b*d[i]}}
  return x=>{if(x<=xs[0])return ys[0];if(x>=xs[n-1])return ys[n-1];let i=0;while(i<n-2&&x>xs[i+1])i++;
    const h=xs[i+1]-xs[i],t=(x-xs[i])/h,t2=t*t,t3=t2*t;
    return (2*t3-3*t2+1)*ys[i]+(t3-2*t2+t)*h*m[i]+(-2*t3+3*t2)*ys[i+1]+(t3-t2)*h*m[i+1]}}
const fxcHex=h=>{const v=parseInt(String(h).replace('#',''),16)||0;return [(v>>16&255)/255,(v>>8&255)/255,(v&255)/255]};
const fxcToHex=c=>'#'+c.map(v=>Math.round(clamp(v,0,1)*255).toString(16).padStart(2,'0')).join('').toUpperCase();
// the ramp's colour at t (display values); interp: linear | smooth | constant
function fxcRampAt(stops,interp,t){const s=[...stops].sort((a,b)=>a.p-b.p);if(!s.length)return [0,0,0];
  if(t<=s[0].p)return fxcHex(s[0].c);if(t>=s[s.length-1].p)return fxcHex(s[s.length-1].c);
  let i=0;while(i<s.length-2&&t>s[i+1].p)i++;const a=fxcHex(s[i].c),b=fxcHex(s[i+1].c);let f=(t-s[i].p)/Math.max(1e-6,s[i+1].p-s[i].p);
  if(interp==='constant')f=0;else if(interp==='smooth')f=f*f*(3-2*f);return a.map((v,k)=>v+(b[k]-v)*f)}
const fxcCss=name=>getComputedStyle(document.documentElement).getPropertyValue(name).trim();

// between two keys: numbers, colours, curves and ramps. With as many points in both, point goes to point; else the shapes are mixed
function fxcMix(a,b,t){if(typeof a==='number')return a+(b-a)*t;if(typeof a==='string')return a[0]==='@'?a:txaMix(a,b,t); // '@…' names a drawing (paint.js): held until the next key
  if(!a||!b||typeof a!=='object')return a;if(a.p)return vpMix(a,b,t);
  if(a.stops){const A=a.stops,B=b.stops;if(A.length===B.length)return {...a,stops:A.map((s,i)=>({...s,p:s.p+(B[i].p-s.p)*t,c:txaMix(s.c,B[i].c,t)}))};
    const at=[...new Set([...A,...B].map(s=>s.p))].sort((x,y)=>x-y),hex=(S,p)=>fxcRampAt(S,'linear',p);
    return {...a,stops:at.map(p=>{const x=hex(A,p),y=hex(B,p);return {p,c:fxcToHex(x.map((v,i)=>v+(y[i]-v)*t))}})}}
  const o={...a};for(const ch in a){const A=a[ch],B=b[ch];if(!Array.isArray(A)||!Array.isArray(B))continue;
    if(A.length===B.length)o[ch]=A.map((p,i)=>[p[0]+(B[i][0]-p[0])*t,p[1]+(B[i][1]-p[1])*t]);
    else{const f=fxcSpline(A),g=fxcSpline(B);o[ch]=[...new Set([...A,...B].map(p=>p[0]))].sort((x,y)=>x-y).map(x=>[x,f(x)+(g(x)-f(x))*t])}}
  return o}

// ---------- GPU: one float lookup table per distinct curve / ramp (1024 entries, read with texelFetch + mix) ----------
const FXC_N=1024,fxcLuts=new Map();
function fxcLut(key,fill){let t=fxcLuts.get(key);if(t){fxcLuts.delete(key);fxcLuts.set(key,t);return t}
  const a=new Float32Array(FXC_N*4);for(let i=0;i<FXC_N;i++){const v=fill(i/(FXC_N-1));a.set(v,i*4)}
  t=gl.createTexture();gl.bindTexture(gl.TEXTURE_2D,t);gl.texImage2D(gl.TEXTURE_2D,0,gl.RGBA32F,FXC_N,1,0,gl.RGBA,gl.FLOAT,a);
  gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_MIN_FILTER,gl.NEAREST);gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_MAG_FILTER,gl.NEAREST);
  gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_WRAP_S,gl.CLAMP_TO_EDGE);gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_WRAP_T,gl.CLAMP_TO_EDGE);
  fxcLuts.set(key,t);while(fxcLuts.size>48){const [k,o]=fxcLuts.entries().next().value;gl.deleteTexture(o);fxcLuts.delete(k)}return t}
// every colour effect works on straight display values (0 black .. 1 white) and goes back to linear premultiplied
const FXC_LUT='uniform sampler2D u_lut;vec4 lut(float x){float f=clamp(x,0.,1.)*1023.;int i=int(floor(f));vec4 a=texelFetch(u_lut,ivec2(i,0),0),b=texelFetch(u_lut,ivec2(min(i+1,1023),0),0);return mix(a,b,f-float(i));}\n'+
  'vec4 disp(vec4 c){return vec4(c.a>0.?toSrgb(c.rgb/c.a):vec3(0),c.a);} vec4 back(vec3 d,float a){return vec4(toLin(max(d,0.))*a,a);}\n';
// Map Range. px = the variant that reads its five numbers from pictures (u_on: which ones; the rest stay plain numbers)
const FXC_RANGE=px=>`uniform sampler2D u_t;uniform vec4 u_r;uniform int u_mode;uniform float u_steps;uniform int u_clamp;
    ${px?'uniform sampler2D u_p0;uniform sampler2D u_p1;uniform sampler2D u_p2;uniform sampler2D u_p3;uniform sampler2D u_p4;uniform vec4 u_on;uniform float u_on4;':''}
    vec4 disp(vec4 c){return vec4(c.a>0.?toSrgb(c.rgb/c.a):vec3(0),c.a);} float num(sampler2D t){return dot(disp(texture(t,uv)).rgb,vec3(.2126,.7152,.0722));}
    void main(){vec4 c=disp(texture(u_t,uv)),R=u_r;float S=u_steps;
      ${px?'if(u_on.x>.5)R.x=num(u_p0);if(u_on.y>.5)R.y=num(u_p1);if(u_on.z>.5)R.z=num(u_p2);if(u_on.w>.5)R.w=num(u_p3);if(u_on4>.5)S=max(num(u_p4),1.);':''}
      float d=R.y-R.x;if(abs(d)<1e-5)d=1e-5;vec3 f=(c.rgb-R.x)/d;
      if(u_mode==1)f=floor(f*(S+1.))/max(S,1.); // like Blender's Stepped
      else if(u_mode==2){f=clamp(f,0.,1.);f=f*f*(3.-2.*f);}
      else if(u_mode==3){f=clamp(f,0.,1.);f=f*f*f*(f*(f*6.-15.)+10.);}
      vec3 r=R.z+f*(R.w-R.z);if(u_clamp==1)r=clamp(r,min(R.z,R.w),max(R.z,R.w));
      o=vec4(toLin(r)*c.a,c.a);}`;
Object.assign(FX_FS,{
  curves:'uniform sampler2D u_t;'+FXC_LUT+'void main(){vec4 c=disp(texture(u_t,uv));vec3 m=vec3(lut(c.r).a,lut(c.g).a,lut(c.b).a);o=back(vec3(lut(m.r).r,lut(m.g).g,lut(m.b).b)+max(c.rgb-1.,0.),c.a);}',
  gradmap:'uniform sampler2D u_t;'+FXC_LUT+'void main(){vec4 c=disp(texture(u_t,uv));o=back(lut(dot(c.rgb,vec3(.2126,.7152,.0722))).rgb,c.a);}',
  maprange:FXC_RANGE(false),
  maprange_px:FXC_RANGE(true),
});
// one per-pixel pass, then the shared shell (Mix + Blend), like every effect
function fxcRun(prog,uni,inT,e,w,h,outKey){const amount=(e.values.amount??100)/100;if(amount<=0)return inT;
  const d=target('px',w,h);pass(prog,d,{u_t:inT.tex,...uni});
  const out=target(outKey,w,h);pass('shell',out,{u_in:inT.tex,u_b:d.tex,u_amount:amount,u_blend:{i:BLEND_INDEX[e.values.blend]||0}});return out}
const render_curves=(inT,e,w,h,k)=>{const c=e.values.curves||{};
  const f={m:fxcSpline(c.master||[]),r:fxcSpline(c.r||[]),g:fxcSpline(c.g||[]),b:fxcSpline(c.b||[])};
  return fxcRun('curves',{u_lut:fxcLut('c'+JSON.stringify(c),x=>[f.r(x),f.g(x),f.b(x),f.m(x)])},inT,e,w,h,k)};
const render_gradient_map=(inT,e,w,h,k)=>{const r=e.values.ramp||{stops:[]},ip=e.values.ramp_interp||'linear';
  return fxcRun('gradmap',{u_lut:fxcLut('g'+ip+JSON.stringify(r.stops),x=>[...fxcRampAt(r.stops,ip,x),1])},inT,e,w,h,k)};
const FXC_RANGE_IDS=['from_min','from_max','to_min','to_max','steps'];
const render_map_range=(inT,e,w,h,k)=>{const v=e.values,P=e.pics,on=FXC_RANGE_IDS.map(id=>P?.[id]?1:0);
  return fxcRun(P?'maprange_px':'maprange',{...(P?{...Object.fromEntries(FXC_RANGE_IDS.map((id,i)=>['u_p'+i,(P[id]||inT).tex])),u_on:on.slice(0,4),u_on4:on[4]}:{}),u_r:[v.from_min,v.from_max,v.to_min,v.to_max],u_mode:{i:['linear','stepped','smooth','smoother'].indexOf(v.mr_interp)},u_steps:v.steps,u_clamp:{i:v.clamp?1:0}},inT,e,w,h,k)};
render_map_range.pics=true; // reads its numbers from pictures itself (nodevalues.js)

// ---------- the effects (data) ----------
const FXC_CURVE_ID=()=>({master:[[0,0],[1,1]],r:[[0,0],[1,1]],g:[[0,0],[1,1]],b:[[0,0],[1,1]]});
const FXC_RAMP_ID=()=>({stops:[{p:0,c:'#000000'},{p:1,c:'#FFFFFF'}]}); // tokens-ok: content (the ramp's own colours)
const fxcNum=(id,def,o={})=>({id,type:'number',unit:'',default:def,min:-10,hardMax:10,step:0.001,drag:0.004,snap:0.05,decimals:3,...o});
// Standard effects expose the same metadata to Properties, search, nodes and animation.
function registerEffect(id,definition){
  const {render,grow,...effect}=definition;
  if(Object.hasOwn(EFFECTS,id)||typeof render!=='function')throw Error('Invalid effect: '+id);
  EFFECTS[id]=effect;
  RENDERERS[id]=render;
  if(grow)FX_GROW[id]=grow;
  registerEffectNode(id);
}
function registerEffectNode(id){
  const effect=EFFECTS[id];
  const label=lbl('effect.'+id);
  const params=paramsOf(id);
  const ids=new Set();
  for(const p of params){
    if(!p.id||ids.has(p.id)||p.default===undefined)throw Error('Invalid parameter: '+id+'.'+p.id);
    ids.add(p.id);
  }
  if(NODE_TYPES[id])throw Error('Duplicate node: '+id);
  NODE_TYPES[id]={label,ins:['in'],out:true,params:()=>paramsOf(id)};
  COMMANDS.push({
    id:'nodes.add_'+id,name:'Add '+label+' node',panels:['nodes'],
    aliases:[...effect.aliases,'node','nodes'],
    run:()=>{ngSelPrev=new Set(ngSel);ngAddNode(id)}
  });
}
const colorEffects={
  curves:{render:render_curves,version:1,category:'color',kind:'per_pixel',main:null,aliases:['curve','rgb curves','tone','contrast','grade','color','colour'],
    params:[{id:'curves',type:'curves',default:FXC_CURVE_ID()}]},
  gradient_map:{render:render_gradient_map,version:1,category:'color',kind:'per_pixel',main:null,aliases:['gradient','ramp','color ramp','colour ramp','map','tint','duotone','false color'],
    params:[{id:'ramp',type:'ramp',default:FXC_RAMP_ID()},{id:'ramp_interp',type:'enum',default:'linear',options:['linear','smooth','constant']}]},
  map_range:{render:render_map_range,version:1,category:'color',kind:'per_pixel',main:null,aliases:['range','remap','map','levels','contrast','normalize','fit','clamp','posterize'],
    params:[...[['from_min',0],['from_max',1],['to_min',0],['to_max',1]].map(([id,def])=>fxcNum(id,def,{min:-10000,hardMax:10000})), // white can become any number
      {id:'mr_interp',type:'enum',default:'linear',options:['linear','stepped','smooth','smoother']},
      {id:'steps',type:'number',unit:'',default:4,min:1,hardMax:256,step:1,drag:0.1,snap:1,decimals:0},
      {id:'clamp',type:'bool',default:true}]},
};
Object.assign(LABELS,{'effect.curves':'Curves','effect.gradient_map':'Gradient Map','effect.map_range':'Map Range',
  'param.curves':'Curves','param.ramp':'Ramp','param.ramp_interp':'Interpolation','param.mr_interp':'Interpolation',
  'param.from_min':'From min','param.from_max':'From max','param.to_min':'To min','param.to_max':'To max','param.steps':'Steps','param.clamp':'Clamp',
  'enum.ramp_interp.linear':'Linear','enum.ramp_interp.smooth':'Smooth','enum.ramp_interp.constant':'Constant',
  'enum.mr_interp.linear':'Linear','enum.mr_interp.stepped':'Stepped','enum.mr_interp.smooth':'Smooth step','enum.mr_interp.smoother':'Smoother step',
  'help.from_min':'Input value that becomes To min. Black = 0, white = 1.','help.from_max':'Input value that becomes To max. Black = 0, white = 1.',
  'help.to_min':'Output for From min.','help.to_max':'Output for From max.','help.steps':'Number of bands when Stepped.','help.clamp':'Keep the result between To min and To max.'});
registerEffectNode('gaussian_blur');
for(const [id,definition] of Object.entries(colorEffects))registerEffect(id,definition);

// ---------- widgets: a control type each, so they work in Properties AND inside a node ----------
const fxcUi=new Map(); // which channel / point / stop is picked, per effect value (survives panel rebuilds)
const fxcUiOf=ctx=>{const o=ctx.inst||ctx.n,k=(o?o.uid:ctx.label)+'.'+ctx.p.id;if(!fxcUi.has(k))fxcUi.set(k,{ch:'master',sel:-1});return fxcUi.get(k)};
const fxcInterp=ctx=>(ctx.inst||ctx.n)?.values.ramp_interp||'linear';
const fxcClone=v=>JSON.parse(JSON.stringify(v));
// a drag that the right button (or Esc) cancels, like every other operation (Magnus)
function fxcDrag(ev,move,end){ev.preventDefault();ev.stopPropagation();document.body.classList.add('scrubbing');
  const mv=e2=>move(e2),up=e2=>fin(true,e2),fin=(ok,e2)=>{removeEventListener('pointermove',mv,true);removeEventListener('pointerup',up,true);document.body.classList.remove('scrubbing');opCancel=null;end(ok,e2)};
  addEventListener('pointermove',mv,true);addEventListener('pointerup',up,true);opCancel=()=>fin(false)}
// the selected layer's histogram (luma + r, g, b in 256 bins), kept until the picture changes; at most 5 a second while a video plays
const fxcHists=new WeakMap();
function fxcHist(){const L=sel; /* the picture as the effects get it: through its colour profile */if(!L||!L.src)return null;const old=fxcHists.get(L),now=performance.now();if(old&&old.src===L.src&&(old.ver===L.srcVer||L.video&&!L.video.paused&&now-old.t<200))return old.h;
  let h=null;try{const c=document.createElement('canvas'),s=Math.min(1,160/Math.max(L.w,L.h));c.width=Math.max(1,Math.round(L.w*s));c.height=Math.max(1,Math.round(L.h*s));
    const x=c.getContext('2d',{willReadFrequently:true});cpFilter(x,L);x.drawImage(L.src,0,0,c.width,c.height);const d=x.getImageData(0,0,c.width,c.height).data;
    h={master:new Float32Array(256),r:new Float32Array(256),g:new Float32Array(256),b:new Float32Array(256)};
    for(let i=0;i<d.length;i+=4){if(d[i+3]<8)continue;h.r[d[i]]++;h.g[d[i+1]]++;h.b[d[i+2]]++;h.master[Math.round(.2126*d[i]+.7152*d[i+1]+.0722*d[i+2])]++}
    for(const a of Object.values(h)){let m=0;for(const v of a)m=Math.max(m,v);for(let i=0;i<256;i++)a[i]=m?Math.sqrt(a[i]/m):0}}catch(e){h=null}
  fxcHists.set(L,{src:L.src,ver:L.srcVer,t:now,h});return h}
const FXC_CH=[['master','RGB'],['r','R'],['g','G'],['b','B']];
// a small typed number (0–255 for curve points, 0–100 % for stop positions) for the picked point / stop
function fxcField(label,get,set,max){const w=el('label','fxc-num');const s=el('span');s.textContent=label;const i=el('input');i.spellcheck=false;i.setAttribute('aria-label',label);w.append(s,i);
  const upd=()=>{if(document.activeElement!==i){const v=get();i.value=v==null?'':String(v);i.disabled=v==null}};
  i.addEventListener('keydown',ev=>{ev.stopPropagation();if(ev.key==='Enter')i.blur();if(ev.key==='Escape'){upd();i.blur()}});
  i.addEventListener('change',()=>{let v;try{v=calc(i.value)}catch(e){upd();return}set(clamp(v,0,max));upd()});i.addEventListener('pointerdown',ev=>ev.stopPropagation());
  return {el:w,upd}}

CONTROLS.curves=function(ctx){const ui=fxcUiOf(ctx),wrap=el('div','fxc');
  const bar=el('div','fxc-bar'),chips=el('div','fxc-chips');bar.append(chips);
  const cv2=document.createElement('canvas');cv2.className='fxc-graph';cv2.setAttribute('aria-label',lbl('param.curves'));
  const pts=()=>ctx.get()[ui.ch],selPt=()=>{const p=pts();return ui.sel>=0&&ui.sel<p.length?p[ui.sel]:null};
  const setPt=(i,x,y)=>{const v=fxcClone(ctx.get()),a=v[ui.ch];a[i]=[x,y];return v};
  const one=!!ctx.p.single,top=one?1:255,num=x=>one?Math.round(x*1000)/1000:Math.round(x*255); // single = one curve for a number: no channels, no histogram, 0 to 1
  const fIn=fxcField('In',()=>selPt()?num(selPt()[0]):null,n=>{const p=pts(),i=ui.sel,lo=i>0?p[i-1][0]+.004:0,hi=i<p.length-1?p[i+1][0]-.004:1;ctx.change(setPt(i,clamp(n/top,lo,hi),p[i][1]))},top);
  const fOut=fxcField('Out',()=>selPt()?num(selPt()[1]):null,n=>{const p=pts(),i=ui.sel;ctx.change(setPt(i,p[i][0],n/top))},top);
  const nums=el('div','fxc-bar fxc-nums');nums.append(fIn.el,fOut.el);wrap.append(...(one?[]:[bar]),cv2,nums);
  for(const [id,name] of FXC_CH){const b=el('button','fxc-chip fxc-'+id);b.textContent=name;b.dataset.ch=id;b.setAttribute('aria-label',name);
    b.addEventListener('pointerdown',ev=>ev.stopPropagation());b.addEventListener('click',ev=>{ev.stopPropagation();ui.ch=id;ui.sel=-1;draw()});chips.append(b)}
  let ghost=-1; // a point being dragged off (it goes on release)
  const M=6,geo=()=>{const r=cv2.getBoundingClientRect();return {r,s:r.width-2*M}};
  const toPx=(x,y,g)=>[M+x*g.s,M+(1-y)*g.s],fromEv=(ev,g)=>[(ev.clientX-g.r.left-M)/g.s,1-(ev.clientY-g.r.top-M)/g.s];
  function draw(){const dpr=devicePixelRatio||1,W=cv2.clientWidth;if(!W)return;if(cv2.width!==Math.round(W*dpr)){cv2.width=cv2.height=Math.round(W*dpr)}
    const x=cv2.getContext('2d'),s=W-2*M;x.setTransform(dpr,0,0,dpr,0,0);x.clearRect(0,0,W,W);
    const h=!one&&fxcHist();if(h){x.fillStyle=fxcCss('--fx-hist');x.beginPath();x.moveTo(M,M+s);for(let i=0;i<256;i++)x.lineTo(M+i/255*s,M+s-h[ui.ch][i]*s*.9);x.lineTo(M+s,M+s);x.fill()}
    x.strokeStyle=fxcCss('--fx-grid');x.lineWidth=1;x.beginPath();for(let i=0;i<=4;i++){const q=Math.round(M+i/4*s)+.5;x.moveTo(q,M);x.lineTo(q,M+s);x.moveTo(M,q);x.lineTo(M+s,q)}x.moveTo(M,M+s);x.lineTo(M+s,M);x.stroke();
    const v=ctx.get();for(const [id] of [...(one?[]:FXC_CH.filter(c=>c[0]!==ui.ch)),FXC_CH.find(c=>c[0]===ui.ch)]){const a=v[id].filter((p,i)=>!(id===ui.ch&&i===ghost)),f=fxcSpline(a),act=id===ui.ch;
      x.strokeStyle=fxcCss('--fx-ch-'+(id==='master'?'m':id));x.globalAlpha=act?1:.35;x.lineWidth=act?1.5:1;x.beginPath();
      for(let i=0;i<=s;i+=1){const yy=clamp(f(i/s),0,1);i?x.lineTo(M+i,M+(1-yy)*s):x.moveTo(M,M+(1-yy)*s)}x.stroke();x.globalAlpha=1;
      if(act)v[id].forEach((p,i)=>{const [px,py]=toPx(p[0],p[1],{s});x.globalAlpha=i===ghost?.3:1;x.fillStyle=i===ui.sel?fxcCss('--accent'):fxcCss('--surface');x.strokeStyle=fxcCss('--fx-ch-'+(id==='master'?'m':id));
        x.beginPath();x.rect(Math.round(px)-3.5,Math.round(py)-3.5,7,7);x.fill();x.stroke();x.globalAlpha=1})}
    for(const b of chips.children){b.setAttribute('aria-pressed',String(b.dataset.ch===ui.ch));const a=v[b.dataset.ch];b.classList.toggle('mod',!(a.length===2&&a[0][0]===0&&a[0][1]===0&&a[1][0]===1&&a[1][1]===1))}
    fIn.upd();fOut.upd()}
  cv2.addEventListener('pointerdown',ev=>{if(ev.button!==0)return;const g=geo(),[mx,my]=fromEv(ev,g),hit=parseFloat(fxcCss('--fx-hit'))||8,p=pts();
    let i=p.findIndex(q=>{const [a,b]=toPx(q[0],q[1],g);return Math.hypot(a-(ev.clientX-g.r.left),b-(ev.clientY-g.r.top))<=hit});
    ctx.begin();const v0=fxcClone(ctx.get());
    if(i<0){const x0=clamp(mx,0,1),a=v0[ui.ch];if(a.some(q=>Math.abs(q[0]-x0)<.008)){ctx.commit();return}
      const v=fxcClone(v0);v[ui.ch].push([x0,clamp(my,0,1)]);v[ui.ch].sort((a,b)=>a[0]-b[0]);i=v[ui.ch].findIndex(q=>q[0]===x0);ctx.set(v)}
    ui.sel=i;draw();const n=ctx.get()[ui.ch].length;
    fxcDrag(ev,e2=>{const [x2,y2]=fromEv(e2,g),a=ctx.get()[ui.ch],lo=i>0?a[i-1][0]+.004:0,hi=i<a.length-1?a[i+1][0]-.004:1;
        const off=n>2&&(x2<-.12||x2>1.12||y2<-.12||y2>1.12);ghost=off?i:-1;ctx.set(setPt(i,clamp(x2,lo,hi),clamp(y2,0,1)));draw()},
      ok=>{if(!ok){ghost=-1;ctx.set(v0);ctx.commit();draw();return}
        if(ghost>=0){const v=fxcClone(ctx.get());v[ui.ch].splice(ghost,1);ghost=-1;ui.sel=-1;ctx.set(v)}ctx.commit();draw()})});
  cv2.addEventListener('contextmenu',ev=>{const g=geo(),hit=parseFloat(fxcCss('--fx-hit'))||8,p=pts();
    const i=p.findIndex(q=>{const [a,b]=toPx(q[0],q[1],g);return Math.hypot(a-(ev.clientX-g.r.left),b-(ev.clientY-g.r.top))<=hit});
    const resetCh=()=>{const v=fxcClone(ctx.get());v[ui.ch]=FXC_CURVE_ID()[ui.ch];ui.sel=-1;ctx.change(v);draw()};
    ctx.own=[{label:'Delete point',disabled:i<0||p.length<=2,action:()=>{const v=fxcClone(ctx.get());v[ui.ch].splice(i,1);ui.sel=-1;ctx.change(v);draw()}},...(one?[]:[{label:'Reset channel',action:resetCh}])]}); // the rest of the menu is the same as on every value (paramMenu)
  cv2.addEventListener('pointerenter',()=>{hoverReset=()=>{const v=fxcClone(ctx.get());v[ui.ch]=FXC_CURVE_ID()[ui.ch];ui.sel=-1;ctx.change(v);draw()}});
  new ResizeObserver(()=>draw()).observe(cv2);
  return {el:wrap,update:draw,wide:true}};

CONTROLS.ramp=function(ctx){const ui=fxcUiOf(ctx),wrap=el('div','fxramp');
  const strip=el('div','fxr-strip'),stops=el('div','fxr-stops'),row=el('div','fxc-bar');
  const sw=el('button','fxr-swatch');sw.setAttribute('aria-label','Stop colour');sw.dataset.tip='Stop colour';
  const fPos=fxcField('Pos',()=>{const s=ctx.get().stops[ui.sel];return s?Math.round(s.p*1000)/10:null},n=>{const v=fxcClone(ctx.get());v.stops[ui.sel].p=n/100;ctx.change(v)},100);
  row.append(fPos.el,sw);wrap.append(strip,stops,row);
  const interp=()=>fxcInterp(ctx);
  function draw(){const v=ctx.get(),s=[...v.stops].sort((a,b)=>a.p-b.p),ip=interp();
    strip.style.background=ip==='linear'?`linear-gradient(90deg,${s.map(o=>o.c+' '+(o.p*100)+'%').join(',')})`:
      `linear-gradient(90deg,${Array.from({length:65},(_,i)=>fxcToHex(fxcRampAt(v.stops,ip,i/64))+' '+(i/64*100)+'%').join(',')})`;
    while(stops.children.length<v.stops.length)stops.append(el('i','fxr-stop'));while(stops.children.length>v.stops.length)stops.lastChild.remove();
    v.stops.forEach((o,i)=>{const h=stops.children[i];h.style.left=(o.p*100)+'%';h.style.background=o.c;h.classList.toggle('sel',i===ui.sel);h.classList.toggle('gone',i===ghost);h.dataset.i=i});
    const so=v.stops[ui.sel];sw.disabled=!so;sw.style.background=so?so.c:'';fPos.upd()}
  let ghost=-1;
  const pickColor=i=>{const v0=fxcClone(ctx.get());ctx.begin();CreatePicker.open({anchor:sw,hex:v0.stops[i].c.replace('#',''),
    onChange:hex=>{const v=fxcClone(ctx.get());v.stops[i].c='#'+hex.replace('#','').toUpperCase();ctx.set(v);draw()},
    onClose:commit=>{if(!commit)ctx.set(v0);ctx.commit();draw()}})};
  sw.addEventListener('pointerdown',ev=>ev.stopPropagation());sw.addEventListener('click',ev=>{ev.stopPropagation();if(ui.sel>=0)pickColor(ui.sel)});
  // press on the strip = a new stop there (its colour = the ramp's colour at that spot); press a stop = pick + drag it; drag it away = remove
  const startDrag=(ev,i,v0)=>{const r=strip.getBoundingClientRect(),n=ctx.get().stops.length;
    fxcDrag(ev,e2=>{const t=clamp((e2.clientX-r.left)/r.width,0,1),off=n>1&&Math.abs(e2.clientY-(r.top+r.height))>40;ghost=off?i:-1;
        const v=fxcClone(ctx.get());v.stops[i].p=t;ctx.set(v);draw()},
      ok=>{if(!ok){ghost=-1;ctx.set(v0);ctx.commit();draw();return}
        if(ghost>=0){const v=fxcClone(ctx.get());v.stops.splice(ghost,1);ghost=-1;ui.sel=-1;ctx.set(v)}ctx.commit();draw()})};
  strip.addEventListener('pointerdown',ev=>{if(ev.button!==0)return;const r=strip.getBoundingClientRect(),t=clamp((ev.clientX-r.left)/r.width,0,1),v0=fxcClone(ctx.get());
    ctx.begin();const v=fxcClone(v0);v.stops.push({p:t,c:fxcToHex(fxcRampAt(v0.stops,interp(),t))});ui.sel=v.stops.length-1;ctx.set(v);draw();startDrag(ev,ui.sel,v0)});
  let lastDown={i:-1,t:0};
  stops.addEventListener('pointerdown',ev=>{const h=ev.target.closest('.fxr-stop');if(!h||ev.button!==0)return;const i=+h.dataset.i,now=performance.now();
    if(lastDown.i===i&&now-lastDown.t<350){ev.preventDefault();ev.stopPropagation();lastDown={i:-1,t:0};pickColor(i);return} // double-click a stop = its colour
    lastDown={i,t:now};ui.sel=i;ctx.begin();draw();startDrag(ev,i,fxcClone(ctx.get()))});
  const menu=(ev,i)=>{const v=ctx.get();
    ctx.own=[{label:'Delete stop',disabled:i<0||v.stops.length<=1,action:()=>{const w=fxcClone(v);w.stops.splice(i,1);ui.sel=-1;ctx.change(w);draw()}},
      {label:'Stop colour…',disabled:i<0,action:()=>{ui.sel=i;draw();pickColor(i)}},'sep',
      {label:'Flip',action:()=>{const w=fxcClone(v);w.stops.forEach(o=>o.p=1-o.p);ctx.change(w);draw()}},
      {label:'Distribute evenly',disabled:v.stops.length<3,action:()=>{const w=fxcClone(v),o=[...w.stops].sort((a,b)=>a.p-b.p);o.forEach((s,k)=>s.p=k/(o.length-1));ctx.change(w);draw()}},
      ]};
  strip.addEventListener('contextmenu',ev=>menu(ev,-1));stops.addEventListener('contextmenu',ev=>{const h=ev.target.closest('.fxr-stop');menu(ev,h?+h.dataset.i:-1)});
  return {el:wrap,update:draw,wide:true}};

// a curve or a ramp where there is no room for it (a timeline row): a small picture of it; a click opens the real control under it
let fxcBox=null;
function fxcMini(ctx){const b=el('button','fxc-mini'),cv2=document.createElement('canvas');b.setAttribute('aria-label',ctx.label);b.append(cv2);let was='';
  const update=()=>{b.classList.toggle('k',!!ctx.kg&&keyAt(sel,ctx.kg,T));const v=ctx.get(),ip=fxcInterp(ctx),k=JSON.stringify([v,ip]);if(k===was)return;was=k;const W=cv2.width=96,H=cv2.height=24,x=cv2.getContext('2d');
    if(v.stops){for(let i=0;i<W;i++){x.fillStyle=fxcToHex(fxcRampAt(v.stops,ip,i/(W-1)));x.fillRect(i,0,1,H)}return}
    for(const id of ctx.p.single?['master']:['b','g','r','master']){const f=fxcSpline(v[id]);x.strokeStyle=fxcCss('--fx-ch-'+(id==='master'?'m':id));x.lineWidth=2;x.beginPath();for(let i=0;i<W;i++)x.lineTo(i,2+(1-clamp(f(i/(W-1)),0,1))*(H-4));x.stroke()}};
  b.addEventListener('click',ev=>{ev.stopPropagation();fxcBox?.close();const box=el('div','menu c-menu fxc-pop'),c=CONTROLS[ctx.p.type](ctx);box.append(c.el);document.body.append(box);tlLive.push(c.update);
    const r=b.getBoundingClientRect(),h=box.offsetHeight;box.style.left=Math.max(8,Math.min(r.left,innerWidth-box.offsetWidth-8))+'px';box.style.top=Math.max(8,r.bottom+4+h>innerHeight-8?r.top-4-h:r.bottom+4)+'px';c.update();
    c.el.addEventListener('contextmenu',e=>{e.preventDefault();e.stopPropagation();paramMenu(e.clientX,e.clientY,ctx)});
    const out=e=>{if(!box.contains(e.target)&&!e.target.closest('.menu,.c-picker'))me.close()},esc=e=>{if(e.key==='Escape'){e.stopPropagation();me.close()}},me=fxcBox={close(){box.remove();removeEventListener('pointerdown',out,true);removeEventListener('keydown',esc,true);if(fxcBox===me)fxcBox=null}};
    setTimeout(()=>{addEventListener('pointerdown',out,true);addEventListener('keydown',esc,true)},0)});
  b.addEventListener('contextmenu',e=>{e.preventDefault();e.stopPropagation();paramMenu(e.clientX,e.clientY,ctx)});
  return {el:b,update}}
