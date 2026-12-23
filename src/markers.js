// ===== MARKERS (Magnus 2026-12-21, thread "Make timeline markers usable") =====
// A marker = {id, f, d, name, color}. d = length in frames (0 = a point).
// Comp markers: comp.markers, f = comp frame. They sit in the time ruler and stay put in time.
// Layer markers: L.markers, f = frames from the clip's start. They sit on the clip and move with it.
// Marker arrays are never changed in place: every edit makes a new array, so undo can keep the old one.
// Verbs (no new plain keys): click selects, drag or G moves (Ctrl snaps), X/Delete deletes, F2 or double-click the name renames
// inline, double-click the marker = playhead to it, drag the end handle = length, right-click = menu.
// Shift+M: over the ruler always a comp marker; elsewhere on the selected clips under the playhead, else the comp (Magnus).
var mkSel=new Set(),mkN=0,mkBusy=null,mkTap={k:'',t:0};
const mkId=()=>'m'+Date.now().toString(36)+(mkN++).toString(36);
// old markers were bare frame numbers: turn them into objects once (no undo step)
function mkList(o){const a=o&&o.markers;if(!Array.isArray(a))return [];if(a.every(m=>m&&typeof m==='object'&&m.id))return a;
  const out=a.map(m=>typeof m==='number'?{id:mkId(),f:m,d:0,name:'',color:null}:{d:0,name:'',color:null,...m,id:m.id||mkId()});o.markers=out;return out}
const mkKey=(o,m)=>(o===comp?'c':o.uid)+'~'+m.id;
const mkAbs=(o,m)=>o===comp?m.f:o.in+m.f;
const mkOwners=()=>[comp,...layers.filter(L=>!tlHidden(L))];
function mkFind(k){const [u,id]=k.split('~'),o=u==='c'?comp:layers.find(L=>L.uid===u);const m=o&&mkList(o).find(x=>x.id===id);return m?{o,m}:null}
const mkPicked=()=>[...mkSel].map(mkFind).filter(Boolean);
const mkColor=m=>m.color?labelCss(m.color):'var(--accent)';
// one undo step for any number of owners: changes = Map owner -> new array
function mkCommit(changes,label,from){const list=[...changes].map(([o,arr])=>({L:o,from:{markers:from&&from.has(o)?from.get(o):o.markers||[]},to:{markers:arr}}));
  pushMulti(list,label);for(const [o,arr] of changes)o.markers=arr;dirty=true;tlRender(true)}
const mkCanEdit=o=>o===comp||!tlLocked(o);
// ---------- add (Shift+M) ----------
function mkAdd(){const ov=document.elementFromPoint(lastPtr[0],lastPtr[1]),overRuler=!!(ov&&ov.closest('#timelineHost .tl-head'));
  const ls=overRuler?[]:kmSelLayers().filter(L=>mkCanEdit(L)&&T>=L.in&&T<L.out),owners=ls.length?ls:[comp],ch=new Map(),pick=new Set();
  for(const o of owners){const f=o===comp?T:T-o.in,a=mkList(o),hit=a.find(m=>m.f===f);
    if(hit){pick.add(mkKey(o,hit));continue} // a marker is already there: select it (delete is X)
    const m={id:mkId(),f,d:0,name:'',color:null};ch.set(o,[...a,m].sort((x,y)=>x.f-y.f));pick.add(mkKey(o,m))}
  mkSel=pick;tlKsel.clear();if(ch.size)mkCommit(ch,'add marker');else tlRender(true)}
// ---------- delete (X / Delete) ----------
function mkDelete(keys){const ps=(keys||[...mkSel]).map(mkFind).filter(p=>p&&mkCanEdit(p.o));if(!ps.length)return false;const ch=new Map();
  for(const {o,m} of ps)ch.set(o,(ch.get(o)||mkList(o)).filter(x=>x.id!==m.id));for(const p of ps)mkSel.delete(mkKey(p.o,p.m));mkCommit(ch,ps.length>1?'delete markers':'delete marker');return true}
function mkDeleteAll(o){if(!mkList(o).length)return;for(const k of [...mkSel])if(k.startsWith((o===comp?'c':o.uid)+'~'))mkSel.delete(k);mkCommit(new Map([[o,[]]]),'delete all markers')}
// ---------- edit one field of the given markers ----------
function mkSetField(ps,fn,label){const ch=new Map();for(const {o,m} of ps){if(!mkCanEdit(o))continue;ch.set(o,(ch.get(o)||mkList(o)).map(x=>x.id===m.id?fn({...x}):x))}if(ch.size)mkCommit(ch,label)}
// ---------- move: drag or G. Live preview, one undo step, Ctrl snaps, right-click / Esc cancels ----------
const mkEdgeT=()=>[T,comp.rs,comp.re+1,...layers.filter(o=>!tlHidden(o)).flatMap(o=>[o.in,o.out])];
function visibleMarkers(owner){
  const markers=mkList(owner);
  if(owner===comp)return markers;
  return markers.filter(marker=>marker.f>=0 && marker.f<owner.out-owner.in);
}
function mkTargets(skip){const out=[];for(const o of mkOwners())for(const m of visibleMarkers(o)){if(skip&&skip.has(mkKey(o,m)))continue;const a=mkAbs(o,m);out.push(a);if(m.d)out.push(a+m.d)}return out}
function mkMove(opt){const ps=mkPicked().filter(p=>mkCanEdit(p.o));if(!ps.length||mkBusy)return;play(false);
  const from=new Map(),skip=new Set(ps.map(p=>mkKey(p.o,p.m)));for(const p of ps)from.set(p.o,p.o.markers);
  const x0=opt.x0,refs=ps.flatMap(p=>{const a=mkAbs(p.o,p.m);return p.m.d?[a,a+p.m.d]:[a]}),targets=[...mkEdgeT(),...tlKeyTargets(new Set()),...mkTargets(skip)];
  let df=0,moved=!opt.drag;document.body.classList.add('tl-drag');
  const apply=()=>{for(const [o,a] of from)o.markers=a.map(x=>{const p=ps.find(q=>q.o===o&&q.m.id===x.id);if(!p)return x;
      const lo=0,hi=o===comp?Infinity:Math.max(0,o.out-o.in-1);return {...x,f:Math.min(hi,Math.max(lo,x.f+df))}}).sort((a,b)=>a.f-b.f);dirty=true;mkDraw(true)};
  const mv=e=>{const dx=e.clientX-x0;if(!moved&&Math.abs(dx)<3)return;moved=true;df=Math.round(dx/ppf());
    if(e.ctrlKey){const s=tlBestSnap(refs.map(r=>r+df),targets);if(s){df+=s.d;tlSnapShow(s.at)}else tlSnapShow(null)}else tlSnapShow(null);apply()};
  const end=ok=>{removeEventListener('pointermove',mv,true);removeEventListener('pointerup',up,true);removeEventListener('pointerdown',pd,true);
    document.body.classList.remove('tl-drag');tlSnapShow(null);opCancel=null;mkBusy=null;
    if(moved)mkTap={k:'',t:0}; // a press that moved a marker never starts a double-click
    if(!ok||!df){for(const [o,a] of from)o.markers=a;dirty=true;tlRender(true);return}
    const ch=new Map();for(const o of from.keys())ch.set(o,o.markers);for(const [o,a] of from)o.markers=a;mkCommit(ch,ps.length>1?'move markers':'move marker')};
  const up=()=>{if(opt.drag)end(true)},pd=e=>{if(!opt.drag&&e.button===0){e.preventDefault();e.stopPropagation();end(true)}};
  mkBusy={end};opCancel=()=>end(false);addEventListener('pointermove',mv,true);addEventListener('pointerup',up,true);if(!opt.drag)addEventListener('pointerdown',pd,true)}
// drag the end handle = length (Ctrl snaps the end)
function mkLength(o,m,e){if(!mkCanEdit(o))return;play(false);const from=new Map([[o,o.markers]]),a0=mkAbs(o,m),targets=[...mkEdgeT(),...tlKeyTargets(new Set()),...mkTargets(new Set([mkKey(o,m)]))];
  const box=e.target.closest('.mk-lane,.tl-bar').getBoundingClientRect(),toF=x=>o===comp?px2f(x-box.left):(x-box.left)/box.width*(o.out-o.in)+o.in;
  let d=m.d;document.body.classList.add('tl-drag');
  const mv=ev=>{let end=Math.round(toF(ev.clientX));if(ev.ctrlKey){const s=tlBestSnap([end],targets);if(s){end+=s.d;tlSnapShow(s.at)}else tlSnapShow(null)}else tlSnapShow(null);
    const hi=o===comp?Infinity:o.out;d=Math.max(0,Math.min(hi,end)-a0);o.markers=from.get(o).map(x=>x.id===m.id?{...x,d}:x);dirty=true;mkDraw(true)};
  const end=ok=>{removeEventListener('pointermove',mv,true);removeEventListener('pointerup',up,true);document.body.classList.remove('tl-drag');tlSnapShow(null);opCancel=null;mkBusy=null;
    const now=o.markers;o.markers=from.get(o);if(ok&&d!==m.d)mkCommit(new Map([[o,now]]),'marker length');else{dirty=true;tlRender(true)}};
  const up=()=>end(true);mkBusy={end};opCancel=()=>end(false);addEventListener('pointermove',mv,true);addEventListener('pointerup',up,true)}
// ---------- rename inline, where the name stands ----------
InlineName.kind('marker',{picked:()=>{const was=new Set(mkSel);return {keys:mkPicked().sort((a,b)=>mkAbs(a.o,a.m)-mkAbs(b.o,b.m)).map(p=>'marker:'+mkKey(p.o,p.m)),back:()=>{mkSel=was;mkDraw(true)}}},
  show:k=>{const p=mkFind(k);if(p){tlReveal(p.o===comp?null:p.o.track,mkAbs(p.o,p.m),cssPx('--mk-name-max'));mkDraw(true)}},
  orig:()=>'',empty:true,get:k=>{const p=mkFind(k);return p&&mkCanEdit(p.o)?p.m.name||'':null},set:(k,v)=>{const p=mkFind(k);if(p)mkSetField([p],x=>(x.name=v,x),'rename marker')}});
function mkRename(k){const p=mkFind(k);if(!p||!mkCanEdit(p.o))return;if(!mkSel.has(k)){mkSel=new Set([k]);mkDraw(true)}
  InlineName.open('marker',k,{within:'#timelineHost'})}
// ---------- colour: the clip label colours + the ONE colour picker ----------
function mkColorMenu(ps,x,y){if(!ps.length)return;const cur=ps[0].m.color,set=c=>mkSetField(ps,m=>(m.color=c,m),'marker colour'),custom=cur&&cur[0]==='#';
  openMenu(x,y,[{label:'None',checked:!cur,action:()=>set(null)},...TL_LABELS.map(c=>({label:c[0].toUpperCase()+c.slice(1),swatch:labelCss(c),checked:cur===c,action:()=>set(c)})),'sep',
    {label:'Custom…',swatch:custom?cur:'',checked:custom,action:()=>mkPick(ps,x,y)}])}
function mkPick(ps,x,y){if(!window.CreatePicker)return;const from=new Map(ps.map(p=>[p.o,p.o.markers])),ids=new Set(ps.map(p=>p.m.id));
  const a=el('div','tl-pickat');a.style.left=x+'px';a.style.top=y+'px';document.body.append(a);
  const c0=ps[0].m.color,hex0=c0&&c0[0]==='#'?c0:(()=>{const p=el('i');p.style.color=c0?labelCss(c0):'var(--accent)';document.body.append(p);const m=getComputedStyle(p).color.match(/[\d.]+/g);p.remove();return '#'+m.slice(0,3).map(v=>(+v).toString(16).padStart(2,'0')).join('')})();
  const paint=hex=>{for(const [o,arr] of from)o.markers=arr.map(m=>ids.has(m.id)?{...m,color:hex}:m);mkDraw(true)};
  CreatePicker.open({anchor:a,hex:hex0,onChange:paint,onClose:ok=>{a.remove();const ch=new Map([...from.keys()].map(o=>[o,o.markers]));for(const [o,arr] of from)o.markers=arr;if(ok)mkCommit(ch,'marker colour');else mkDraw(true)}})}
// ---------- go to, next / previous, Start/End from a range ----------
function mkGo(o,m){play(false);setT(mkAbs(o,m));tlRender(true)}
function mkAll(){const out=[];for(const o of mkOwners())for(const m of visibleMarkers(o))out.push({o,m,a:mkAbs(o,m)});return out.sort((x,y)=>x.a-y.a)}
function mkStep(dir){const all=mkAll(),f=dir>0?all.find(p=>p.a>T):[...all].reverse().find(p=>p.a<T);if(!f){toast(dir>0?'No marker after the playhead':'No marker before the playhead');return}mkSel=new Set([mkKey(f.o,f.m)]);mkGo(f.o,f.m)}
function mkGotoMenu(x,y){const all=mkAll();if(!all.length){toast('No markers');return}
  openMenu(x,y,all.map(p=>({label:(p.m.name||'Marker')+(p.o===comp?'':' · '+p.o.name),kbd:tc(p.a),swatch:p.m.color?labelCss(p.m.color):'',action:()=>{mkSel=new Set([mkKey(p.o,p.m)]);mkGo(p.o,p.m)}})))}
function mkRange(p){if(!p||!p.m.d)return;const a=mkAbs(p.o,p.m),from={rs:comp.rs,re:comp.re},to={rs:a,re:a+p.m.d-1};pushMulti([{L:comp,from,to}],'Start/End from marker');Object.assign(comp,to);compChanged();tlRender(true)}
// ---------- right-click menus ----------
function mkMenu(o,m,x,y){const k=mkKey(o,m);if(!mkSel.has(k)){mkSel=new Set([k]);mkDraw(true)}const ps=mkPicked(),one=ps.length===1;
  openMenu(x,y,[{label:'Rename…',kbd:'F2',action:()=>mkRename(k)},...InlineName.numberItem('marker'),{label:'Colour…',action:()=>mkColorMenu(ps,x,y)},{label:'Go to marker',action:()=>mkGo(o,m)},
    {label:'Set Start/End from marker',disabled:!(one&&m.d),action:()=>mkRange({o,m})},{label:'Remove length',disabled:!ps.some(p=>p.m.d),action:()=>mkSetField(ps,x=>(x.d=0,x),'marker length')},'sep',
    {label:ps.length>1?'Delete markers':'Delete marker',kbd:'X',action:()=>mkDelete()},{label:o===comp?'Delete all comp markers':'Delete all markers on this layer',action:()=>mkDeleteAll(o)}])}
// ---------- drawing: comp markers in the ruler + a line through the tracks, layer markers on their clips ----------
const mkHost=()=>document.getElementById('timelineHost');
let mkLane=null,mkLines=null,mkSig='';
function mkEl(o,m,box){const k=mkKey(o,m),d=el('div','mk'+(mkSel.has(k)?' sel':'')+(m.d?' rng':''));d.dataset.k=k;d.style.setProperty('--mk-c',mkColor(m));
  const t=el('i','mk-t'),n=el('span','mk-n');n.textContent=m.name||'';InlineName.mark(n,'marker',k);d.append(t);if(m.d)d.append(el('i','mk-r'));d.append(n);
  if(m.d||mkSel.has(k))d.append(el('i','mk-e'));if(m.name)d.dataset.tip=m.name;return d}
function mkDraw(force){const h=mkHost();if(!h||!h.isConnected||!comp)return;const head=h.querySelector('.tl-head'),rows=h.querySelector('.tl-rows');if(!head||!rows)return;
  if(!mkLane||!mkLane.isConnected){mkLane=el('div','mk-lane');head.append(mkLane);mkLines=el('div','mk-lines');h.append(mkLines)}
  for(const k of [...mkSel])if(!mkFind(k))mkSel.delete(k);
  const nw=tlNameW(),W=tlW(),cm=mkList(comp),sig=JSON.stringify([cm,[...mkSel],tl.f0,tl.z,nw,W,head.offsetHeight]);
  if(force||sig!==mkSig){mkSig=sig;mkLane.style.left=nw+'px';mkLane.textContent='';mkLines.textContent='';mkLines.style.top=head.offsetHeight+'px';
    for(const m of cm){const x=fx2px(m.f),w=m.d*ppf();if(x+w<-200||x>W+10)continue;const d=mkEl(comp,m);d.style.left=x+'px';d.style.width=w+'px';mkLane.append(d);
      for(const lx of m.d?[x,x+w]:[x]){if(lx<0||lx>W)continue;const ln=el('i','mk-line'+(mkSel.has(mkKey(comp,m))?' sel':''));ln.style.setProperty('--mk-c',mkColor(m));ln.style.left=(nw+lx)+'px';mkLines.append(ln)}
      if(m.d){const b=el('i','mk-band');b.style.setProperty('--mk-c',mkColor(m));b.style.left=(nw+Math.max(0,x))+'px';b.style.width=Math.max(0,Math.min(W,x+w)-Math.max(0,x))+'px';mkLines.append(b)}}}
  for(const b of h.querySelectorAll('.tl-bar[data-uid]')){const L=layers.find(x=>x.uid===b.dataset.uid);if(!L)continue;const a=mkList(L),dur=Math.max(1,L.out-L.in);
    const s=JSON.stringify([a,dur,[...mkSel].filter(k=>k.startsWith(L.uid+'~'))]);if(!force&&b.dataset.mk===s)continue;b.dataset.mk=s;
    for(const x of b.querySelectorAll(':scope>.mk'))x.remove();
    for(const m of a){if(m.f<0||m.f>=dur)continue;const d=mkEl(L,m);d.classList.add('lay');d.style.left=(m.f/dur*100)+'%';d.style.width=(Math.min(m.d,dur-m.f)/dur*100)+'%';b.append(d)}}}
(function mkLoop(){requestAnimationFrame(mkLoop);try{mkDraw(false)}catch(e){}})();
// ---------- pointer: select, move, length, rename, go to ----------
addEventListener('pointerdown',e=>{if(e.button!==0||mkBusy)return;const h=mkHost();if(!h||!e.target.closest||!e.target.closest('#timelineHost'))return;
  const d=e.target.closest('.mk');if(!d){if(mkSel.size){mkSel.clear();mkDraw(true)}return}
  e.preventDefault();e.stopPropagation();const k=d.dataset.k,p=mkFind(k);if(!p)return;
  if(e.target.closest('.mk-e')){mkSel=new Set([k]);mkTap={k:'',t:0};mkLength(p.o,p.m,e);return} // the length handle never counts as a double-click
  const now=performance.now(),dbl=mkTap.k===k&&now-mkTap.t<400;mkTap={k,t:now};
  if(dbl){mkTap={k:'',t:0};mkGo(p.o,p.m);return}
  const add=e.shiftKey||e.ctrlKey||e.metaKey;if(add){mkSel.has(k)?mkSel.delete(k):mkSel.add(k);mkDraw(true);if(!mkSel.has(k))return}else if(!mkSel.has(k))mkSel=new Set([k]);
  tlKsel.clear();mkDraw(true);mkMove({drag:true,x0:e.clientX})},true);
// right-click a marker = the ONE marker menu, comp or layer alike (Magnus 2026-12-22). Capture phase: a layer marker sits on
// its clip, and the clip's own menu (tlHost) must never take the press first.
addEventListener('contextmenu',e=>{const d=e.target.closest&&e.target.closest('#timelineHost div.mk');if(!d)return;const p=mkFind(d.dataset.k);
  e.preventDefault();e.stopPropagation();if(p)mkMenu(p.o,p.m,e.clientX,e.clientY)},true);
addEventListener('contextmenu',e=>{
  const hd=e.target.closest&&e.target.closest('#timelineHost .tl-head');if(!hd||!comp||e.target.closest('.tl-tc'))return;e.preventDefault();e.stopPropagation();
  const r=hd.querySelector('.tl-ruler').getBoundingClientRect(),f=Math.max(0,Math.round(px2f(e.clientX-r.left)));
  openMenu(e.clientX,e.clientY,[{label:'Add marker here',action:()=>{const old=T;T=f;mkAddComp();T=old;tlRender(true)}},{cmd:'marker.goto',action:()=>mkGotoMenu(e.clientX,e.clientY)},'sep',
    {cmd:'marker.delete_comp'}])});
function mkAddComp(){const a=mkList(comp),hit=a.find(m=>m.f===T);if(hit){mkSel=new Set([mkKey(comp,hit)]);mkDraw(true);return}const m={id:mkId(),f:T,d:0,name:'',color:null};mkSel=new Set([mkKey(comp,m)]);mkCommit(new Map([[comp,[...a,m].sort((x,y)=>x.f-y.f)]]),'add marker')}
// ---------- keys (called first by kmDown): only while markers are selected, over the timeline ----------
function mkKeyDown(e,mods,panel){
  if(mkBusy){if(e.code==='Enter'||e.code==='NumpadEnter'){e.preventDefault();mkBusy.end(true)}else if(e.code==='Escape'){e.preventDefault();mkBusy.end(false)}return true}
  if(panel!=='timeline'||!mkSel.size||mods)return false;
  if(e.code==='KeyG'){e.preventDefault();mkMove({drag:false,x0:lastPtr[0]});return true}
  if(e.code==='KeyX'||e.code==='Delete'){e.preventDefault();mkDelete();return true}
  if(e.code==='F2'){e.preventDefault();mkRename([...mkSel][mkSel.size-1]);return true}
  if(e.code==='Escape'){mkSel.clear();mkDraw(true);return false}
  return false}
// ---------- commands (search; greyed outside the timeline / viewer) ----------
COMMANDS.push(
  {id:'marker.delete',name:'Delete selected markers',aliases:['marker','remove'],panels:['timeline'],run:()=>{if(!mkDelete())toast('No marker selected')}},
  {id:'marker.rename',name:'Rename marker',kbd:'F2',aliases:['marker','name'],panels:['timeline'],run:()=>{if(mkSel.size)mkRename([...mkSel][mkSel.size-1]);else toast('No marker selected')}},
  {id:'marker.colour',name:'Marker colour…',aliases:['marker','color','label'],panels:['timeline'],run:()=>{const ps=mkPicked();if(ps.length)mkColorMenu(ps,lastPtr[0],lastPtr[1]);else toast('No marker selected')}},
  {id:'marker.goto',name:'Go to marker…',aliases:['marker','jump','find'],panels:['timeline','viewer'],run:()=>mkGotoMenu(lastPtr[0],lastPtr[1])},
  {id:'marker.next',name:'Go to next marker',aliases:['marker','jump'],panels:['timeline','viewer'],run:()=>mkStep(1)},
  {id:'marker.prev',name:'Go to previous marker',aliases:['marker','jump','back'],panels:['timeline','viewer'],run:()=>mkStep(-1)},
  {id:'marker.select_all',name:'Select all markers',aliases:['marker'],panels:['timeline'],run:()=>{mkSel=new Set(mkAll().map(p=>mkKey(p.o,p.m)));tlKsel.clear();mkDraw(true)}},
  {id:'marker.range',name:'Set Start/End from marker',aliases:['marker','range','work area','loop'],panels:['timeline'],run:()=>{const p=mkPicked().find(p=>p.m.d);if(p)mkRange(p);else toast('Select a marker with a length')}},
  {id:'marker.delete_comp',name:'Delete all comp markers',aliases:['marker','clear'],panels:['timeline'],run:()=>mkDeleteAll(comp)},
  {id:'marker.delete_clips',name:'Delete markers on selected clips',aliases:['marker','clear'],panels:['timeline','viewer'],run:()=>{const ls=kmSelLayers().filter(L=>mkCanEdit(L)&&mkList(L).length);if(!ls.length){toast('No markers on the selected clips');return}
    for(const k of [...mkSel])if(ls.some(L=>k.startsWith(L.uid+'~')))mkSel.delete(k);mkCommit(new Map(ls.map(L=>[L,[]])),'delete markers')}});
