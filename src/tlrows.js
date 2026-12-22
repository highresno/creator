// ---------- which value rows a layer shows in the timeline (Magnus 2026-12-21, thread "Plan Effect Nodes and layer values") ----------
// Every layer keeps its own set of open rows (view state, never saved, never undo):
//   a value id (KORDER entry or 'fx.<uid>.<pid>')  = that value's row is open
//   'grp:<id>'                                     = the group's header row shows (U U)
//   'exp:<id>'                                     = the group is expanded: every value in it, keyed or not
// Groups: 'au' (Audio, first, clips with sound), 'tf' (Transform, or Audio for an audio clip) and 'fx:<uid>' per effect, in render order.
// U = keyed values of the selected layers. U U = every group, closed. No P/S/R/T/E keys: Shift+A finds values (tlsearch.js).
// Pin (track) keeps the rows that are open; while pinned more can be opened. Unpinned rows close when the layer is deselected.
var tlRV=new WeakMap();
var tlRowSet=L=>{let s=tlRV.get(L);if(!s){s=new Set();tlRV.set(L,s)}return s};
var tlPinned=L=>!!trkOf(L.track).pin;
function tlGroups(L){const out=[];
  const tf=L.audioOnly?['volume']:['blend','opacity',...KORDER.filter(g=>g!=='opacity'&&g!=='volume')]; // Blend mode + Opacity first in Transform (Magnus 2026-12-21)
  if(L.audio&&!L.audioOnly)out.push({id:'au',label:'Audio',vals:['volume']}); // Audio always first, right under the layer (Magnus 2026-12-22)
  out.push({id:'tf',label:L.audioOnly?'Audio':'Transform',vals:tf});
  for(const e of L.effects||[])out.push({id:'fx:'+e.uid,e,label:fxName(e),vals:effectRowKeys(e)});
  return out}
var tlGroupOf=(L,g)=>tlGroups(L).find(G=>G.vals.includes(g));
// the rows for a set, in fixed order: per group its header, then all its values (expanded) or the ones in the set
function tlRowsFrom(L,set){const out=[];
  for(const G of tlGroups(L)){const hdr=set.has('grp:'+G.id),exp=hdr&&set.has('exp:'+G.id);
    if(hdr)out.push({L,g:'grp:'+G.id});
    for(const g of G.vals)if(exp||set.has(g))out.push({L,g,inG:hdr})}
  return out}
// what U opens: the keyed values, plus the Audio row of a clip with sound, which holds its speaker (Magnus 2026-12-22)
var tlUVals=L=>{const k=tlKeyed(L);return (L.audio||L.audioOnly)&&!k.includes('volume')?['volume',...k]:k};
var tlKeyed=L=>tlGroups(L).flatMap(G=>G.vals).filter(g=>L.keys&&L.keys[g]&&L.keys[g].length);
// what the timeline draws under a layer now
function tlRowsFor(L){return tlRowsFrom(L,tlRowSet(L))}
function tlRowsTick(){
  if(performance.now()-tlBarTap.t>400)for(const L of layers)if(!selSet.has(L)&&!tlPinned(L)&&!tlUHeld.has(L)){const s=tlRV.get(L);if(s&&s.size)s.clear()}}
function tlRowsSig(){return layers.map(L=>{const s=tlRV.get(L);return s&&s.size?L.uid+':'+[...s].join('.'):''}).join()+'|'+layers.map(L=>(L.effects||[]).map(e=>e.uid+(e.enabled?'':'-')+(e.name||'')).join('.')).join()+'|'+(sel?sel.uid+'@'+(typeof P!=='undefined'?P.selected:''):'')}
// U over the timeline (was double-click a clip, Magnus 2026-12-22): open the keyed values of the selected layers, or close everything open
// a PINNED layer never closes this way (Magnus): double-click only adds its keyed values; unpin to close
function tlDblOpen(set){const anyOpen=set.some(L=>!tlPinned(L)&&tlRowSet(L).size);
  for(const L of set){const s=tlRowSet(L);if(tlPinned(L)){for(const g of tlUVals(L))s.add(g);continue}s.clear();if(!anyOpen)for(const g of tlUVals(L))s.add(g)}
  tlRender(true)}
// U U (was Ctrl+double-click): every group of the layer, closed (Magnus). Again = close.
function tlCtrlDblOpen(set){const anyOpen=set.some(L=>!tlPinned(L)&&tlRowSet(L).has('grp:tf'));
  for(const L of set){const s=tlRowSet(L);if(tlPinned(L)){for(const G of tlGroups(L))s.add('grp:'+G.id);continue}s.clear();if(!anyOpen)for(const G of tlGroups(L))s.add('grp:'+G.id)}
  tlRender(true)}
function tlRowClose(L,g){const s=tlRowSet(L);
  if(g.startsWith('grp:')){const id=g.slice(4),G=tlGroups(L).find(x=>x.id===id);s.delete(g);s.delete('exp:'+id);if(G)for(const v of G.vals)s.delete(v)}
  else{const G=tlGroupOf(L,g); // closing one row of an open group: the others stay open on their own
    if(G&&s.has('grp:'+G.id)&&s.delete('exp:'+G.id))for(const v of G.vals)s.add(v);s.delete(g)}
  tlRender(true)}
var TL_CHEV='<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M9.00005 6C9.00005 6 15 10.4189 15 12C15 13.5812 9 18 9 18"/></svg>'; // ArrowRight01Icon
// a group header row: chevron, (effect icon), name, (eye for effects). Click = open/close the group; for an effect also picks it
// in Properties (two presses = open it there, like everywhere). Right-click = the effect menu, or Close group.
function tlGrpRow(L,g,y,several,tr){
  const id=g.slice(4),G=tlGroups(L).find(x=>x.id===id);if(!G)return;const s=tlRowSet(L),exp=s.has('exp:'+id),e=G.e;
  const act=e&&L===sel&&P.selected===e.uid;
  const sn=el('div','tl-name sub fxr grp'+(exp?' exp':'')+(e&&!e.enabled?' off':'')+(act?' act':''));sn.dataset.uid=L.uid;sn.dataset.g=g;place(sn,y,SH);
  const ch=el('span','tl-chev');ch.innerHTML=TL_CHEV;sn.append(ch);
  if(e){const ic=el('span','tl-fxi');ic.innerHTML=cmdIcon('effect.'+e.effect)||'';sn.append(ic)}
  const nm=el('span','tl-fxn');tlNameParts(nm,several&&L,[[G.label,e&&['fx',e.uid]]]);if(e&&e.name){const ty=el('i','tl-fxt');ty.textContent=lbl('effect.'+e.effect);nm.append(ty)}sn.append(nm);
  if(e){const eye=el('button','tl-pb');eye.innerHTML=e.enabled?TL_EYE:TL_EYE_OFF;const tip=e.enabled?'Turn effect off':'Turn effect on';eye.dataset.tip=tip;eye.setAttribute('aria-label',tip);
    eye.addEventListener('pointerdown',ev=>ev.stopPropagation());eye.addEventListener('mousedown',ev=>ev.stopPropagation());
    eye.addEventListener('click',ev=>{ev.stopPropagation();if(tlLocked(L))return;if(sel!==L)tlSelect(L);pChange((e.enabled?'turn off ':'turn on ')+lbl('effect.'+e.effect),()=>{e.enabled=!e.enabled},true);dirty=true;tlRender(true)});sn.append(eye)}
  names.append(sn);
  const sr=el('div','tl-row sub fxr grp');sr.dataset.uid=L.uid;sr.dataset.g=g;place(sr,y,SH);
  if(e){const line=el('i','tl-fxl');if(L.color)line.style.setProperty('--lc',labelCss(L.color));line.style.left=fx2px(L.in)+'px';line.style.width=Math.max(2,(L.out-L.in)*ppf())+'px';sr.append(line)}
  if(tlTrackColor(tr))for(const x of [sn,sr]){x.classList.add('tc');x.style.setProperty('--tc',labelCss(tlTrackColor(tr)))}
  tracks.append(sr);
  for(const x of [sn,sr]){
    x.addEventListener('pointerdown',ev=>{if(ev.button===0)ev.stopPropagation()});
    // press = open / close on release (so a drag never toggles it); drag an effect = sort the layer's effects (reorder.js)
    const flip=()=>{s.has('exp:'+id)?s.delete('exp:'+id):s.add('exp:'+id);tlRender(true)};
    const press=ev=>{if(ev.target.closest('[data-rn]'))tlGrpWait=setTimeout(flip,300);else flip();if(e){L.view=e.uid;fxPress(e.uid)}tlRender(true)};
    x.addEventListener('mousedown',ev=>{if(ev.button===0)ev.stopPropagation()});
    x.addEventListener('pointerdown',ev=>{if(ev.button!==0||tlLocked(L))return;tlGrpKeep();if(!selSet.has(L))tlSelect(L);
      if(!e||e.effect==='text'){press(ev);return}
      sortDrag(ev,{key:id,tap:()=>press(ev),items:()=>tlFxItems(L),box:()=>tlSortBox(()=>tlFxItems(L)),drop:order=>fxReorder(L,order.map(k=>k.slice(3)))})});
    x.addEventListener('click',ev=>ev.stopPropagation());x.addEventListener('dblclick',ev=>ev.stopPropagation());
    x.addEventListener('contextmenu',ev=>{ev.preventDefault();ev.stopPropagation();
      const close={label:'Close group',action:()=>tlRowClose(L,g)};
      if(e){L.view=e.uid;if(sel!==L)tlSelect(L);fxPick(e.uid,false);const f=findFx(e.uid);if(f){effectMenu(f,ev.clientX,ev.clientY);return}}
      openMenu(ev.clientX,ev.clientY,[close])})}
}
// opening a group moves the rows, so a press on a NAME in its header waits until it cannot be a double-click (rename.js) any more
let tlGrpWait=0;const tlGrpKeep=()=>clearTimeout(tlGrpWait);
// the layer's effects as they stand in the timeline: a header with its open value rows, name column and lane together
function tlFxItems(L){const out=new Map();
  for(const n of [...names.children,...tracks.children]){if(n.dataset.uid!==L.uid||!n.dataset.g)continue;const g=n.dataset.g,G=g.startsWith('grp:')?tlGroups(L).find(q=>q.id===g.slice(4)):tlGroupOf(L,g);
    if(!G||!G.e||G.e.effect==='text')continue;if(!out.has(G.id))out.set(G.id,{key:G.id,els:[]});out.get(G.id).els.push(n)}
  return [...out.values()]}
// the timeline's rows are placed, not scrolled: while sorting this moves them, and the view follows when it is done
function tlSortBox(items){let v=0;const list=items(),r=names.getBoundingClientRect(),q=list.flatMap(x=>x.els.map(n=>n.getBoundingClientRect())),
    lo=Math.min(0,...q.map(b=>b.top-r.top)),hi=Math.max(0,...q.map(b=>b.bottom-r.bottom));
  return {getBoundingClientRect:()=>names.getBoundingClientRect(),get scrollTop(){return v},
    set scrollTop(to){to=Math.max(lo,Math.min(hi,to));const d=v-to;v=to;for(const n of [...names.children,...tracks.children])if(n.matches('.tl-name,.tl-row,.sr-slot'))n.style.top=(parseFloat(n.style.top)||0)+d+'px'},
    done(){if(v){tl.fit=false;tl.y0+=v/ry()}tlRender(true)}}}
// the label of a value row: inside its group header only the value, alone "Effect · Value" for effect values
// as parts, so every name in it can be renamed on its own: [text, [kind, id]]
function tlRowParts(L,g,inG){if(g==='blend')return [[lbl('param.blend')]];/* the sound row is called Audio (Magnus 2026-12-22); its value is still Volume */if(g==='volume')return [[inG?'Volume':'Audio']];if(!g.startsWith('fx.'))return [[KLABEL[g]]];const e=fxKInst(L,g),k=fxKG(g),G=e&&e.effect==='effect_nodes'&&ngOf(e),inp=G&&G.inputs.find(x=>x.pid===k.pid);
  return [...(!inG&&e?[[fxName(e),['fx',e.uid]]]:[]),[KLABEL[g],inp&&['input',G.id+'/'+inp.id]]]}
function tlNameParts(box,L,parts){if(L)parts=[[L.name,['layer',L.uid]],...parts];
  parts.forEach(([text,key],i)=>{if(i)box.append(' · ');const s=el('span');s.textContent=text;if(key)InlineName.mark(s,...key);box.append(s)})}

// U = keyed values, U U = every group closed (Magnus 2026-12-22, like After Effects). The first U acts at once;
// a second U within 350 ms puts the rows back as they were before the first and opens the groups instead.
var tlULast=0,tlUSnap=null;
// rows opened with U / U U stay open until U closes them, also when the layer is deselected (Magnus 2026-12-22)
var tlUHeld=new WeakSet();
function tlUHold(set){for(const L of set){if(tlRowSet(L).size)tlUHeld.add(L);else tlUHeld.delete(L)}}
function tlUKey(){const set=[...selSet].filter(L=>L&&L!==comp&&layers.includes(L));if(!set.length)return;const now=performance.now();
  if(tlUSnap&&now-tlULast<350){for(const [L,s] of tlUSnap)tlRV.set(L,new Set(s));tlUSnap=null;tlULast=0;tlCtrlDblOpen(set);tlUHold(set);return}
  tlUSnap=set.map(L=>[L,[...tlRowSet(L)]]);tlULast=now;tlDblOpen(set);tlUHold(set)}
