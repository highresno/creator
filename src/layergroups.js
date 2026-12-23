// ---------- LAYER GROUPS (Magnus 2026-12-22): N over the timeline = a side panel with saved groups of layers ----------
// A group is only a saved choice of layers: nothing moves, one layer can be in several groups. Click a group = exactly its
// layers in solo; click it again = solo off; Ctrl+click = add / remove one more group. It is the same solo as Num / (tlSolo).
// Stored in comp.tgroups = [{id,name,l:[layer uids]}], never changed in place, so undo and saving get it for free.
var tgOpen=(()=>{try{return localStorage.getItem('create.proto.tg.open')==='1'}catch(e){return false}})();
var tgW=(()=>{try{return +localStorage.getItem('create.proto.tg.w')||232}catch(e){return 232}})();
// tgOn = the groups in solo, tgCur = the group last clicked: the one X, F2 and the commands act on
var tgOn=new Set(),tgCur=null,tgComp=null,tgShown=null,tgUnfold=new Set(),tgSig='',tgAnchor=null,tgBefore=null,tgDrop=null;
const tgKeep=(k,v)=>{try{localStorage.setItem('create.proto.tg.'+k,v)}catch(e){}};
const tgList=()=>comp.tgroups||[],tgBy=id=>tgList().find(g=>g.id===id),tgLayers=g=>layers.filter(L=>g.l.includes(L.uid));
const tgPicked=()=>[...selSet].filter(L=>layers.includes(L));
function tgSet(list,label){const from={tgroups:comp.tgroups};comp.tgroups=list;stepPush({L:comp,from,to:{tgroups:list},label,keepSel:true})}
const tgEdit=(id,o,label)=>tgSet(tgList().map(g=>g.id===id?{...g,...o}:g),label);
function tgNew(ls=tgPicked()){if(!ls.length)return;let n=1;const used=new Set(tgList().map(g=>g.name));while(used.has('Group '+n))n++;
  const id='tg'+(Math.max(0,...tgList().map(g=>+g.id.slice(2)))+1);tgCur=id;tgSet([...tgList(),{id,name:'Group '+n,l:ls.map(L=>L.uid)}],'new layer group');
  if(!tgOpen)tgToggle();tgDraw(true);tgBox.querySelector(`[data-tg="${id}"]`)?.scrollIntoView({block:'nearest'})}
function tgDelete(id){if(!tgBy(id))return;const on=tgOn.has(id);tgSet(tgList().filter(g=>g.id!==id),'delete layer group');if(tgCur===id)tgCur=null;if(on){tgOn.delete(id);tgApply()}}
function tgAdd(id,ls){const g=tgBy(id),add=ls.map(L=>L.uid).filter(u=>!g.l.includes(u));if(!add.length)return;tgEdit(id,{l:[...g.l,...add]},'add to layer group');if(tgOn.has(id))tgApply()}
function tgTake(id,uids){const g=tgBy(id),l=g.l.filter(u=>!uids.includes(u));if(l.length===g.l.length)return;tgEdit(id,{l},'remove from layer group');if(tgOn.has(id))tgApply()}
// ---------- solo ----------
const tgWant=()=>new Set([...tgOn].map(tgBy).filter(Boolean).flatMap(tgLayers));
function tgApply(){const want=tgWant();
  if(!want.size){tgOn.clear();if(tlSolo){tlSolo=null;if(tlSoloPrev){Object.assign(tl,tlSoloPrev);tlSoloPrev=null}}}
  else{if(!tlSolo)tlSoloPrev={f0:tl.f0,y0:tl.y0,z:tl.z,fit:tl.fit};tlSolo=tgShown=want;
    selList(tgPicked().filter(L=>want.has(L))); // a layer you can't see is never left selected: X and G would hit it
    const keep=[selSet,sel];selSet=want;tlRender(true);tlFrameSel();[selSet,sel]=keep}
  panelBuild();dirty=true;tlRender(true);tgDraw(true)}
function tgClick(id,add){tgBefore=[...tgOn];tgCur=id;
  if(add){tgOn.has(id)?tgOn.delete(id):tgOn.add(id)}
  else if(tgOn.size===1&&tgOn.has(id))tgOn.clear();else tgOn=new Set([id]);
  tgApply()}
// solo changed somewhere else (Num /, the Solo button, another comp): the marks follow
function tgSync(){if(!tgOn.size)return;if(!tlSolo||tlSolo!==tgShown){tgOn.clear();return}
  const w=tgWant();if(w.size!==tlSolo.size||[...w].some(L=>!tlSolo.has(L)))tgApply()} // the group itself changed (undo, a layer back): solo follows
InlineName.kind('tgroup',{obj:tgBy,get:id=>tgBy(id)?.name??null,set:(id,name)=>tgEdit(id,{name},'rename layer group'),
  start:()=>{if(tgBefore){tgOn=new Set(tgBefore);tgBefore=null;tgApply()}}}); // the first press of a double-click had soloed it
// where + on a greyed layer puts it (Magnus 2026-12-23): the group in solo, of several the one last clicked
const tgTarget=()=>tgBy(tgOn.has(tgCur)?tgCur:[...tgOn].pop());
// ---------- the panel ----------
const tgBox=el('div','tgp');tgBox.innerHTML='<div class="tg-grip"></div><div class="tg-head"><span>Groups</span><button class="tl-pb tg-new" data-tip="New group from selected layers" aria-label="New group from selected layers"></button></div><div class="tg-groups"></div><div class="tg-head"><span>Layers</span></div><div class="tg-layers"></div>';
tlHost.append(tgBox);
const tgG=tgBox.querySelector('.tg-groups'),tgL=tgBox.querySelector('.tg-layers'),tgB=tgBox.querySelector('.tg-new');tgB.innerHTML=cmdIcon('nodes.palette');tgB.addEventListener('click',()=>tgNew());
for(const ev of ['pointerdown','dblclick','wheel','mousedown'])tgBox.addEventListener(ev,e=>e.stopPropagation());
tgBox.addEventListener('contextmenu',e=>{e.preventDefault();e.stopPropagation()});
function tgSize(){tgW=Math.round(clamp(tgW,160,Math.max(200,(tlHost.clientWidth||1200)*.5)));const r=document.documentElement.style;r.setProperty('--tg-w',tgW+'px');tlHost.classList.toggle('tg-open',tgOpen)}
function tgToggle(){if(!COMPS[compCur])return;tgOpen=!tgOpen;tgKeep('open',tgOpen?'1':'0');tgSize();tlRender(true);tgDraw(true)}
tgBox.querySelector('.tg-grip').addEventListener('pointerdown',e=>{if(e.button)return;e.preventDefault();const x0=e.clientX,w0=tgW;
  const mv=ev=>{tgW=w0+x0-ev.clientX;tgSize();tlRender(true)},end=()=>{removeEventListener('pointermove',mv);removeEventListener('pointerup',end);opCancel=null;tgKeep('w',tgW)};
  opCancel=()=>{tgW=w0;tgSize();end()};addEventListener('pointermove',mv);addEventListener('pointerup',end)});
const tgCan=()=>layers.filter(L=>!tlLocked(L));
function tgPick(L,e){const all=tgRows();
  if(e.shiftKey&&tgAnchor&&all.includes(tgAnchor)){const a=all.indexOf(tgAnchor),b=all.indexOf(L);selList(all.slice(Math.min(a,b),Math.max(a,b)+1).filter(o=>!tlLocked(o)),e.ctrlKey)}
  else{if(tlLocked(L))return;tgAnchor=L;e.ctrlKey||e.metaKey?selToggle(L):selOnly(L)}
  panelBuild();dirty=true;tlRender(true);tgDraw(true)}
const tgRows=()=>[...layers].sort((a,b)=>b.track-a.track||a.in-b.in); // as in the timeline: top track first
function tgLayerRow(L,g){const r=el('div','tg-row'+(g?' sub':'')+(isSel(L)?' sel':'')+(tlSolo&&!tlSolo.has(L)?' dim':'')+(tlLocked(L)?' lk':''));r.dataset.uid=L.uid;
  const i=el('span','tg-ic');i.innerHTML=cmdIcon('media.'+tlTypeOf(L));const n=el('span','tg-nm'),t=el('span');t.textContent=L.name;if(!g)InlineName.mark(t,'layer',L.uid);n.append(t);r.append(i,n);
  if(g){const x=el('button','tl-pb tg-x');x.innerHTML=cmdIcon('comp.close');x.dataset.tip='Remove from group';x.setAttribute('aria-label','Remove from group');x.addEventListener('click',e=>{e.stopPropagation();tgTake(g.id,[L.uid]);tgDraw(true)});r.append(x)}
  else{const to=tlSolo&&!tlSolo.has(L)&&tgTarget();if(to){const x=el('button','tl-pb tg-x');x.innerHTML=cmdIcon('layer.group_add');x.dataset.tip='Add to '+to.name;x.setAttribute('aria-label','Add to '+to.name);x.addEventListener('click',e=>{e.stopPropagation();tgAdd(to.id,[L]);tgDraw(true)});r.append(x)}}
  r.addEventListener('pointerdown',e=>{if(e.button||e.target.closest('button'))return;const was=isSel(L);
    if(!was||e.ctrlKey||e.shiftKey)tgPick(L,e);if(e.ctrlKey||e.shiftKey||g)return;
    tgDragTo(e,()=>{if(was&&selSet.size>1)tgPick(L,e)})}); // one of several picked: alone on release, unless it is a drag
  r.addEventListener('contextmenu',e=>{if(!isSel(L)&&!tlLocked(L))tgPick(L,{});
    openMenu(e.clientX,e.clientY,g?[{label:'Remove from group',action:()=>tgTake(g.id,[L.uid])}]:tgLayerMenu())});
  return r}
const tgLayerMenu=()=>{const ls=tgPicked();return [{cmd:'layer.group_new',label:'New group'},
  ...(tgList().length?['sep',{group:'Add to'},...tgList().map(g=>({label:g.name,disabled:ls.every(L=>g.l.includes(L.uid)),action:()=>tgAdd(g.id,ls)}))]:[])]};
// drag picked layers from the list onto a group (or onto the empty room under the groups = a new one)
function tgDragTo(ev,tap){let chip=null;const x0=ev.clientX,y0=ev.clientY;
  const over=e=>{const t=document.elementFromPoint(e.clientX,e.clientY),r=t&&t.closest('.tg-grp');return r?r.dataset.tg:t&&t.closest('.tg-groups')?'new':null};
  const mark=id=>{if(id===tgDrop)return;tgDrop=id;for(const r of tgG.querySelectorAll('.tg-grp'))r.classList.toggle('drop',r.dataset.tg===id);tgG.classList.toggle('drop',id==='new')};
  const mv=e=>{if(!chip){if(Math.hypot(e.clientX-x0,e.clientY-y0)<4)return;chip=el('div','sr-chip');chip.textContent=selSet.size>1?selSet.size+' layers':[...selSet][0]?.name||'';document.body.append(chip);document.body.classList.add('sorting');opCancel=()=>end()}
    chip.style.transform=`translate(${e.clientX+12}px,${e.clientY+8}px)`;mark(over(e))};
  const end=()=>{removeEventListener('pointermove',mv,true);removeEventListener('pointerup',up,true);removeEventListener('keydown',kd,true);mark(null);if(chip){chip.remove();document.body.classList.remove('sorting')}opCancel=null};
  const up=e=>{if(e.button)return;const to=chip&&over(e),moved=!!chip;end();if(!moved)tap();else if(to==='new')tgNew();else if(to)tgAdd(to,tgPicked());tgDraw(true)};
  const kd=e=>{if(chip){e.preventDefault();e.stopImmediatePropagation();if(e.key==='Escape')end()}};
  addEventListener('pointermove',mv,true);addEventListener('pointerup',up,true);addEventListener('keydown',kd,true)}
function tgGroupRow(g){const ls=tgLayers(g),on=tgOn.has(g.id),r=el('div','tg-row tg-grp'+(on?' on':'')+(g.id===tgCur?' cur':'')+(ls.length?'':' none'));r.dataset.tg=g.id;
  const a=el('button','tg-arr'+(tgUnfold.has(g.id)?' open':''));a.innerHTML=TL_IC.closed;a.setAttribute('aria-label','Show layers');a.addEventListener('click',e=>{e.stopPropagation();tgUnfold.has(g.id)?tgUnfold.delete(g.id):tgUnfold.add(g.id);tgDraw(true)});
  const i=el('span','tg-ic');i.innerHTML=cmdIcon('layer.precompose');const n=el('span','tg-nm'),t=el('span');t.textContent=g.name;InlineName.mark(t,'tgroup',g.id);n.append(t);const c=el('span','tg-n');c.textContent=ls.length;
  r.append(a,i,n,c);
  r.addEventListener('pointerdown',e=>{if(e.button||e.target.closest('button'))return;const add=e.ctrlKey||e.metaKey,tap=()=>{if(ls.length)tgClick(g.id,add)};if(add){tap();return}
    sortDrag(e,{key:g.id,tap,box:()=>tgG,items:()=>tgList().map(q=>({key:q.id,els:[...tgG.querySelectorAll(`[data-in="${q.id}"]`)]})),
      drop:o=>{tgSet(sortApply(tgList(),q=>q.id,o),'reorder layer groups');tgDraw(true)},end:()=>tgDraw(true)})});
  r.addEventListener('contextmenu',e=>{tgCur=g.id;tgDraw(true);openMenu(e.clientX,e.clientY,[
    {cmd:'layer.group_solo',label:on?'End solo':'Solo'},{cmd:'layer.group_select',label:'Select layers'},'sep',
    {cmd:'layer.group_add',label:'Add selected layers'},{cmd:'layer.group_remove',label:'Remove selected layers'},'sep',
    {cmd:'layer.group_rename',label:'Rename…',kbd:'F2'},{cmd:'layer.group_delete',label:'Delete',kbd:'X',danger:true}])});
  return r}
function tgDraw(force){if(srOn||!tgBox.isConnected)return;const c=COMPS[compCur]?.id;if(c!==tgComp){tgComp=c;tgCur=tgAnchor=null;tgOn.clear();tgUnfold.clear()}tgSync(); // group ids belong to their comp
  const sig=JSON.stringify([tgOpen,comp.tgroups,[...tgOn],tgCur,[...tgUnfold],[...selSet].map(L=>L.uid),tlSolo&&[...tlSolo].map(L=>L.uid),layers.map(L=>[L.uid,L.name,L.track,L.in,tlLocked(L)])]);
  if(!force&&sig===tgSig)return;tgSig=sig;if(!tgOpen)return;
  tgB.disabled=!!kmWhy('layer.group_new');const s=[tgG.scrollTop,tgL.scrollTop];tgG.textContent=tgL.textContent='';
  for(const g of tgList()){const rows=[tgGroupRow(g)];if(tgUnfold.has(g.id))for(const L of tgRows())if(g.l.includes(L.uid))rows.push(tgLayerRow(L,g));for(const r of rows)r.dataset.in=g.id;tgG.append(...rows)}
  for(const L of tgRows())tgL.append(tgLayerRow(L));[tgG.scrollTop,tgL.scrollTop]=s}
// X / Delete over the panel means the group you last clicked, never the clips (called by kmDown)
function tgKeyDown(e,mods){if(mods||opBusy(e))return false;const at=document.elementFromPoint(lastPtr[0],lastPtr[1]); // not :hover, it is stale right after a rename field closed
  if(!at||!at.closest('.tgp')||at.closest('.tg-layers'))return false; // over the layer list the keys mean the layers
  const X=e.code==='KeyX'||e.code==='Delete';if(!X&&e.code!=='F2')return false;
  e.preventDefault();if(tgNow()){X?tgDelete(tgCur):InlineName.open('tgroup',tgCur);tgDraw(true)}return true}
// what the commands work on (also asked by NEEDS in cmdneeds.js)
const tgNow=()=>tgOpen&&tgCur?tgBy(tgCur)||null:null;
const tgSelectable=g=>tgLayers(g).filter(L=>!tlLocked(L)&&tlSoloOn(L));
COMMANDS.push(
  {id:'timeline.groups',name:'Layer groups',kbd:'N',aliases:['groups','side panel','layers','sidebar','solo'],panels:['timeline'],checked:()=>tgOpen,run:()=>tgToggle()},
  {id:'layer.group_new',name:'New layer group',aliases:['group','new','add','set','solo'],panels:['timeline','viewer'],run:()=>tgNew()},
  {id:'layer.group_solo',name:'Solo layer group',aliases:['group','solo','isolate'],panels:['timeline'],run:()=>{if(tgNow())tgClick(tgCur)}},
  {id:'layer.group_select',name:'Select layers in group',aliases:['group','select','layers'],panels:['timeline'],run:()=>{const g=tgNow();if(!g)return;selList(tgSelectable(g));panelBuild();dirty=true;tlRender(true)}},
  {id:'layer.group_add',name:'Add layers to group',aliases:['group','add','include'],panels:['timeline'],run:()=>{if(tgNow())tgAdd(tgCur,tgPicked())}},
  {id:'layer.group_remove',name:'Remove layers from group',aliases:['group','remove','exclude'],panels:['timeline'],run:()=>{if(tgNow())tgTake(tgCur,tgPicked().map(L=>L.uid))}},
  {id:'layer.group_rename',name:'Rename layer group…',aliases:['group','name','rename'],panels:['timeline'],run:()=>{if(tgNow())InlineName.open('tgroup',tgCur)}},
  {id:'layer.group_delete',name:'Delete layer group',aliases:['group','delete','remove'],panels:['timeline'],run:()=>{if(tgNow())tgDelete(tgCur)}});
tgSize();requestAnimationFrame(function tgLoop(){requestAnimationFrame(tgLoop);tgDraw()}); // not at once: the files after this one must have run
