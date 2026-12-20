// ---------- effects as rows under the layer (Magnus 2026-12-20, from the "Prototype - Effects" artifact) ----------
// E over the timeline (or the search command) shows the effects of the selected layers as rows under the layer, one per
// effect in render order: icon, name, on/off. Click a row = select that effect (closes the open one in Properties if it is
// another); double-click = open it in Properties (Magnus 2026-12-20: opening always takes a double-click). Right-click = the effect menu. Like P/S/R/T/A (Magnus 2026-12-20) the rows close again on E, Esc, or as soon as the selection changes (view state, not undo; L.fxShow).
// under each effect row come its keyed values (Magnus 2026-12-20: the blur can be animated), same keyframe rows as transform
function tlFxRows(L){if(!L.fxShow||!L.effects||!L.effects.length)return [];
  return L.effects.flatMap(e=>[{L,g:'fx:'+e.uid},...paramsOf(e.effect).filter(p=>p.type==='number').map(p=>'fx.'+e.uid+'.'+p.id)
    .filter(g=>L.keys&&L.keys[g]&&L.keys[g].length).map(g=>{fxKReg(g,lbl('param.'+fxKG(g).pid));return {L,g}})])}
// keyed effect values in effect order, for the layer's own keyframe rows (double-click a clip, pin, solo: Magnus 2026-12-20)
function tlFxKeyed(L){return (L.effects||[]).flatMap(e=>paramsOf(e.effect).filter(p=>p.type==='number').map(p=>'fx.'+e.uid+'.'+p.id))
  .filter(g=>L.keys[g]&&L.keys[g].length).map(g=>{fxKReg(g,lbl('param.'+fxKG(g).pid));return g})}
// under its effect row (E) a key row says only the value; among the layer's rows it says which effect too
function tlFxLabel(L,g){const e=fxKInst(L,g);return (!L.fxShow&&e?fxName(e)+' · ':'')+KLABEL[g]}
// value fields on an effect's keyframe row, like TL_VALS for transform (timeline.js tlValFields)
function tlFxVals(L,g){const k=fxKG(g),e=k&&fxKInst(L,g),p=e&&paramsOf(e.effect).find(x=>x.id===k.pid);if(!p)return [];
  const hi=p.hardMax??p.softMax??1e5,lo=p.min??-1e5;
  return [[p.id,p.unit||'',()=>e.values[p.id],(L2,v)=>{e.values[p.id]=clamp(v,lo,hi)},lo,hi,p.drag||(hi-lo>200?1:.1),p.snap||(hi-lo>200?10:1)]]}
let tlFxSel=null; // selection the rows were opened for; any other selection closes them (same as tlShowSel for P)
function tlFxClose(){tlFxSel=null;let any=false;for(const L of layers)if(L.fxShow){L.fxShow=false;any=true}return any}
function tlFxToggle(){const ls=selSet.size?[...selSet]:sel?[sel]:[];if(!ls.length)return;const open=!ls.every(L=>L.fxShow);tlFxClose();if(open){for(const L of ls)L.fxShow=true;tlFxSel=tlSelKey()}tlRender(true)}
addEventListener('keydown',e=>{if(e.key==='Escape'&&layers.some(L=>L.fxShow)){tlFxClose();tlRender(true)}});
function tlFxSig(){
  if(layers.some(L=>L.fxShow)){if(tlFxSel===null)tlFxSel=tlSelKey();else if(tlSelKey()!==tlFxSel)tlFxClose()}else tlFxSel=null;
  return layers.map(L=>L.fxShow?L.uid+':'+L.effects.map(e=>e.uid+(e.enabled?'':'-')+(e.preset||'')+(e.name||'')).join('.')+(L===sel?'@'+P.selected+'/'+(L.fxExp||''):''):'').join()}
function tlFxOpen(L,uid,open){if(tlLocked(L))return;L.view=uid;tlSelect(L);if(L.fxShow)tlFxSel=tlSelKey();fxPick(uid,!!open)}
function tlFxRow(L,g,y,several,tr){
  const uid=g.slice(3),e=L.effects.find(x=>x.uid===uid);if(!e)return;
  const act=L===sel&&P.selected===uid;
  const sn=el('div','tl-name sub fxr'+(e.enabled?'':' off')+(act?' act':''));sn.dataset.uid=L.uid;sn.dataset.g=g;place(sn,y,SH);
  const ic=el('span','tl-fxi');ic.innerHTML=cmdIcon('effect.'+e.effect)||'';
  const nm=el('span','tl-fxn');nm.textContent=(several?L.name+' · ':'')+fxName(e);if(e.name){const ty=el('i','tl-fxt');ty.textContent=lbl('effect.'+e.effect);nm.append(ty)}
  const eye=el('button','tl-pb');eye.innerHTML=e.enabled?TL_EYE:TL_EYE_OFF;const tip=e.enabled?'Turn effect off':'Turn effect on';eye.dataset.tip=tip;eye.setAttribute('aria-label',tip);
  eye.addEventListener('pointerdown',ev=>ev.stopPropagation());eye.addEventListener('mousedown',ev=>ev.stopPropagation());
  eye.addEventListener('click',ev=>{ev.stopPropagation();if(tlLocked(L))return;if(sel!==L)tlSelect(L);pChange((e.enabled?'turn off ':'turn on ')+lbl('effect.'+e.effect),()=>{e.enabled=!e.enabled},true);dirty=true;tlRender(true)});
  sn.append(ic,nm,eye);names.append(sn);
  const sr=el('div','tl-row sub fxr'+(e.enabled?'':' off')+(act?' act':''));sr.dataset.uid=L.uid;sr.dataset.g=g;place(sr,y,SH);
  const line=el('i','tl-fxl');if(L.color)line.style.setProperty('--lc',labelCss(L.color));line.style.left=fx2px(L.in)+'px';line.style.width=Math.max(2,(L.out-L.in)*ppf())+'px';sr.append(line);
  if(tlTrackColor(tr))for(const x of [sn,sr]){x.classList.add('tc');x.style.setProperty('--tc',labelCss(tlTrackColor(tr)))}
  tracks.append(sr);
  for(const x of [sn,sr]){
    x.addEventListener('pointerdown',ev=>{if(ev.button===0)ev.stopPropagation()});
    x.addEventListener('mousedown',ev=>{if(ev.button!==0)return;ev.stopPropagation();if(tlLocked(L))return;L.view=uid;if(sel!==L){tlSelect(L);tlFxSel=tlSelKey()}fxPress(uid)}); // two presses on a row = open (fxPress)
    x.addEventListener('click',ev=>ev.stopPropagation());x.addEventListener('dblclick',ev=>ev.stopPropagation());
    x.addEventListener('contextmenu',ev=>{ev.preventDefault();ev.stopPropagation();tlFxOpen(L,uid);const f=findFx(uid);if(f)effectMenu(f,ev.clientX,ev.clientY)})}
}
// search is god (Magnus): the same toggle as a command
if(typeof COMMANDS!=='undefined')COMMANDS.push({id:'timeline.show_effects',name:'Show effects',kbd:'E',aliases:['effects','fx','stack','show effects','e'],run:()=>tlFxToggle(),checked:()=>!!(sel&&sel.fxShow)});
