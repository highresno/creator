// ---------- Text layer 2/3: the Text Animator (Magnus 2026-12-21) ----------
// A Text Animator = values + a timing. The timing gives every unit (character, word, line, all) a weight: 0 = the text as
// it is, 1 = the full change. Position, rotation, tracking, blur add; scale multiplies; colour, opacity and font axes blend.
// It works on the letters BEFORE the layer has a picture, so it has Mix but no Blend (Magnus: "best on everything").
// It lives in L.effects like an effect (own row in Properties, mute, solo, rename, keys, drivers, undo) but has no
// renderer: text.js applies all of a layer's animators, top to bottom, when it draws the letters.
// A new animator is empty; values are added one by one (v.on) and only those show.

const txaNum=(id,unit,def,o={})=>({id,type:'number',unit,default:def,min:-1e5,lo:0,softMax:100,hardMax:1e5,curve:'linear',step:.1,drag:.5,snap:5,decimals:1,ruler:false,...o});
const TXA_PCT={min:0,softMax:100,hardMax:100,ruler:true,decimals:0};
// the values an animator can hold: n = name in the list, p = its params, start = what it begins with so you see it at once
const TXA_VALS=[
  {id:'pos',n:'Position',p:[txaNum('a_x','px',0,{drag:1,snap:10}),txaNum('a_y','px',0,{drag:1,snap:10})],start:(v,s)=>({a_y:Math.round(s.size*.6)})},
  {id:'scale',n:'Scale',p:[txaNum('a_sx','%',100),txaNum('a_sy','%',100)],start:()=>({a_sx:0,a_sy:0})},
  {id:'rot',n:'Rotation',p:[txaNum('a_rot','°',0,{snap:15})],start:()=>({a_rot:45})},
  {id:'skew',n:'Skew',p:[txaNum('a_skew','°',0,{min:-85,hardMax:85})],start:()=>({a_skew:30})},
  {id:'op',n:'Opacity',p:[txaNum('a_op','%',100,TXA_PCT)],start:()=>({a_op:0})},
  {id:'blur',n:'Blur',p:[txaNum('a_blur','px',0,{min:0,softMax:200,hardMax:1000})],start:(v,s)=>({a_blur:Math.round(s.size*.2)})},
  {id:'clip',n:'Clip to own box',p:[{id:'a_clip',type:'bool',default:true}],start:()=>({a_clip:true})},
  {id:'fill',n:'Fill colour',p:[{id:'a_fill',type:'color',default:'#B9A5F6'}],start:()=>({a_fill:'#B9A5F6'})}, // tokens-ok: content colour
  {id:'stroke',n:'Stroke width',p:[txaNum('a_sw','px',0,{min:0,softMax:50,hardMax:1000})],start:(v,s)=>({a_sw:Math.max(2,Math.round(s.size*.03))})},
  {id:'strokec',n:'Stroke colour',p:[{id:'a_stroke',type:'color',default:'#B9A5F6'}],start:()=>({a_stroke:'#B9A5F6'})}, // tokens-ok: content colour
  {id:'track',n:'Tracking',p:[txaNum('a_track','',0,{drag:2,snap:10,decimals:0})],start:()=>({a_track:200})},
  {id:'line',n:'Line height',p:[txaNum('a_line','%',0)],start:()=>({a_line:40})},
];
const TXA_AX='ax:'; // a font axis as a value: on holds 'ax:wght', its param is a_ax_wght
const TXA_TIMING=['stagger','range','wave','wiggle'],TXA_UNITS=['char','word','line','all'],TXA_ORDER=['forward','backward','center','edges','random'];
const TXA_BASE=[
  {id:'timing',type:'enum',default:'stagger',options:TXA_TIMING},
  {id:'dir',type:'enum',default:'in',options:['in','out','inout'],t:'stagger'},
  {id:'unit',type:'enum',default:'char',options:TXA_UNITS},
  {id:'order',type:'enum',default:'forward',options:TXA_ORDER},
  txaNum('delay','f',2,{min:0,softMax:20,hardMax:1e4,drag:.1,snap:1,t:'stagger'}),
  {id:'spread',type:'enum',default:'each',options:['each','total'],t:'stagger'},
  txaNum('dur','f',15,{min:0,softMax:60,hardMax:1e4,drag:.2,snap:5,t:'stagger'}),
  txaNum('offset','f',0,{drag:.2,snap:5,t:'stagger'}),
  {id:'ease',type:'enum',default:'out',options:['linear','out','in','both','overshoot','spring','bounce'],t:'stagger'},
  txaNum('ease_amt','%',50,{...TXA_PCT,t:'stagger'}),
  txaNum('start','%',0,{...TXA_PCT,t:'range',decimals:1}),txaNum('end','%',100,{...TXA_PCT,t:'range',decimals:1}),txaNum('roffset','%',0,{t:'range',min:-1000,hardMax:1000}),txaNum('soft','%',0,{...TXA_PCT,t:'range'}),
  txaNum('speed','/s',1,{min:-100,hardMax:100,drag:.02,snap:.5,decimals:2,step:.01,t:'wave wiggle'}),
  txaNum('wlen','',8,{min:.1,hardMax:1e4,drag:.05,snap:1,t:'wave'}),txaNum('phase','°',0,{snap:15,t:'wave'}),
  txaNum('seed','',1,{min:0,hardMax:9999,drag:.1,snap:1,step:1,decimals:0,t:'seed'}),
  txaNum('anch_x','%',50,{min:-1e4,hardMax:1e4,t:'anchor'}),txaNum('anch_y','%',50,{min:-1e4,hardMax:1e4,t:'anchor'}),
  {id:'keep',type:'bool',default:false,t:'keep'},
];
const TXA_MIX={id:'amount',type:'number',unit:'%',default:100,min:0,softMax:100,hardMax:100,curve:'linear',step:.1,drag:.5,snap:5,decimals:0};
EFFECTS.text_animator={version:1,category:'text',kind:'text',main:null,noShell:true,aliases:['text','animate','letters','characters','words','type on','typewriter','stagger','reveal','title'],
  params:[...TXA_BASE,...TXA_VALS.flatMap(x=>x.p),TXA_MIX],needs:L=>L&&L.kind==='Text'?null:'Select a text layer first',added:e=>txaAddDrop(e),body:txaBody};
Object.assign(LABELS,{'effect.text_animator':'Text Animator','category.text':'Text','param.timing':'Timing','param.dir':'Plays','param.unit':'Unit','param.order':'Order','param.delay':'Delay','param.spread':'Delay is','param.dur':'Duration','param.offset':'Offset',
  'param.ease':'Curve','param.ease_amt':'Strength','param.start':'Start','param.end':'End','param.roffset':'Offset','param.soft':'Softness','param.speed':'Speed','param.wlen':'Length','param.phase':'Phase','param.seed':'Seed','param.anch_x':'Anchor X','param.anch_y':'Anchor Y','param.keep':'Keep spacing',
  'param.a_x':'Position X','param.a_y':'Position Y','param.a_sx':'Scale width','param.a_sy':'Scale height','param.a_rot':'Rotation','param.a_skew':'Skew','param.a_op':'Opacity','param.a_blur':'Blur','param.a_clip':'Clip to own box','param.a_fill':'Fill colour','param.a_sw':'Stroke width','param.a_stroke':'Stroke colour','param.a_track':'Tracking','param.a_line':'Line height',
  'enum.timing.stagger':'Stagger','enum.timing.range':'Range','enum.timing.wave':'Wave','enum.timing.wiggle':'Wiggle','enum.dir.in':'In','enum.dir.out':'Out','enum.dir.inout':'In and out','enum.unit.char':'Character','enum.unit.word':'Word','enum.unit.line':'Line','enum.unit.all':'All',
  'enum.order.forward':'Forward','enum.order.backward':'Backward','enum.order.center':'Centre out','enum.order.edges':'Edges in','enum.order.random':'Random','enum.spread.each':'Per unit','enum.spread.total':'Total',
  'enum.ease.linear':'Linear','enum.ease.out':'Ease out','enum.ease.in':'Ease in','enum.ease.both':'Ease in and out','enum.ease.overshoot':'Overshoot','enum.ease.spring':'Spring','enum.ease.bounce':'Bounce'});

// ---------- which params an animator shows (Properties, timeline rows, keys, drivers all ask this) ----------
const txaHas=(e,id)=>(e.values.on||[]).includes(id);
const txaAxes=e=>(e.values.on||[]).filter(x=>x.startsWith(TXA_AX)).map(x=>x.slice(3));
const txaTurns=e=>['scale','rot','skew'].some(x=>txaHas(e,x));
function txaAxParam(tag,F){const a=F&&F.axes.find(x=>x.tag===tag),id='a_ax_'+tag;LABELS['param.'+id]=a?a.name:tag;
  return txaNum(id,'',a?a.max:0,{min:a?a.min:-1e5,lo:a?a.min:0,softMax:a?a.max:1000,hardMax:a?a.max:1e5,ruler:!!a,drag:a?Math.max(.01,(a.max-a.min)/400):1,snap:a&&a.max-a.min>=100?50:1,decimals:a&&a.max-a.min<20?1:0,off:!a})}
function txaParams(e){const v=e.values,t=v.timing,L=typeof COMPS!=='undefined'?layers.find(x=>(x.effects||[]).includes(e)):null,F=L&&txLayerFont(L);
  const show=p=>!p.t||p.t.split(' ').includes(t)||(p.t==='seed'&&(v.order==='random'||t==='wiggle'))||(p.t==='anchor'&&txaTurns(e))||(p.t==='keep'&&(txaAxes(e).length>0));
  return [...TXA_BASE.filter(show),...TXA_VALS.filter(x=>txaHas(e,x.id)).flatMap(x=>x.p),...txaAxes(e).map(tag=>txaAxParam(tag,F)),TXA_MIX]}

// ---------- the weight ----------
const txaHash=(a,b)=>{let h=Math.imul(a|0,374761393)^Math.imul(b|0,668265263);h=Math.imul(h^(h>>>13),1274126177);return ((h^(h>>>16))>>>0)/4294967296};
const txaNoise=(i,t,seed)=>{const n=Math.floor(t),f=t-n,s=f*f*(3-2*f),r=k=>txaHash(i*131+seed*7919,k)*2-1;return r(n)+(r(n+1)-r(n))*s};
function txaEase(kind,t,amt){t=clamp(t,0,1);const s=(amt??50)/100,p=1+s*4;
  if(kind==='out')return 1-Math.pow(1-t,p);if(kind==='in')return Math.pow(t,p);if(kind==='both')return t<.5?.5*Math.pow(2*t,p):1-.5*Math.pow(2-2*t,p);
  if(kind==='overshoot'){const c=s*3.4;return 1+(c+1)*Math.pow(t-1,3)+c*Math.pow(t-1,2)}
  if(kind==='spring')return t>=1?1:1-Math.exp(-5*t)*Math.cos((1+s*3)*2*Math.PI*t)*(1-t);
  if(kind==='bounce'){const b=x=>{const n=7.5625,d=2.75;return x<1/d?n*x*x:x<2/d?n*(x-=1.5/d)*x+.75:x<2.5/d?n*(x-=2.25/d)*x+.9375:n*(x-=2.625/d)*x+.984375};return 1-(1-b(t))*Math.min(1,s*2)}
  return t}
// the place of unit i of n in the order: rank 0 goes first; m = how many ranks there are
function txaRanks(order,n,seed){const r=[],c=(n-1)/2;for(let i=0;i<n;i++)r.push(order==='backward'?n-1-i:order==='center'?Math.floor(Math.abs(i-c)+.01):order==='edges'?Math.floor(c+.01)-Math.floor(Math.abs(i-c)+.01):i);
  if(order==='random'){for(let i=n-1;i>0;i--){const j=Math.floor(txaHash(i,seed+11)*(i+1));[r[i],r[j]]=[r[j],r[i]]}}
  return {r,m:Math.max(1,...r.map(x=>x+1))}}
// f = the frame, a/b = the layer's in and out. Returns w(unit, channel): only Wiggle differs per value (x and y wander apart)
// Wave and Wiggle swing both ways for what moves; colours, opacity, blur, stroke and font axes swing between the text and the value
function txaWeights(v,n,f,a,b,fps){const w=txaWeight(v,n,f,a,b,fps),mix=(v.amount??100)/100;
  return v.timing==='wave'||v.timing==='wiggle'?(i,ch=0)=>(ch>5&&ch<10)||ch===22?(w(i,ch)+mix)/2:w(i,ch):w}
function txaWeight(v,n,f,a,b,fps){const {r,m}=txaRanks(v.order,n,v.seed||0),mix=(v.amount??100)/100;
  if(v.timing==='range'){const o=(v.roffset||0)/100,sf=Math.max((v.soft||0)/100,1/n),at=x=>x*(1+sf)-sf/2,s0=Math.min(v.start,v.end)/100+o,e0=Math.max(v.start,v.end)/100+o;
    return i=>{const x=(r[i]+.5)/m;return mix*Math.min(clamp((x-at(s0))/sf+.5,0,1),clamp((at(e0)-x)/sf+.5,0,1))}}
  if(v.timing==='wave')return i=>mix*Math.sin(2*Math.PI*((f-a)/fps*v.speed-r[i]/Math.max(.1,v.wlen)+(v.phase||0)/360));
  if(v.timing==='wiggle')return (i,ch=0)=>mix*txaNoise(r[i]*7+ch,(f-a)/fps*v.speed+txaHash(r[i],v.seed+3)*10,v.seed||0);
  const D=v.spread==='total'?(m>1?v.delay/(m-1):0):v.delay,dur=Math.max(.0001,v.dur),all=(m-1)*D+dur,E=t=>txaEase(v.ease,t,v.ease_amt);
  return i=>{let w=0;if(v.dir!=='out')w=1-E((f-a-(v.offset||0)-r[i]*D)/dur);
    if(v.dir!=='in'){const p=(f-(b-1-all-(v.offset||0))-r[i]*D)/dur;const q=1-E(1-clamp(p,0,1));w=Math.abs(q)>Math.abs(w)?q:w}return mix*w}}
// which unit each item belongs to, and the box of every unit (its anchor sits in it: 0 % = left / top of the capitals, 100 % = right / baseline)
function txaUnits(L,unit){const of=new Map(),us=[];let cur=null,word=false;
  const add=(it,neu)=>{if(neu||!cur){cur={items:[]};us.push(cur)}cur.items.push(it);of.set(it,us.length-1)};
  for(const l of L.lines){if(unit==='line')cur=null;if(unit==='word')word=false;
    for(const it of l.items){if(it.nl)continue;if(it.sp){word=false;if(unit==='char'||unit==='word')continue;add(it,false);continue}
      if(unit==='char')add(it,true);else if(unit==='word'){add(it,!word);word=true}else add(it,false)}}
  return {of,us}}
function txaBoxes(us){for(const u of us){u.x0=Infinity;u.x1=-Infinity;u.y0=Infinity;u.y1=-Infinity;for(const o of u.items){u.x0=Math.min(u.x0,o.x);u.x1=Math.max(u.x1,o.x+o.adv-o.trk);u.y0=Math.min(u.y0,o.ln.y-o.ln.cap);u.y1=Math.max(u.y1,o.ln.y)}}}

// ---------- all animators on a layout: every item gets it.fx = {m, op, blur, fill, stroke, sw, clip, at} ----------
const txaMix=(a,b,w)=>{const A=fxcHex(a),B=fxcHex(b);w=clamp(w,0,1);return fxcToHex(A.map((x,i)=>x+(B[i]-x)*w))};
function txAnimate(v,Lay,anims,f,a,b,fps){
  for(const it of Lay.items){it.adv=it.adv0;it.at2=null;it.dx=0;it.fx=null}
  const run=anims.map(e=>{const U=txaUnits(Lay,e.values.unit);return {v:e.values,e,U,w:U.us.length?txaWeights(e.values,U.us.length,f,a,b,fps):()=>0}});
  // 1. what moves the neighbours: tracking and font axes (line breaks stay as they are)
  const ty=new Map();let flow=false;
  for(const R of run){const {v:q,U,w}=R,ax=txaAxes(R.e);
    if(txaHas(R.e,'track')&&q.a_track){flow=true;for(const [it,u] of U.of)it.adv+=q.a_track/1000*it.size*w(u,20)}
    if(txaHas(R.e,'line')&&q.a_line){let d=0;Lay.lines.forEach((l,i)=>{const o=l.items.find(x=>U.of.has(x));if(i&&o)d+=q.a_line/100*l.size*w(U.of.get(o),21);ty.set(l,(ty.get(l)||0)+d)})}
    if(ax.length)for(const [it,u] of U.of){if(it.sys||it.nl)continue;const k=w(u,22);if(!k)continue;const at={...(it.at2||it.at)};let ch=false;
      for(const tag of ax){const A=it.F.axes.find(x=>x.tag===tag),to=q['a_ax_'+tag];if(!A||to===undefined)continue;const from=at[tag]??A.def;at[tag]=clamp(from+(to-from)*k,A.min,A.max);ch=true}
      if(!ch)continue;const key=txAxKey(it.F,at),em=at=>it.gl.reduce((s,g)=>s+txAdv(it.F,g.id,at.at,at.key),0),was=em({at:it.at2||it.at,key:it.key2||it.key}),now=em({at,key}),d=(now-was)*it.px;
      if(q.keep)it.dx-=d/2;else{it.adv+=d;flow=true}it.at2=at;it.key2=key}}
  if(flow||Lay.moved){txFlow(v,Lay);Lay.moved=flow}
  // 2. every letter's own transform and look, animator by animator (a later one moves what the earlier ones made)
  for(const it of Lay.items)if(!it.nl)it.fx={m:[1,0,0,1,0,ty.get(it.ln)||0],op:1,blur:0,fill:it.st.fill,stroke:it.st.stroke,sw:it.st.stroke_w||0,clip:null};
  for(const R of run){const {v:q,U,w,e}=R,h=id=>txaHas(e,id);txaBoxes(U.us);
    for(const [it,u] of U.of){const F=it.fx,B=U.us[u];if(!F)continue;
      const ax=B.x0+(B.x1-B.x0)*q.anch_x/100,ay=B.y0+(B.y1-B.y0)*q.anch_y/100;let M=[1,0,0,1,0,0];
      if(h('scale')){M[0]=1+(q.a_sx/100-1)*w(u,2);M[3]=1+(q.a_sy/100-1)*w(u,q.a_sx===q.a_sy?2:3)}
      if(h('skew')){const t=Math.tan(clamp(q.a_skew*w(u,5),-89,89)*D2R);M=lyMul([1,0,-t,1,0,0],M)}
      if(h('rot')){const r=q.a_rot*w(u,4)*D2R,c=Math.cos(r),s=Math.sin(r);M=lyMul([c,s,-s,c,0,0],M)}
      M=lyMul([1,0,0,1,ax,ay],lyMul(M,[1,0,0,1,-ax,-ay]));if(h('pos')){M[4]+=q.a_x*w(u,0);M[5]+=q.a_y*w(u,1)}
      F.m=lyMul(M,F.m);
      if(h('op'))F.op*=clamp(1+(q.a_op/100-1)*w(u,6),0,1);if(h('blur'))F.blur+=Math.max(0,q.a_blur*w(u,7));
      if(h('fill'))F.fill=txaMix(F.fill,q.a_fill,w(u,8));if(h('strokec'))F.stroke=txaMix(F.stroke,q.a_stroke,w(u,8));if(h('stroke'))F.sw=Math.max(0,F.sw+(q.a_sw-F.sw)*w(u,9));
      if(h('clip')&&q.a_clip){const l=it.ln,l2=B.items[B.items.length-1].ln,pad=l.size*.06;F.clip=[B.x0-pad,l.y-l.asc,B.x1+pad,l2.y+l2.desc]}}}}
const txaTimed=e=>e.values.timing!=='range'; // its look depends on the frame, not only on its (keyed) values

// ---------- adding and removing values ----------
function txaChoices(L){const F=txLayerFont(L);return [...TXA_VALS.map(x=>({id:x.id,n:x.n})),...(F?F.axes:[]).map(a=>({id:TXA_AX+a.tag,n:a.name}))]}
function txaAdd(e,id){const L=sel;if(txaHas(e,id))return;const s=txValues(L);
  pChange('add '+(txaChoices(L).find(x=>x.id===id)||{n:id}).n.toLowerCase(),()=>{const e2=L.effects.find(x=>x.uid===e.uid);e2.values.on=[...(e2.values.on||[]),id];
    if(id.startsWith(TXA_AX)){const a=txLayerFont(L).axes.find(x=>x.tag===id.slice(3)),now=s['ax_'+a.tag]??a.def;e2.values['a_ax_'+a.tag]=a.max-now>=now-a.min?a.max:a.min} // the far end: it shows at once
    else Object.assign(e2.values,TXA_VALS.find(x=>x.id===id).start(e2.values,s))},true);if(typeof tlRender==='function')tlRender(true)}
function txaDrop(e,id){pChange('remove value',()=>{e.values.on=e.values.on.filter(x=>x!==id);
    const pids=id.startsWith(TXA_AX)?['a_ax_'+id.slice(3)]:TXA_VALS.find(x=>x.id===id).p.map(p=>p.id);if(sel.keys){for(const p of pids)delete sel.keys['fx.'+e.uid+'.'+p];if(!Object.keys(sel.keys).length)sel.keys=null}},true);if(typeof tlRender==='function')tlRender(true)}
// from search: the value goes on the picked animator, else on a new one
function txaCommand(id){if(!sel||sel.kind!=='Text'){toast('Select a text layer first');return}
  if(id.startsWith(TXA_AX)&&!txaChoices(sel).some(x=>x.id===id)){toast('This font has no '+id.slice(3)+' axis');return}
  let e=findFx(P.selected);if(!e||e.effect!=='text_animator'||txaHas(e,id)){e=newInstance('text_animator');pChange('add Text Animator',()=>{sel.effects.push(e);P.selected=e.uid;sel.fxExp=e.uid},true)}
  txaAdd(e,id)}
function txaAddDrop(e){requestAnimationFrame(()=>{const b=document.querySelector('#props .fx[data-uid="'+e.uid+'"] .txadd');if(!b)return;const r=b.getBoundingClientRect();
  txDrop(r.left,r.bottom+4,r.width,txaChoices(sel).filter(x=>!txaHas(findFx(e.uid)||e,x.id)).map(x=>({label:x.n,run:()=>txaAdd(findFx(e.uid),x.id)})),{label:'Search values'})})}
function txaBody(e,box){const ps=txaParams(e),row=p=>{const r=paramRow(e,p);if(p.off)r.classList.add('txoff');return r};
  const vals=ps.filter(p=>p.id.startsWith('a_'));
  for(const p of vals){const r=row(p),id=p.id.startsWith('a_ax_')?TXA_AX+p.id.slice(5):TXA_VALS.find(x=>x.p.includes(p)).id;r.dataset.txv=id;
    r.addEventListener('contextmenu',ev=>{txaMenuFor={e,id}},true);box.append(r)}
  const add=el('button','txadd');add.innerHTML=ICON.plus+'<span>Add value</span>';add.addEventListener('click',()=>txaAddDrop(e));box.append(add,el('div','rowgap'));
  for(const p of ps)if(!p.id.startsWith('a_')&&p!==TXA_MIX)box.append(row(p));
  box.append(el('div','rowgap'),paramRow(e,TXA_MIX))}
let txaMenuFor=null; // the value row whose right-click menu is opening: it gets Remove value
const txaMenuItems=()=>{const m=txaMenuFor;txaMenuFor=null;return m?['sep',{label:'Remove value',action:()=>txaDrop(findFx(m.e.uid)||m.e,m.id)}]:[]};
