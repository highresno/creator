// Viewer header (Magnus 2026-12-20): the comp picker sits next to the editor chip, and the view buttons
// (search, rulers, outlines, guides, ?) sit at the right of the header instead of floating on the canvas.
// The picker switches between the project's comps; each comp keeps its own layers, tracks and playhead. Undo is one history for the whole app (history.js).
// Magnus 2026-12-21: the project starts with NO comps; he makes them (New comp), or the first layer dropped in makes one.
// With none, `comp` only holds the settings a new comp starts from, and body.nocomp hides the empty viewer, timeline and Properties.
const COMPS=[];let compCur=-1,compN=0;
const compSnap=()=>({fields:{...comp},layers:[...layers],T,trk:JSON.parse(JSON.stringify(tlTrk))});
function compLoad(d){for(const k of Object.keys(comp))if(!(k in d.fields))delete comp[k];Object.assign(comp,d.fields);
  for(const layer of layers)layer.video?.pause();
  layers.length=0;layers.push(...d.layers);
  for(const k of Object.keys(tlTrk))delete tlTrk[k];Object.assign(tlTrk,d.trk);
  selSet=new Set();sel=null;T=d.T;compChanged();panelBuild();evalAll();if(typeof frameComp==='function')frameComp();dirty=true;tlRender(true)}
const compStash=()=>{if(COMPS[compCur])COMPS[compCur].data=compSnap()};
// open the comp a step was made in, so undo and redo show what they change
function compShow(id){const i=COMPS.findIndex(c=>c.id===id);if(i>=0&&i!==compCur)compSwitch(i)}
// a comp made or removed = one undo step. The comps themselves are kept in the step, so their layers come back as they were
function compListStep(label,added,removed,was,now,blank){const put=(add,rem,open)=>{compStash();const cur=COMPS[compCur];
    for(const {c} of rem){const i=COMPS.indexOf(c);if(i>=0)COMPS.splice(i,1)}for(const {c,i} of [...add].sort((a,b)=>a.i-b.i))COMPS.splice(i,0,c);
    const go=COMPS.includes(open)?open:COMPS.includes(cur)?cur:COMPS[0];if(go!==cur||!go){compCur=go?COMPS.indexOf(go):-1;compLoad(go?go.data:blank||compBlank())}else compCur=COMPS.indexOf(cur);vhCompSync()};
  AppHistory.push({label,run:k=>k==='from'?put(removed,added,was):put(added,removed,now)})}
const compBlank=()=>({fields:{...compDefaults(),name:'Comp 1'},layers:[],T:0,trk:{}}); // no comp: only the settings the next one starts from
function compSwitch(i){if(i===compCur)return;compStash();compCur=i;compLoad(COMPS[i].data)}
function compDefaults(){
  const {w,h,fps,dur,rs,re}=comp;
  return {w,h,fps,dur,rs,re,rguides:[],markers:[]};
}
function compNew(o={}){AppHistory.group('new comp',()=>compMake(o))}
function compMake(o){compStash();const was=COMPS[compCur],blank=COMPS.length?null:compSnap();compN=Math.max(compN,COMPS.length)+1;
  const used=new Set(COMPS.map((c,i)=>compNameOf(i))),fr=window.CreateMedia&&CreateMedia.list?CreateMedia.list().filter(m=>m.type==='comp').map(m=>m.name):[];for(const n of fr)used.add(n);
  let n=1;while(used.has('Comp '+n))n++; // name = the lowest free number (Magnus: no 'Comp 3' when it is the only one); compN stays the unique id counter
  const f={...compDefaults(),name:'Comp '+n,...o},mid=window.CreateMedia&&CreateMedia.addComp?CreateMedia.addComp({name:f.name,w:f.w,h:f.h,fps:f.fps,secs:((f.re??249)+1)/f.fps}):undefined; // it shows in the media browser's Comps bin too
  COMPS.push({id:'c'+compN,mid,data:{fields:f,layers:[],T:0,trk:{}}});compCur=COMPS.length-1;compLoad(COMPS[compCur].data);
  compListStep('new comp',[{c:COMPS[compCur],i:compCur}],[],was,COMPS[compCur],blank)}
const compNameOf=i=>i===compCur?comp.name:COMPS[i].data.fields.name;
// renaming a comp: one name, shown in the viewer head, Properties and the media browser (rename.js)
const compField=i=>i===compCur?comp:COMPS[i].data.fields;
const compIx=id=>id==='@'?(COMPS[compCur]?compCur:-1):COMPS.findIndex(c=>c.id===id); // '@' = the open comp
InlineName.kind('comp',{obj:id=>{const i=compIx(id);return i<0?null:compField(i)},get:id=>{const i=compIx(id);return i<0?null:compNameOf(i)},start:()=>closeMenu(),set:(id,name)=>{const i=compIx(id);if(i<0)return;
  const f=compField(i),from={name:f.name};f.name=name;stepPush({L:comp,comp:COMPS[i]&&COMPS[i].id,from,to:{name},label:'rename comp'});compNamesSync();panelBuild();dirty=true;tlRender(true)}});
// the comp and its media item are the same thing, so whichever changed last (also by undo) names the other
let compNamesAt=0;
function compNamesSync(){compNamesAt=performance.now();if(!window.CreateMedia||!CreateMedia.rename||!CreateMedia.list)return;const ms=mediaComps();
  COMPS.forEach((c,i)=>{const m=c.mid&&ms.find(x=>x.id===c.mid);if(!m)return;const f=compField(i);if(c.nameWas==null)c.nameWas=f.name;
    if(m.name!==c.nameWas&&m.name!==f.name){f.name0??=c.nameWas;f.name=m.name;if(i===compCur)panelBuild()}
    else if(f.name!==m.name)CreateMedia.rename(m.id,f.name,true); // no step of its own
    c.nameWas=f.name})}
const vhComp=el('button','vh-comp');vhComp.setAttribute('aria-label','Comp');vhComp.dataset.tip='Comp';
vhComp.innerHTML='<b></b><span class="mono"></span>'+ICON.chev;
function vhCompSync(){const b=vhComp.querySelector('b'),s=vhComp.querySelector('span'),none=!COMPS.length;if(performance.now()-compNamesAt>150)compNamesSync();if(none)delete b.dataset.rn;else InlineName.mark(b,'comp',COMPS[compCur].id);document.body.classList.toggle('nocomp',none);
  const n=none?'New comp':comp.name;if(b.textContent!==n)b.textContent=n;
  const i=none?'':`${comp.w} × ${comp.h} · ${comp.fps} fps`;if(s.textContent!==i)s.textContent=i}
// the media browser's comps are the project's comps (Magnus): the picker lists them all; one that has no layers yet
// becomes a real comp (its name, size, fps and length) the first time you open it. Linked by media id, else by name.
const mediaComps=()=>window.CreateMedia&&CreateMedia.list?CreateMedia.list().filter(m=>m.type==='comp'):[];
function compLinked(m){return COMPS.findIndex((c,i)=>c.mid===m.id||(!c.mid&&compNameOf(i)===m.name))}
// the first layer in a project with no comp makes one: a video's size and length, else the default settings (like Premiere)
function compEnsure({w,h,video}){if(COMPS.length)return false;const o={};
  if(video&&w&&h){o.w=w;o.h=h;const d=video.duration;if(isFinite(d)&&d>0){o.rs=0;o.re=Math.max(1,Math.round(d*comp.fps))-1}}
  compNew(o);return true}
// removing a comp in the media browser removes the real comp (Magnus), in the same undo step
function compRemoveMedia(ids){let cur=false;const was=COMPS[compCur],gone=[];compStash();for(let i=COMPS.length-1;i>=0;i--){const c=COMPS[i];if(!c.mid||!ids.includes(c.mid))continue;
    if(i===compCur)cur=true;for(const L of c.data.layers)if(L.video)L.video.pause();gone.push({c,i});COMPS.splice(i,1);if(i<compCur)compCur--}
  if(cur){if(COMPS.length){compCur=-1;compSwitch(0)}else{compLoad(compBlank());compCur=-1;vhCompSync()}}
  else vhCompSync();if(gone.length)compListStep('remove comp',[],gone,was,COMPS[compCur]);dirty=true;tlRender(true)}
function compOpenMedia(m){let i=compLinked(m);if(i<0){compStash();compN=Math.max(compN,COMPS.length)+1;
    const f={...compDefaults(),name:m.name,...(m.name0!=null&&{name0:m.name0}),w:m.w||comp.w,h:m.h||comp.h,fps:m.fps||comp.fps,rs:0,re:Math.max(1,Math.round((m.secs||10)*(m.fps||comp.fps)))-1};
    COMPS.push({id:'c'+compN,mid:m.id,data:{fields:f,layers:[],T:0,trk:{}}});i=COMPS.length-1;compCur=i;compLoad(COMPS[i].data);return}
  if(!COMPS[i].mid)COMPS[i].mid=m.id;compSwitch(i)}
function compMenu(x,y){const ms=mediaComps(),items=[];
  for(const m of ms){const i=compLinked(m);items.push({label:m.name,checked:i===compCur,action:()=>compOpenMedia(m)})}
  COMPS.forEach((c,i)=>{if(!ms.some(m=>compLinked(m)===i))items.push({label:compNameOf(i),checked:i===compCur,action:()=>compSwitch(i)})});
  openMenu(x,y,[...items,'sep',{label:'New comp',action:compNew}])}
vhComp.addEventListener('click',()=>{if(!COMPS.length&&!mediaComps().length){compNew();return}const r=vhComp.getBoundingClientRect();compMenu(r.left,r.bottom+4)}); // no comp yet: the button makes the first one
for(const ev of ['pointerdown','dblclick','contextmenu'])vhComp.addEventListener(ev,e=>e.stopPropagation());
const vhBar=$('compbar');for(const ev of ['pointerdown','dblclick','contextmenu'])vhBar.addEventListener(ev,e=>e.stopPropagation());
document.getElementById('hold').append(vhComp);
function vhPlace(){const a=$('viewerHost').closest('.area'),head=a&&a.querySelector('.ahead');
  if(head){const asp=head.querySelector('.asp');if(vhComp.nextElementSibling!==asp)asp.before(vhComp);if(vhBar.previousElementSibling!==asp)asp.after(vhBar)}
  else{const h=document.getElementById('hold');if(vhComp.parentElement!==h)h.append(vhComp);if(vhBar.parentElement!==$('viewerHost'))$('viewerHost').append(vhBar)}
  vhCompSync();requestAnimationFrame(vhPlace)}
vhPlace();
AppHistory.after(()=>compNamesSync()); // a comp and its media item keep one name, also after undo
COMMANDS.push({id:'comp.switch',name:'Switch comp…',aliases:['comp','composition','switch','open'],run:()=>compMenu(ptrCss.x,ptrCss.y)},
  {id:'comp.rename',name:'Rename comp',aliases:['comp','composition','name','rename'],run:()=>{if(COMPS[compCur])InlineName.open('comp',COMPS[compCur].id,{within:'.vh-comp'})}},
  {id:'comp.new',name:'New comp',aliases:['comp','composition','new','add'],run:compNew},
  {id:'media.new_comp',name:'New comp from selected media',aliases:['comp','composition','new','media','from'],run:()=>{const ids=window.CreateMedia&&CreateMedia.selected?CreateMedia.selected():[];if(ids.length)compFromMedia(ids)}},
  {id:'layer.replace_source',name:'Replace layer source with selected media',aliases:['replace','swap','source','footage','media','alt'],run:()=>{const ids=window.CreateMedia&&CreateMedia.selected?CreateMedia.selected():[];const m=tlMediaItems(ids)[0];if(m&&sel&&!tlLocked(sel))tlReplaceSource(sel,m)}});

// double-click a comp in the media browser = open it here
// New comp from media (Magnus: drop zone in the media browser's bottom-right corner): size and fps from the first picture,
// length = the longest item; every item becomes a layer from frame 0, the first one on top
function compFromMedia(ids){const items=tlMediaItems(ids);if(!items.length)return;const v=items.find(m=>m.kind!=='audio')||items[0];const fps=v.fps||comp.fps;
  const len=Math.max(...items.map(m=>Math.max(1,Math.round((m.dur||TL_STILL_S)*fps))));
  compNew({name:v.name,w:v.w||comp.w,h:v.h||comp.h,fps,rs:0,re:len-1});
  tlPlaceMedia(items.map((m,k)=>({m,t:items.length-1-k,in:0,out:Math.max(1,Math.round((m.dur||TL_STILL_S)*fps))})),AppHistory.last())}
window.CreateMedia=Object.assign(window.CreateMedia||{},{onNewComp:ids=>compFromMedia(ids),onRemove:ids=>compRemoveMedia(ids),onOpenComp:id=>{const m=mediaComps().find(x=>x.id===id);if(m)compOpenMedia(m)}}); // the browser script runs after this one and keeps it

// no comp yet (Magnus): the empty timeline shows a drop zone; media dropped there makes a new comp from it
setTimeout(()=>{const h=document.getElementById('timelineHost');if(h){if(getComputedStyle(h).position==='static')h.style.position='relative';
  const z=el('div','tl-nocomp');z.innerHTML=cmdIcon('comp.switch')||'';z.dataset.tip='Drop media here for a new comp';h.append(z);
  const ok=e=>e.dataTransfer&&[...e.dataTransfer.types].includes('text/x-create-media');
  z.addEventListener('dragover',e=>{if(!ok(e))return;e.preventDefault();e.stopPropagation();e.dataTransfer.dropEffect='move';z.classList.add('drop')});
  z.addEventListener('dragleave',()=>z.classList.remove('drop'));
  z.addEventListener('drop',e=>{if(!ok(e))return;e.preventDefault();e.stopPropagation();z.classList.remove('drop');compFromMedia(e.dataTransfer.getData('text/x-create-media').split(','))})}},0); // after the icons are defined
