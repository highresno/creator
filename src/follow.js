// ---------- SAME ACTION ON EVERY SELECTED LAYER (Magnus 2026-12-23) ----------
// RULE: with several layers selected, what is done to one of them happens to all of them, in the timeline, the viewer and
// Properties, live while dragging, as ONE undo step. Pressing a layer that is not selected affects only that one. A layer on a
// locked track is never changed.
//   dragging   every layer changes by the same amount        typing, a list, a colour   every layer gets the same value
//   Backspace  every layer goes to its OWN default           an effect value            only layers that have the same effect
//
// How a new feature gets it:
//   - a value: build it with valueFields / makeRow. Nothing else to do. Only a value that is neither a Transform value nor a
//     value of an effect says where it is on another layer: ctx.peer = o => ({get, set, base}) or null.
//   - a change made with pushUndo, pChange or stepPush on the active layer: it is repeated on the others by itself (fwReplay).
//   - an action worked out per layer (centre the anchor, a new mask): fwEach(L, label, o => ...). Keys: fwKeys(L, group).
//   - pushMulti says itself which layers it changes: start from [L, ...fwOthers(L)] or [...selSet].
//   - something that really is for one layer (typing, drawing, single points): pass the reason as `one` to pushUndo / stepPush.
// A command that works on the active layer must be in CMD_ACTIVE (cmdneeds.js): build.py stops if it is not, and
// tests/wselall.js runs the commands and the drags with several layers selected.
var fwSes=null,fwOff=0,fwMain=null; // the edit that runs; >0 while fwEach works through the layers
// the other layers an action on L reaches
function fwOthers(L){return fwOff||!L||L===comp||L.ng||L.giz||selSet.size<2||!selSet.has(L)?[]:[...selSet].filter(o=>o!==L&&layers.includes(o)&&!tlLocked(o))}
const fwAll=L=>[L,...fwOthers(L)];
// the same effect on another layer: same type and same place among its kind. Effect Nodes must also use the same graph
const fwKind=e=>e.effect+'|'+(e.effect==='effect_nodes'?e.values.graph:'');
function fwTwin(list,e,o){const k=fwKind(e),i=list.filter(x=>fwKind(x)===k).findIndex(x=>x.uid===e.uid);return i<0?null:(o.effects||[]).filter(x=>fwKind(x)===k)[i]||null}
// the same key group on another layer, or null
function fwGroup(L,g,o){if(!g||g.startsWith('ng.')||g.startsWith('msk.'))return null;const k=fxKG(g);
  if(!k)return !KGROUPS[g]||!c3Has(o,g)||g==='volume'&&!(o.audio||o.audioOnly)||o.audioOnly&&g!=='volume'?null:g;
  const e=(L.effects||[]).find(x=>x.uid===k.uid),t=e&&fwTwin(L.effects,e,o);if(!t)return null;const n='fx.'+t.uid+'.'+k.pid;fxKReg(n,KLABEL[g]||lbl('param.'+k.pid));return n}
const fwKeys=(L,g)=>[[L,g],...fwOthers(L).map(o=>[o,fwGroup(L,g,o)]).filter(x=>x[1])]; // [layer, group] of each, L first
// fn(o) for L and the others, one undo step. sel is the layer at hand while fn runs
function fwEach(L,label,fn){const os=fwOthers(L);if(!os.length)return fn(L);
  return AppHistory.group(label,()=>{const was=sel,p0=P.selected;let ps;fwOff++;fwMain=L;
    try{sel=L;fn(L);ps=P.selected;for(const o of os){sel=o;fn(o)}}finally{fwOff--;fwMain=null;sel=was;P.selected=was===L?ps:p0;L.view=ps}panelBuild();dirty=true;tlRender(true)})}
// fn(effect, layer) for an effect of L and the same effect on the others, one undo step
function fwFx(L,e,label,fn,rebuild){const list=fwAll(L).map(o=>[o,o===L?e:fwTwin(L.effects,e,o)]).filter(x=>x[1]).map(([o,x])=>{const from=stateOf(o);fn(x,o);return {L:o,from,to:autoKey(o,from,stateOf(o))}});
  pushMulti(list,label);if(rebuild)panelBuild();else panelRefresh();dirty=true}

// ---------- values: every field goes through here (valueFields, tlFxControl) ----------
function fwPeer(c,L,o){let q=null;
  if(c.peer)q=c.peer(o);
  else if(c.inst){const e=(L.effects||[]).includes(c.inst)&&fwTwin(L.effects,c.inst,o),id=c.p.id;if(!e)return null;
    if(e.effect==='vshape'&&!VC_BYSTEP.has(id)&&id!=='sh_form'){const x=vcCtx(o,e,c.p);q={get:x.get,set:x.set,base:x.base}}
    else q={get:()=>e.values[id]??c.p.default,set:v=>{e.values[id]=v},base:()=>structuredClone(c.base())};
    q.inst=e}
  else if(!c.ng&&!c.n){const id=c.p.id;
    if(id==='blend')q=c3IsCam(o)||o.audioOnly?null:{get:()=>o.blend||'normal',set:v=>{o.blend=v},base:()=>'normal'};
    else for(const g in XF_VALS){const d=XF_VALS[g].find(d=>d[0]===id);if(d){q=fwGroup(L,g,o)&&{p:xfParam(o,d),get:()=>d[5](o),set:v=>d[6](o,v),base:()=>d[7](o)};break}}}
  if(!q)return null;if(q.inst)q.keep=structuredClone(q.inst.values);q.p=q.p||c.p;q.L=o;q.g=c.kg&&fwGroup(L,c.kg,o);
  return drvOf(drvAddrOf({p:q.p,inst:q.inst},o))?null:q} // a driven value follows its master
// a field: what it does to its own layer it does to the others
function fwField(c,L){if(!L||L===comp||L.ng||L.mask||c.fw)return;c.fw=true;const {begin,set,commit,change,reset}=c;let busy=false,held=null;
  const peers=()=>c.inst&&c.inst.effect==='text'&&txRange(c.inst)?[]:fwOthers(L).map(o=>fwPeer(c,L,o)).filter(Boolean).map(q=>Object.assign(q,{from:stateOf(q.L),v:structuredClone(q.get())}));
  const back=q=>{const {fx,kj,...t}=q.from;Object.assign(q.L,t);if(q.keep)Object.assign(q.inst.values,structuredClone(q.keep))};
  const open=()=>{const list=peers();return list.length?{L,list,key:!!c.onKey,v0:structuredClone((c.raw||c.get)())}:null};
  const put=(s,v,how)=>{for(const q of s.list){back(q);if(how==='reset')q.set(q.base());
      else if(how!=='add')q.set(structuredClone(v));
      else if(eq(v,s.v0))continue; // back where it began
      else q.set(typeof v==='number'&&typeof q.v==='number'?clamp(+(q.v+v-s.v0).toFixed(4),q.p.min??-Infinity,q.p.hardMax??Infinity):structuredClone(v))}dirty=true};
  const whole=(how,v,run)=>{if(busy)return run();held=null;const s=open();if(!s)return run();put(s,v,how);busy=true;fwSes=s;try{run()}finally{busy=false;fwEnd(c.label)}};
  c.begin=(...x)=>{const s=busy||held?null:open();begin&&begin(...x);if(s)held=fwSes=s};
  c.set=(v,...x)=>{if(busy)return set(v,...x);let s=held;
    if(!s){s=c.hov||open();if(s)c.hov=s} // a list that shows the choice under the pointer
    set(v,...x);if(!s)return;if(s===c.hov&&eq(v,s.v0)){s.list.forEach(back);c.hov=null;dirty=true}else put(s,v,s===held?'add':'set')};
  c.commit=(...x)=>{if(busy)return commit&&commit(...x);const s=held;held=null;if(s)fwSes=s;commit&&commit(...x);if(s)fwEnd(c.label)};
  c.change=(v,how)=>whole(how||'set',v,()=>change(v));
  if(reset)c.reset=()=>whole('reset',undefined,()=>reset());
  c.othersOff=()=>peers().some(q=>!eq(q.v,q.base()));
  c.others=v=>peers().some(q=>!eq(q.v,v))} // typing the value the active layer already has still sets the others
function fwEnd(label){const s=fwSes;fwSes=null;if(!s||s.used)return;const list=fwTo(s);if(list.length)stepPush({L:s.L,multi:list,label});panelRefresh();tlRender(true)}
// the others' part of a step
function fwTo(s){return s.list.map(q=>{if(s.key&&q.g&&keyAt(q.L,q.g,T))setKey(q.L,q.g,T);return {L:q.L,from:q.from,to:autoKey(q.L,q.from,stateOf(q.L))}}).filter(o=>JSON.stringify(o.from)!==JSON.stringify(o.to))}

// ---------- a step on one layer: the same change on the others ----------
function fwStep(u){
  if(fwOff){if(u.L!==fwMain)u.keepSel=true;return u}
  if(u.one||u.struct||u.trk||u.multi||!u.L||u.L===comp)return u;
  let s=fwSes&&fwSes.L===u.L?fwSes:null;
  if(s)s.used=true;else{s={list:fwOthers(u.L).map(o=>({L:o,from:stateOf(o)}))};for(const q of s.list)fwReplay(u.L,u.from,u.to,q.L)}
  const more=fwTo(s);if(!more.length)return u;const {from,to,...rest}=u;return {...rest,multi:[{L:u.L,from,to},...more]}}
// what belongs to the one layer: its place in time, its name and source, keys, links, and the size of its text
const FW_OWN=new Set(['in','out','track','sourceStart','markers','name','nameOwn','parent','kj','exp','drv','tw','fx','w','h','color','px','py','pz','ax','ay','az','rot','rx','ry','sx','sy','sz']);
function fwReplay(L,a,b,o){const ch=k=>k in b&&!eq(a[k],b[k]);
  if(ch('fx'))return fwReplayFx(L,JSON.parse(a.fx),JSON.parse(b.fx),o);
  const by=k=>ch(k)&&typeof o[k]==='number'?(b[k]||0)-(a[k]||0):0;
  if(ch('ax')||ch('ay')||ch('az')){if(!c3IsCam(o)){const z=o.d3?by('az'):0;if(z)c3AnchorKeep(o,o.ax+by('ax'),o.ay+by('ay'),(o.az||0)+z);else setAnchorKeep(o,o.ax+by('ax'),o.ay+by('ay'))}}
  else for(const k of ['px','py','pz','rot','rx','ry'])if(by(k))o[k]=round1(o[k]+by(k));
  if(!c3IsCam(o))for(const k of ['sx','sy','sz'])if(ch(k)&&a[k]&&typeof o[k]==='number')o[k]=c3R3(o[k]*b[k]/a[k]);
  for(const k in b)if(!FW_OWN.has(k)&&ch(k)&&(k in o||k==='blend'))o[k]=structuredClone(b[k])}
const FW_FX_OWN=new Set(['uid','ui','values','effect','version']),FW_VAL_OWN={text:['text','spans'],vshape:['sh_path','sh_x','sh_y'],paint:null}; // null = nothing of it follows
function fwReplayFx(L,a,b,o){const at=(l,u)=>l.find(e=>e.uid===u),pairs=a.map(e=>[e,fwTwin(a,e,o)]),twin=new Map(pairs.map(([e,t])=>[e.uid,t]));
  for(const [e,t] of pairs){if(!t)continue;const n=at(b,e.uid);
    if(!n){if(vcFixed(e))continue;o.effects.splice(o.effects.indexOf(t),1);fxKeysDrop(o,t.uid);twin.delete(e.uid);continue} // removed
    for(const k in n)if(!FW_FX_OWN.has(k)&&!eq(e[k],n[k]))t[k]=structuredClone(n[k]); // on / off and what else sits on the effect
    const own=FW_VAL_OWN[e.effect];if(own===null||e.effect==='vshape'&&e.values.sh_form!==n.values.sh_form&&[e,n,t].some(x=>x.values.sh_form==='path'))continue; // points are the shape's own
    for(const k of new Set([...Object.keys(n.values),...Object.keys(e.values)]))if(!(own&&own.includes(k))&&!eq(e.values[k],n.values[k])){if(n.values[k]===undefined)delete t.values[k];else t.values[k]=structuredClone(n.values[k])}}
  b.forEach((n,i)=>{if(at(a,n.uid)||vcFixed(n))return;const def=EFFECTS[n.effect];if(c3IsCam(o)||def&&def.needs&&def.needs(o))return; // added
    const prev=b[i-1],t=prev&&twin.get(prev.uid),dup=t&&prev.effect===n.effect&&JSON.stringify(prev.values)===JSON.stringify(n.values),c=structuredClone(dup?t:n);c.uid='fx'+(fxN++);if(dup&&n.name!==undefined)c.name=n.name;
    o.effects.splice(t?o.effects.indexOf(t)+1:o.effects.length,0,c);if(dup)fxKeysCopy(o,t.uid,c.uid);twin.set(n.uid,c)});
  const kept=b.map(n=>twin.get(n.uid)).filter(t=>t&&!vcFixed(t)&&o.effects.includes(t)),spots=kept.map(t=>o.effects.indexOf(t)).sort((x,y)=>x-y); // the same order, in the places they had
  const next=[...o.effects];kept.forEach((t,i)=>{next[spots[i]]=t});if(next.some((t,i)=>t!==o.effects[i]))o.effects=next}

// ---------- the viewer ----------
// a drag on the active layer that is recorded with stepPush when it ends: fwOpen before, fwLive after each change, fwEnd or fwUndo at the end
function fwOpen(L){const os=fwOthers(L);fwSes=os.length?{L,at:snapT(L),list:os.map(o=>({L:o,from:stateOf(o)}))}:null}
function fwBack(){if(fwSes)for(const q of fwSes.list){const {fx,kj,...t}=q.from;Object.assign(q.L,t)}}
function fwLive(){if(!fwSes)return;fwBack();const {fx,...to}=stateOf(fwSes.L);for(const q of fwSes.list)fwReplay(fwSes.L,fwSes.at,to,q.L)}
function fwUndo(){fwBack();fwSes=null}
// rotate and scale (G / the handles move the others themselves, see update): the same turn, the same factor; a typed scale is the scale all get
function fwTurn(n){if(!mv||mv.op==='move')return;const L=mv.L,t=mv.start;for(const {L:o,start:s} of mv.others){
  if(mv.op==='rotate'){for(const k of ['rot','rx','ry'])if(typeof s[k]==='number'&&(k==='rot'||o.d3))o[k]=round1(s[k]+(L[k]||0)-(t[k]||0));continue}
  for(const [k,a] of [['sx','x'],['sy','y'],['sz','z']]){if(typeof s[k]!=='number'||k==='sz'&&!(o.d3&&c3Deep(o)))continue;
    if(n===null&&L[k]===t[k]){o[k]=s[k];continue}
    o[k]=n!==null?((mv.axis?mv.axis===a:k!=='sz')?L[k]:s[k]):c3R3(s[k]*(t[k]?(L[k]??1)/t[k]:1))}}}
