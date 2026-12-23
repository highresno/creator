// ---------- expressions: a value animated with code (Magnus 2026-12-21, thread "Choose expression language for animation") ----------
// An expression sits on a value ROW (the same groups as keyframes: position, scale, ..., 'fx.<uid>.<param>').
// L.exp = {group: {src, on}}. Objects in it are replaced, never changed in place, so undo keeps the old ones.
// The layer always holds the values WITHOUT the expression (typed or from keyframes; `value` in the code), so every edit,
// key and undo works on those. The result is only put on the layer while a frame is drawn (exSwapIn / exSwapOut); fields,
// the viewer's handles and drivers ask for it (exVals, exView). Same frame in = same value out: random is seeded, no clock.
var exReady=false,exIn=false,exMemo=new Map(),exErr=new Map(),exProg=new Map(),exBusy=new Set();
var exGroupOf=k=>k.startsWith('fx.')?k:Object.keys(KGROUPS).find(g=>!g.startsWith('fx.')&&KGROUPS[g].includes(k))||null;
var exKeysOf=g=>g.startsWith('fx.')?[g]:KGROUPS[g]||[]; // the driver addresses (layers.js) of a group's values
var exOf=(L,g)=>L&&L.exp&&L.exp[g]||null;
var exOn=(L,g)=>{const x=exOf(L,g);return !!x&&x.on!==false};
function exPut(L,g,x){const n={...(L.exp||{})};if(x)n[g]=x;else delete n[g];L.exp=Object.keys(n).length?n:null;exMemo.clear()}
var exKeys=(L,g)=>L.keys&&L.keys[L.ng?g.slice(3):g]; // a graph names its keys without the fx. (nodekeys.js)
var exProgOf=src=>{let p=exProg.get(src);if(!p){try{p={run:xlCompile(src)}}catch(e){p={err:e instanceof XlErr?e.message:'Error'}}if(exProg.size>300)exProg.clear();exProg.set(src,p)}return p};

// ---------- values of a group, as shown (scale and opacity in %) ----------
// without the expression at frame f: keyframes, a driver, or the plain value
function exBase(L,g,f){const a=exKeys(L,g);
  if(a&&a.length&&f!==T){const v=g.startsWith('fx.')?['v']:KGROUPS[g];let A=a[0],B=null,t=0;
    if(f>=a[a.length-1].f)A=a[a.length-1];else if(f>a[0].f){let i=0;while(a[i+1].f<=f)i++;A=a[i];B=a[i+1];t=(f-A.f)/(B.f-A.f)}
    return v.map(p=>{const x=B?A.v[p]+(B.v[p]-A.v[p])*t:A.v[p];return (x||0)*(DRV_PCT[p]?100:1)})}
  return exKeysOf(g).map(k=>{const d=L.drv&&L.drv[k]&&drvOf({u:L.uid,k});if(d){const M=lyByUid(d.u),mg=exGroupOf(d.k);if(M&&mg)return exVals(M,mg,f)[exKeysOf(mg).indexOf(d.k)]}
    const v=drvGet({u:L.uid,k});return typeof v==='number'?v:0})}
// the result at frame f. An error (or a circle) falls back to the values without the expression
// who = the layer a value inside a graph is worked out for
function exVals(L,g,f=T,who=L.ng?ngExLayer(L):null){if(!exOn(L,g))return exBase(L,g,f);
  const id=L.uid+'|'+g+(who?'|'+who.uid:''),mk=id+'|'+f,hit=exMemo.get(mk);if(hit){if(hit.err&&exBusy.size)throw new XlErr(hit.err);return hit.out}
  if(exBusy.has(id+'|'+f)||exBusy.size>60)throw new XlErr('This goes in a circle: '+L.name+' · '+(KLABEL[g]||g));
  const base=exBase(L,g,f),x=exOf(L,g);let out=base,err='';
  exBusy.add(id+'|'+f);
  try{out=exRun(x.src,L,g,f,base,who)}catch(e){if(!(e instanceof XlErr))console.warn(e);err=e instanceof XlErr?e.message:'Error';out=base;
    if(exBusy.size>1){exErr.set(L.uid+'|'+g,err);throw new XlErr(err)}} // the one who asked shows it too
  finally{exBusy.delete(id+'|'+f)}
  if(f===T)exErr.set(L.uid+'|'+g,err);if(exMemo.size>20000)exMemo.clear();exMemo.set(mk,{out,err});return out}
function exRun(src,L,g,f,base,who){const p=exProgOf(src);if(p.err)throw new XlErr(p.err);
  let r=p.run(exGlobals(L,g,f,who));const n=base.length;
  if(r instanceof XlBag||typeof r==='function')throw new XlErr('This is not a number');
  if(r===undefined||r===null)throw new XlErr('The expression gives no value');
  if(!Array.isArray(r))r=Array(n).fill(r);
  if(r.length<n)throw new XlErr('Needs '+n+' values: [x, y]');
  return r.slice(0,n).map((v,i)=>{v=xlVal(v);if(typeof v==='boolean')v=+v;if(typeof v!=='number'||!isFinite(v))throw new XlErr('This is not a number');
    const k=exKeysOf(g)[i];if(k==='op')v=clamp(v,0,100);
    if(g.startsWith('fx.')){const e=fxKInst(L,g),q=e&&fxParams(e).find(q=>q.id===fxKG(g).pid);if(q)v=clamp(v,q.min??-Infinity,q.hardMax??Infinity)}return v})}

// ---------- what the code can say (After Effects names) ----------
var exHash=s=>{let h=2166136261;for(let i=0;i<s.length;i++){h^=s.charCodeAt(i);h=Math.imul(h,16777619)}return h>>>0};
var exRnd=n=>{n=Math.imul(n^n>>>15,2246822519);n=Math.imul(n^n>>>13,3266489917);return ((n^n>>>16)>>>0)/4294967296};
function exNoise(x,seed){const i=Math.floor(x),u=x-i,h=k=>exRnd((seed+Math.imul(k,374761393))|0)*2-1,s=u*u*u*(u*(u*6-15)+10);return h(i)+(h(i+1)-h(i))*s}
var exMap=(v,fn)=>Array.isArray(v)?v.map(fn):fn(v,0);
function exEase(kind){return (t,a,b,c,d)=>{[t,a,b,c,d]=[t,a,b,c,d].map(xlVal);if(c===undefined){c=a;d=b;a=0;b=1}
  let u=b===a?(t<a?0:1):clamp((t-a)/(b-a),0,1);u=kind==='ease'?u*u*(3-2*u):kind==='in'?u*u:kind==='out'?1-(1-u)*(1-u):u;
  if(!Array.isArray(c))return c+(d-c)*u;return c.map((x,i)=>x+((Array.isArray(d)?d[i]:d)-x)*u)}}
var EX_MATH=(()=>{const t={};for(const k of ['abs','acos','asin','atan','atan2','ceil','cos','exp','floor','hypot','log','log10','log2','max','min','pow','round','sign','sin','sqrt','tan','trunc','cbrt'])t[k]=(...a)=>Math[k](...a.map(xlVal));for(const k of ['PI','E','SQRT2','LN2','LN10'])t[k]=Math[k];return t})();
var exSec=f=>f/comp.fps,exFr=t=>+(t*comp.fps).toFixed(6);
// a value of any layer, live: usable as a number or list, with valueAtTime and friends
function exRef(L,g,E,own){const one=v=>v.length===1?v[0]:[...v];
  const at=f=>one(own?exBase(L,g,f):L.ng?exVals(L,g,f,E.who||undefined):exVals(L,g,f)),sp=t=>{const d=.5/comp.fps,a=at(exFr(t-d)),b=at(exFr(t+d));return Array.isArray(a)?a.map((v,i)=>(b[i]-v)/(2*d)):(b-a)/(2*d)},ks=()=>exKeys(L,g)||[];
  const keyBag=(k,i)=>new XlBag('key',{time:exSec(k.f),index:i+1,value:at(k.f)});
  const members={value:xlLive(()=>at(E.f)),valueAtTime:t=>at(exFr(xlVal(t))),velocity:xlLive(()=>sp(exSec(E.f))),velocityAtTime:t=>sp(xlVal(t)),
    speed:xlLive(()=>{const v=sp(exSec(E.f));return Array.isArray(v)?Math.hypot(...v):Math.abs(v)}),numKeys:xlLive(()=>ks().length),
    key:i=>{i=xlVal(i);const k=ks()[i-1];if(!k)throw new XlErr('There is no key '+i);return keyBag(k,i-1)},
    nearestKey:t=>{const a=ks(),f=exFr(xlVal(t));if(!a.length)throw new XlErr('There are no keys');let b=0;a.forEach((k,i)=>{if(Math.abs(k.f-f)<Math.abs(a[b].f-f))b=i});return keyBag(a[b],b)},
    wiggle:(...a)=>exWiggle(L,g,E,at,a),name:KLABEL[g]||g};
  return new XlRef(()=>at(E.f),members)}
function exWiggle(L,g,E,at,a){const [freq=1,amp=0,oct=1,mul=.5,t=exSec(E.f)]=a.map(xlVal),base=at(exFr(t)),seed=exHash(L.uid+g+'~'+E.seed);
  return exMap(base,(v,i)=>{let s=0,A=1,F=freq;for(let o=0;o<clamp(oct,1,10);o++){s+=exNoise(t*F+o*17.3,seed+i*7919+o*104729)*A;A*=mul;F*=2}return v+s*(Array.isArray(amp)?amp[i]||0:amp)})}
function exLoop(L,g,E,out){return (type='cycle',n=0)=>{type=String(xlVal(type)).toLowerCase();n=xlVal(n);const at=f=>{const v=exBase(L,g,f);return v.length===1?v[0]:v},ks=exKeys(L,g)||[],f=E.f;if(ks.length<2)return at(f);
  let a=ks[0].f,b=ks[ks.length-1].f;if(n>0){if(out)a=ks[Math.max(0,ks.length-1-n)].f;else b=ks[Math.min(ks.length-1,n)].f}
  if(out?f<=b:f>=a)return at(f);const len=b-a,d=out?f-b:a-f,i=Math.floor(d/len),r=d-i*len;
  if(type==='continue'){const e=out?b:a,v0=at(e),v1=at(out?e-1:e+1);return exMap(v0,(v,j)=>v+(v-(Array.isArray(v1)?v1[j]:v1))*d)}
  if(type==='pingpong')return at((i%2===0)===out?b-r:a+r);
  const v=at(out?a+r:b-r);if(type==='offset'){const A=at(a),B=at(b),k=(i+1)*(out?1:-1);return exMap(v,(x,j)=>x+((Array.isArray(B)?B[j]:B)-(Array.isArray(A)?A[j]:A))*k)}return v}}
function exFindFx(L,n){n=xlVal(n);const e=typeof n==='number'?L.effects[n-1]:L.effects.find(e=>fxName(e)===n)||L.effects.find(e=>lbl('effect.'+e.effect).toLowerCase()===String(n).toLowerCase());
  if(!e)throw new XlErr('No effect '+n+' on '+L.name);return e}
var exParLabel=p=>p.ngName||lbl('param.'+p.id);
function exLayerBag(L,E){const ref=g=>xlLive(()=>exRef(L,g,E,E.L===L&&E.g===g)),tr={anchorPoint:ref('anchor'),position:ref('position'),scale:ref('scale'),rotation:ref('rotation'),opacity:ref('opacity')};
  return new XlBag(L.name,{...tr,transform:new XlBag('transform',tr),name:L.name,index:xlLive(()=>layers.length-layers.indexOf(L)),width:L.w,height:L.h,inPoint:exSec(L.in),outPoint:exSec(L.out),startTime:exSec(L.in),
    hasParent:!!lyByUid(L.parent),parent:xlLive(()=>{const P=lyByUid(L.parent);if(!P)throw new XlErr(L.name+' has no parent');return exLayerBag(P,E)}),
    ...(L.audio||L.audioOnly?{volume:ref('volume')}:{}),
    effect:n=>{const e=exFindFx(L,n);return m=>{m=xlVal(m);const ps=fxParams(e).filter(p=>p.type==='number'),p=typeof m==='number'?ps[m-1]:ps.find(p=>exParLabel(p).toLowerCase()===String(m).toLowerCase()||p.id===m);
      if(!p)throw new XlErr(fxName(e)+' has no '+m);const g='fx.'+e.uid+'.'+p.id;fxKReg(g,exParLabel(p));return exRef(L,g,E,E.L===L&&E.g===g)}}})}
function exGlobals(L,g,f,who){const E={L,g,f,who:who||(L.ng?null:L),seed:0,timeless:false,n:0},own=exRef(L,g,E,true);
  const rnd=()=>exRnd((exHash(L.uid+g+'~'+E.seed)+Math.imul(E.timeless?0:Math.round(E.f*100),2654435761)+Math.imul(++E.n,40503))|0);
  const range=(r,a)=>{let [x,y]=a.map(xlVal);if(x===undefined)return r();if(y===undefined){y=x;x=exMap(y,()=>0)}return exMap(x,(v,i)=>v+((Array.isArray(y)?y[i]:y)-v)*r())};
  const LB=E.who?exLayerBag(E.who,E):new XlBag('thisLayer',{}),byRef=(n,o)=>{n=xlVal(n);const top=[...layers].reverse(); // 1 = the top layer (AE)
    const M=n instanceof XlBag?top[n.table.index()-1+(xlVal(o)||0)]:typeof n==='number'?top[n-1]:layers.find(l=>l.name===n);if(!M)throw new XlErr('No layer '+(n instanceof XlBag?'there':typeof n==='number'?n:'"'+n+'"'));return exLayerBag(M,E)};
  const len=(a,b)=>{a=xlVal(a);b=xlVal(b);const v=b===undefined?a:exMap(a,(x,i)=>x-(Array.isArray(b)?b[i]:b));return Array.isArray(v)?Math.hypot(...v):Math.abs(v)};
  return {...LB.table,...(L.ng?{node:ngExNode(L.ng,E)}:{}),nodes:ngExNodes(E),time:xlLive(()=>exSec(E.f)),frame:xlLive(()=>E.f),value:xlLive(()=>own.get()),
    valueAtTime:own.members.valueAtTime,velocity:own.members.velocity,velocityAtTime:own.members.velocityAtTime,speed:own.members.speed,key:own.members.key,numKeys:own.members.numKeys,nearestKey:own.members.nearestKey,
    thisProperty:own,thisLayer:LB,thisComp:new XlBag('thisComp',{name:comp.name,width:comp.w,height:comp.h,duration:exSec(comp.re-comp.rs+1),frameDuration:1/comp.fps,numLayers:layers.length,layer:byRef}),
    wiggle:own.members.wiggle,loopOut:exLoop(L,g,E,true),loopIn:exLoop(L,g,E,false),
    random:(...a)=>range(rnd,a),gaussRandom:(...a)=>range(()=>clamp((rnd()+rnd()+rnd())/3,0,1),a),seedRandom:(s,t=false)=>{E.seed=xlVal(s);E.timeless=!!xlVal(t);E.n=0},
    noise:v=>{v=xlVal(v);return Array.isArray(v)?v.reduce((s,x,i)=>s+exNoise(x,911+i*7919),0)/v.length:exNoise(v,911)},
    posterizeTime:n=>{n=xlVal(n);E.f=n>0?exFr(Math.floor(exSec(E.f)*n+1e-6)/n):0},
    linear:exEase('linear'),ease:exEase('ease'),easeIn:exEase('in'),easeOut:exEase('out'),
    clamp:(v,a,b)=>{a=xlVal(a);b=xlVal(b);return exMap(xlVal(v),x=>Math.min(Math.max(x,Math.min(a,b)),Math.max(a,b)))},
    length:len,normalize:v=>{v=xlVal(v);const l=len(v)||1;return exMap(v,x=>x/l)},
    degreesToRadians:v=>xlVal(v)*Math.PI/180,radiansToDegrees:v=>xlVal(v)*180/Math.PI,timeToFrames:(t=exSec(E.f))=>Math.round(exFr(xlVal(t))),framesToTime:n=>exSec(xlVal(n)),
    Math:new XlBag('Math',{...EX_MATH,random:()=>rnd()})}}

// ---------- the drawn frame holds the results ----------
var exSaved=[];
function exSwapIn(){if(exIn)return;exMemo.clear();if(!ncOn)exFollowNames();const jobs=[];
  for(const L of layers)if(L.exp)for(const g in L.exp){if(!exOn(L,g))continue;if(g.startsWith('fx.')&&!fxKInst(L,g))continue;jobs.push([L,g,exVals(L,g)])}
  for(const h of exHolders())for(const L of ngKeyUsers(h.ng))for(const g in h.exp)exVals(h,g,T,L); // values in graphs: worked out now, while the layers still hold their own values
  if(!jobs.length)return;exIn=true;
  for(const [L,g,r] of jobs)exKeysOf(g).forEach((k,i)=>{const f=k.startsWith('fx.')?drvFx(L,k):null,o=f?f.e.values:L,key=f?f.pid:k;exSaved.push([o,key,xlOwn(o,key),o[key]]);o[key]=DRV_PCT[k]?r[i]/100:r[i]})}
function exSwapOut(){for(let i=exSaved.length-1;i>=0;i--){const [o,k,had,v]=exSaved[i];if(had)o[k]=v;else delete o[k]}exSaved.length=0;exIn=false}
// a layer as it is seen now (handles, hit test, parents); the layer itself without expressions
function exView(L){if(exIn||!L||!L.exp||!layers.includes(L))return L;let V=null;
  for(const g in L.exp){if(g.startsWith('fx.')||!exOn(L,g))continue;const r=exVals(L,g);V=V||Object.create(L);KGROUPS[g].forEach((p,i)=>{V[p]=DRV_PCT[p]?r[i]/100:r[i]})}return V||L}
var exSeen=L=>exReady&&L.exp&&!L.giz?snapT(exView(L)):null; // its values as seen, or null without expressions
var exGet=a=>{const L=lyByUid(a.u),g=L&&exGroupOf(a.k);return !exIn&&g&&exOn(L,g)?exVals(L,g)[exKeysOf(g).indexOf(a.k)]:drvGet(a)};
// a renamed layer keeps its links: "Old" in thisComp.layer("Old") becomes the new name
var exNames=new Map(),exNamesComp=null;
function exFollowNames(){const c=typeof compCur!=='undefined'?compCur:0;if(c!==exNamesComp){exNamesComp=c;exNames.clear()}
  for(const L of layers){const o=exNames.get(L.uid);if(o!==undefined&&o!==L.name&&!layers.some(x=>x!==L&&x.name===o))
      for(const M of [...layers,...exHolders()])if(M.exp)for(const g in M.exp){const s=M.exp[g].src,n=s.split('layer("'+o+'")').join('layer('+JSON.stringify(L.name)+')').split("layer('"+o+"')").join('layer('+JSON.stringify(L.name)+')');if(n!==s)exPut(M,g,{...M.exp[g],src:n})}
    exNames.set(L.uid,L.name)}
  ngExFollow()} // and a renamed node or graph (nodelook.js)

// ---------- changing them (each = one undo step) ----------
function exEdit(L,g,label,fn){if(tlLocked(L))return;const from=stateOf(L);fn();stepPush({L,from,to:stateOf(L),label});exMemo.clear();afterLayerEdit()}
const exEach=(L,g,label,fn)=>fwEach(L,label,o=>{const h=o===L?g:fwGroup(L,g,o);if(h)fn(o,h)}); // on every selected layer that has the value
function exSet(L,g,src){exEach(L,g,src.trim()?'expression':'remove expression',(o,h)=>exSetOne(o,h,src))}
function exSetOne(L,g,src){src=src.trim();const x=exOf(L,g);if((x?x.src:'')===src)return;
  if(!src){exEdit(L,g,'remove expression',()=>exPut(L,g,null));return}
  exEdit(L,g,x?'edit expression':'add expression',()=>{exPut(L,g,{src,on:true});if(L.drv){const d={...L.drv};for(const k of exKeysOf(g))delete d[k];L.drv=Object.keys(d).length?d:null}})} // one owner per value: a driver on it goes
function exToggle(L,g){const was=exOf(L,g);if(!was)return;const on=was.on===false,label=on?'turn on expression':'turn off expression';exEach(L,g,label,(L,g)=>{const x=exOf(L,g);if(x)exEdit(L,g,label,()=>exPut(L,g,{...x,on}))})}
// the result as keyframes, only where the straight line between two keys is not enough
function exBake(L,g){exEach(L,g,'expression to keyframes',exBakeOne)}
function exBakeOne(L,g){if(!exOn(L,g))return;const C=L.ng?ngExLayer(L)||{in:0,out:comp.re+1}:L,a=Math.max(0,Math.ceil(C.in)),b=Math.min(C.out-1,comp.re!=null?Math.max(comp.re,a):C.out-1),fs=[];for(let f=a;f<=b;f++)fs.push(exVals(L,g,f));
  const ps=g.startsWith('fx.')?['v']:KGROUPS[g],keep=fs.map((v,i)=>i===0||i===fs.length-1||v.some((x,j)=>Math.abs(x-(fs[i-1][j]+fs[i+1][j])/2)>1e-4));
  exEdit(L,g,'expression to keyframes',()=>{L.keys={...L.keys,[L.ng?g.slice(3):g]:fs.flatMap((v,i)=>keep[i]?[{f:a+i,v:Object.fromEntries(ps.map((p,j)=>[p,DRV_PCT[p]?v[j]/100:v[j]]))}]:[])};exPut(L,g,null)});if(!L.ng)tlRowSet(L).add(g);tlRender(true)}
// removing / copying an effect takes its expressions along (same undo step as its keys)
function exFxDrop(L,uid){if(L.exp)for(const g of Object.keys(L.exp))if(g.startsWith('fx.'+uid+'.'))exPut(L,g,null)}
function exFxCopy(L,from,to){if(L.exp)for(const g of Object.keys(L.exp))if(g.startsWith('fx.'+from+'.')){const n='fx.'+to+g.slice(3+from.length);exPut(L,n,{...L.exp[g]});fxKReg(n,KLABEL[g]||n)}}

// ---------- the editor: one line of code under the value (Properties) or in a small box (timeline) ----------
// = turns it off / on, the code is clicked to edit, the icon is dragged onto any value to link to it.
// Enter = done, Shift+Enter = new line, Esc = back. The picture follows while typing.
var exOpenAt=null,exDraft=null,exBox=null; // exOpenAt: the row whose editor opens on the next panelBuild
function exSetLive(L,g,src,x0){const p=src.trim()?exProgOf(src):null;exPut(L,g,!src.trim()?null:p.err?x0:{src,on:true});dirty=true;exFields()}
var exFields=()=>{exMemo.clear();live.forEach(f=>f());for(const u of tlLive)u()};
function exStrip(L,g,o={}){const x=exOf(L,g),r=el('div','exrow'+(x&&x.on===false?' off':'')),eq=el('button','exeq','='),code=el('div','excode'),wh=el('button','lywhip exwhip');
  eq.setAttribute('aria-label',x&&x.on===false?'Turn expression on':'Turn expression off');eq.dataset.tip=eq.getAttribute('aria-label');
  eq.addEventListener('click',e=>{e.stopPropagation();if(exOf(L,g)){exToggle(L,g);if(o.box)exBoxOpen(L,g,o.anchor)}});
  code.textContent=x?x.src:'';wh.innerHTML=cmdIcon('value.pick')||'';wh.setAttribute('aria-label','Pick value');wh.dataset.tip='Drag onto a value';
  let ta=null,x0=null,done=true;
  const err=()=>{const m=ta?(ta.value.trim()?exProgOf(ta.value).err||exErr.get(L.uid+'|'+g)||'':''):exOn(L,g)?exErr.get(L.uid+'|'+g)||'':'';
    r.classList.toggle('bad',!!m);if(m)code.dataset.tip=m;else delete code.dataset.tip;msg.textContent=ta?m:'';msg.hidden=!(ta&&m)};
  const msg=el('div','exmsg');msg.hidden=true;
  const size=()=>{ta.style.height='0';ta.style.height=ta.scrollHeight+'px'};
  const finish=ok=>{if(done)return;done=true;const v=ta.value;exSug.close();ta.remove();ta=null;code.hidden=false;exDraft=null;exPut(L,g,x0);
    if(ok)exSet(L,g,v);dirty=true;if(!ok||v.trim()===(x0?x0.src:'')){if(!x0&&!o.box)r.remove();exFields();err()}if(o.box)exBoxClose()};
  const edit=(txt,all)=>{if(ta||tlLocked(L))return;done=false;x0=exOf(L,g);exDraft={L,g};ta=el('textarea','exta');ta.rows=1;ta.spellcheck=false;ta.setAttribute('aria-label','Expression');ta.value=txt??(x0?x0.src:'');code.hidden=true;code.after(ta);
    ta.addEventListener('input',()=>{size();exSetLive(L,g,ta.value,x0);err();exSug.show(ta)});
    ta.addEventListener('keydown',e=>{e.stopPropagation();if(exSug.key(e))return;
      if(e.key==='Enter'&&!e.shiftKey){e.preventDefault();finish(true)}else if(e.key==='Escape'){e.preventDefault();finish(false)}
      else if(e.key==='Tab'){e.preventDefault();ta.setRangeText('  ',ta.selectionStart,ta.selectionEnd,'end')}});
    ta.addEventListener('blur',()=>setTimeout(()=>{if(ta&&document.activeElement!==ta&&!exPicking)finish(true)},0));
    ta.focus();size();if(all)ta.select();if(txt)exSetLive(L,g,ta.value,x0);err()};
  code.addEventListener('mousedown',e=>{if(e.button===0){e.preventDefault();e.stopPropagation();edit()}});
  for(const n of [r])n.addEventListener('contextmenu',e=>{e.preventDefault();e.stopPropagation();if(!ta&&exOf(L,g))openMenu(e.clientX,e.clientY,exMenuItems(L,g).slice(1))});
  wh.addEventListener('mousedown',e=>e.preventDefault()); // the typing stays open
  wh.addEventListener('pointerdown',e=>{if(e.button!==0)return;e.preventDefault();e.stopPropagation();if(tlLocked(L))return;const was=!!ta;
    exPick(e,L,g,t=>{if(ta){ta.setRangeText(t,ta.selectionStart,ta.selectionEnd,'end');ta.focus();size();exSetLive(L,g,ta.value,x0);err()}else exSet(L,g,t)},was?()=>ta&&ta.focus():null)});
  r.append(eq,code,wh,msg);r._exEdit=edit;r._exErr=err;return r}
// dragging the icon onto a value field writes its address in the code
var exPicking=false;
function exPick(e,L,g,put,after){const ln=document.createElementNS('http://www.w3.org/2000/svg','svg');ln.classList.add('lywhipline');ln.innerHTML='<line/>';document.body.append(ln);exPicking=true;
  const x0=e.clientX,y0=e.clientY,line=ln.firstChild;document.body.classList.add('lywhipping');let to=null,lit=null;
  const mv=ev=>{line.setAttribute('x1',x0);line.setAttribute('y1',y0);line.setAttribute('x2',ev.clientX);line.setAttribute('y2',ev.clientY);
    const t=document.elementFromPoint(ev.clientX,ev.clientY),nf=t&&t.closest&&t.closest('.nf'),a=nf&&nf._addr;to=a&&!(a.u===L.uid&&exGroupOf(a.k)===g)?a:null;
    if(lit!==(to?nf:null)){if(lit)lit.classList.remove('expick');lit=to?nf:null;if(lit)lit.classList.add('expick')}ln.classList.toggle('ok',!!to)};
  const end=ok=>{removeEventListener('pointermove',mv,true);removeEventListener('pointerup',up,true);removeEventListener('keydown',kd,true);if(lit)lit.classList.remove('expick');ln.remove();document.body.classList.remove('lywhipping');opCancel=null;exPicking=false;
    if(ok&&to)put(exAddrText(to,L,g));else if(after)after()};
  const up=ev=>{if(ev.button===0)end(true)},kd=ev=>{if(ev.key==='Escape'){ev.preventDefault();ev.stopPropagation();end(false)}};
  opCancel=()=>end(false);addEventListener('pointermove',mv,true);addEventListener('pointerup',up,true);addEventListener('keydown',kd,true)}
var EX_AE={anchor:'transform.anchorPoint',position:'transform.position',scale:'transform.scale',rotation:'transform.rotation',opacity:'transform.opacity',volume:'volume'};
function exAddrText(a,L,g){if(a.u.startsWith('ng:'))return ngExText(a,L);const M=lyByUid(a.u),mg=exGroupOf(a.k);let s=M===(L.ng?ngExLayer(L):L)?'':layers.filter(o=>o.name===M.name).length>1?'thisComp.layer('+(layers.length-layers.indexOf(M))+').':'thisComp.layer('+JSON.stringify(M.name)+').';
  if(mg.startsWith('fx.')){const e=fxKInst(M,mg),p=fxParams(e).find(p=>p.id===fxKG(mg).pid),dup=M.effects.filter(o=>fxName(o)===fxName(e)).length>1;return s+'effect('+(dup?M.effects.indexOf(e)+1:JSON.stringify(fxName(e)))+')('+JSON.stringify(exParLabel(p))+')'}
  s+=EX_AE[mg];const n=exKeysOf(mg).length;return n>1&&exKeysOf(g).length<2?s+'['+exKeysOf(mg).indexOf(a.k)+']':s}
// names that fit what is being typed: arrows + Tab or Enter to take one
var exSug=(()=>{let box=null,items=[],i=0,ta=null;const W=['time','value','frame','wiggle(','loopOut(','loopIn(','linear(','ease(','easeIn(','easeOut(','clamp(','random(','gaussRandom(','seedRandom(','noise(','posterizeTime(','valueAtTime(','velocity','velocityAtTime(','speed','key(','numKeys','nearestKey(','thisComp','thisLayer','thisProperty','layer(','transform','position','scale','rotation','opacity','anchorPoint','effect(','index','inPoint','outPoint','width','height','parent','length(','normalize(','degreesToRadians(','radiansToDegrees(','timeToFrames(','framesToTime(','Math','if','else','for','return','function'];
  const M=()=>Object.keys(EX_MATH).map(k=>'Math.'+k+(typeof EX_MATH[k]==='function'?'(':''));
  const close=()=>{if(box)box.remove();box=null;items=[]};
  const cur=()=>{const s=ta.value.slice(0,ta.selectionStart);const q=/layer\((["'])([^"']*)$/.exec(s);if(q)return {w:q[2],list:layers.filter(l=>!exDraft||l!==exDraft.L).map(l=>l.name),end:q[1]+')'};
    const m=/(?:Math\.[A-Za-z\d]*|[A-Za-z][A-Za-z\d]*)$/.exec(s);return m?{w:m[0],list:m[0].startsWith('Math.')?M():W,end:''}:null};
  const take=()=>{const c=cur();if(!c)return;const v=items[i];ta.setRangeText(v+c.end,ta.selectionStart-c.w.length,ta.selectionStart,'end');close();ta.dispatchEvent(new Event('input'));close()};
  const draw=()=>{box.innerHTML='';items.forEach((t,k)=>{const b=el('button','mi'+(k===i?' cur':''));b.innerHTML='<span></span>';b.firstChild.textContent=t.replace(/\($/,'');b.addEventListener('mousedown',e=>{e.preventDefault();e.stopPropagation();i=k;take()});box.append(b)})};
  return {close,show(t){ta=t;const c=cur();close();if(!c||(!c.w&&!c.end))return;items=(c.end?SearchMatch.list(c.w,c.list,x=>x):c.list.filter(x=>SearchMatch.hit(c.w,x.replace(/\($/,'')).s>=100)).slice(0,6);i=0;if(!items.length)return;
      box=el('div','menu c-menu exsug');draw();document.body.append(box);const r=ta.getBoundingClientRect(),h=box.offsetHeight;box.style.left=Math.min(r.left,innerWidth-box.offsetWidth-8)+'px';box.style.top=(r.bottom+4+h>innerHeight?r.top-h-4:r.bottom+4)+'px'},
    key(e){if(!box)return false;if(e.key==='ArrowDown'||e.key==='ArrowUp'){e.preventDefault();i=(i+(e.key==='ArrowDown'?1:items.length-1))%items.length;draw();return true}
      if(e.key==='Tab'){e.preventDefault();take();return true}if(e.key==='Escape'){e.preventDefault();close();return true}return false}}})();
// the timeline has no room for code: the same line in a small box at the value
function exBoxClose(){if(!exBox)return;const b=exBox;exBox=null;removeEventListener('pointerdown',b._out,true);b.remove()}
function exBoxOpen(L,g,anchor,txt){exBoxClose();const rc=anchor.getBoundingClientRect?anchor.getBoundingClientRect():anchor,b=el('div','menu c-menu exbox');exBox=b;const s=exStrip(L,g,{box:true,anchor:{left:rc.left,bottom:rc.bottom,top:rc.top,right:rc.right}});b.append(s);document.body.append(b);
  b.style.left=Math.max(8,Math.min(rc.left,innerWidth-b.offsetWidth-8))+'px';b.style.top=(rc.bottom+4+140>innerHeight?rc.top-b.offsetHeight-4:rc.bottom+4)+'px';if(rc.bottom+4+140>innerHeight){b.style.top='auto';b.style.bottom=(innerHeight-rc.top+4)+'px'}
  b._out=ev=>{if(b.contains(ev.target)||ev.target.closest('.exsug')||exPicking)return;setTimeout(()=>{if(exBox===b)exBoxClose()},0)};addEventListener('pointerdown',b._out,true);s._exEdit(txt)}
// open the editor for a field (menu, search, or = typed in it)
function exOpen(ctx,txt){const a=ctx&&ctx.addr,L=a&&lyByUid(a.u),g=L&&exGroupOf(a.k);if(!g||!exCan(ctx)||tlLocked(L))return;
  const row=ctx.elx&&ctx.elx.closest('#props .prow');if(!row){exBoxOpen(L,g,ctx.elx,txt);return}
  let s=row.nextElementSibling;if(!s||!s.classList.contains('exrow')){s=exStrip(L,g);row.after(s)}s._exEdit(txt)}
var exCan=ctx=>{const a=ctx&&ctx.addr,L=a&&lyByUid(a.u);return !!L&&(!ctx.p||ctx.p.type==='number')&&(!a.k.startsWith('fx.')||!!fxKInst(L,a.k))}; // numbers only
// Properties: each row's code line under it, after every panelBuild
function exRows(){const L=sel;if(!L||L===comp||!L.exp)return;for(const row of $('pbody').querySelectorAll('.prow')){const c=row._ctx;if(!c||!c.addr||c.addr.u!==L.uid||!exCan(c))continue;const g=exGroupOf(c.addr.k);if(!exOf(L,g))continue;
    exVals(L,g);const s=exStrip(L,g);row.after(s);s._exErr();live.push(()=>s._exErr())}}
// every number field: shows the result, edits the value without the expression
function exWire(ctx,elx){const a=ctx.addr;if(!a)return;ctx.elx=elx;if(elx)elx._addr=a;const raw=ctx.get;ctx.raw=raw;let ed=false;
  ctx.get=()=>{const L=lyByUid(a.u),g=L&&L.exp&&exGroupOf(a.k);if(!(!ed&&!exIn&&g&&exOn(L,g)))return raw();const v=exVals(L,g)[exKeysOf(g).indexOf(a.k)];
    return ctx.p.id==='rotation_turns'?rotTurns(v):ctx.p.id==='rotation_deg'?rotDeg(v):v}; // rotation shows as two fields (turns + degrees) of one value
  const b=ctx.begin,c=ctx.commit;if(b)ctx.begin=(...x)=>{ed=true;return b(...x)};if(c)ctx.commit=(...x)=>{ed=false;return c(...x)}}
function exMark(elx,ctx){const a=ctx&&ctx.addr;if(!elx||!a)return;const L=lyByUid(a.u),g=L&&exGroupOf(a.k),on=!!g&&exOn(L,g);elx.classList.toggle('ex',on);elx.classList.toggle('exbad',on&&!!exErr.get(L.uid+'|'+g))}
function exMenuItems(L,g,ctx){const x=exOf(L,g);return [
  {label:x?'Edit expression':'Add expression',action:()=>ctx&&exOpen(ctx)},
  {label:x&&x.on===false?'Turn expression on':'Turn expression off',disabled:!x,action:()=>exToggle(L,g)},
  {label:'Expression to keyframes',disabled:!exOn(L,g),action:()=>exBake(L,g)},
  {label:'Remove expression',disabled:!x,action:()=>exSet(L,g,'')}]}
function exMenu(ctx){if(!exCan(ctx))return [];const L=lyByUid(ctx.addr.u);return ['sep',...exMenuItems(L,exGroupOf(ctx.addr.k),ctx)]}

// ---------- timeline: = on the row, and the result as a thin curve under its keys ----------
function exTlBtn(L,g,host){const x=exOf(L,g);if(!x)return null;const b=el('button','tl-pb exeq'+(x.on===false?' off':''),'=');b.dataset.tip=x.src.length>80?x.src.slice(0,80)+'…':x.src;b.setAttribute('aria-label','Edit expression');
  b.addEventListener('pointerdown',e=>e.stopPropagation());b.addEventListener('click',e=>{e.stopPropagation();if(!tlLocked(L))exBoxOpen(L,g,b)});
  b.addEventListener('contextmenu',e=>{e.preventDefault();e.stopPropagation();const r=b.getBoundingClientRect();openMenu(e.clientX,e.clientY,exMenuItems(L,g,{addr:{u:L.uid,k:exKeysOf(g)[0]},elx:{closest:()=>null,getBoundingClientRect:()=>r}}))});return b}
var exCurves=new Map();
function exCurve(L,g0){const [O,g]=exOwn(L,g0),who=O.ng?L:null;if(!exOn(O,g))return null;const w=tracks.clientWidth,a=Math.max(L.in,px2f(0)),b=Math.min(L.out,px2f(w)+1);if(b<=a)return null;
  const u=AppHistory.last(),id=L.uid+'|'+O.uid+'|'+g,key=[a,b,ppf(),AppHistory.rev,O.exp[g].src,comp.fps].join('~');let c=exCurves.get(id);
  if(!c||c.key!==key||c.u!==u||exDraft){const n=Math.max(2,Math.min(400,Math.round((b-a)*Math.min(1,ppf())),Math.round((b-a)*ppf()/2))),N=Math.max(n,Math.min(400,Math.ceil(b-a))),rows=[];
    try{for(let i=0;i<=N;i++){const f=Math.min(b-.001,a+(b-a)*i/N);rows.push([f,exVals(O,g,Math.floor(f)===Math.floor(T)?T:Math.floor(f),who)])}}catch(e){return null}
    const all=rows.flatMap(r=>r[1]),lo=Math.min(...all),hi=Math.max(...all),H=100,y=v=>hi-lo<1e-9?H/2:H-(v-lo)/(hi-lo)*H;
    c={key,u,a,b,d:exKeysOf(g).map((k,j)=>rows.map((r,i)=>(i?'L':'M')+((r[0]-a)/(b-a)*1000).toFixed(1)+' '+y(r[1][j]).toFixed(1)).join(''))};exCurves.set(id,c);if(exCurves.size>200)exCurves.clear()}
  const s=document.createElementNS('http://www.w3.org/2000/svg','svg');s.setAttribute('class','excurve');s.setAttribute('viewBox','0 0 1000 100');s.setAttribute('preserveAspectRatio','none');s.setAttribute('aria-hidden','true');s.style.left=fx2px(c.a)+'px';s.style.width=(c.b-c.a)*ppf()+'px';
  for(const d of c.d){const p=document.createElementNS('http://www.w3.org/2000/svg','path');p.setAttribute('d',d);s.append(p)}return s}
var exSig=()=>[...layers,...exHolders()].map(L=>L.exp?L.uid+JSON.stringify(L.exp):'').join()+AppHistory.rev;

// ---------- commands (search + right-click; no keys) ----------
var exHov=f=>()=>{const c=drvHover;if(c&&exCan(c))f(lyByUid(c.addr.u),exGroupOf(c.addr.k),c)};
COMMANDS.push(
  {id:'value.expression',name:'Edit expression',aliases:['expression','code','javascript','add','wiggle','loop','formula','script'],panels:['properties','timeline','nodes'],run:exHov((L,g,c)=>exOpen(c))},
  {id:'value.expression_toggle',name:'Turn expression on or off',aliases:['expression','disable','enable','mute'],panels:['properties','timeline','nodes'],run:exHov(exToggle)},
  {id:'value.expression_bake',name:'Expression to keyframes',aliases:['expression','bake','convert','keys'],panels:['properties','timeline','nodes'],run:exHov(exBake)},
  {id:'value.expression_remove',name:'Remove expression',aliases:['expression','delete','clear'],panels:['properties','timeline','nodes'],run:exHov((L,g)=>exSet(L,g,''))});
exReady=true;panelBuild();if(typeof tlRender==='function')tlRender(true);
