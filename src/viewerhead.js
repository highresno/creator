// Viewer header (Magnus 2026-12-20): the comp picker sits next to the editor chip, and the view buttons
// (search, rulers, outlines, guides, ?) sit at the right of the header instead of floating on the canvas.
// The picker switches between the project's comps; each comp keeps its own layers, tracks, playhead and undo.
const COMPS=[{id:'c1',data:null}];let compCur=0,compN=1;
const compSnap=()=>({fields:{...comp},layers:[...layers],undo:[...undo],redo:[...redo],T,trk:JSON.parse(JSON.stringify(tlTrk))});
function compLoad(d){for(const k of Object.keys(comp))if(!(k in d.fields))delete comp[k];Object.assign(comp,d.fields);
  layers.length=0;layers.push(...d.layers);undo.length=0;undo.push(...d.undo);redo.length=0;redo.push(...d.redo);
  for(const k of Object.keys(tlTrk))delete tlTrk[k];Object.assign(tlTrk,d.trk);
  selSet=new Set();sel=null;T=d.T;compChanged();panelBuild();evalAll();if(typeof frameComp==='function')frameComp();dirty=true;tlRender(true)}
function compSwitch(i){if(i===compCur)return;COMPS[compCur].data=compSnap();compCur=i;compLoad(COMPS[i].data)}
function compNew(){COMPS[compCur].data=compSnap();compN=Math.max(compN,COMPS.length)+1;
  const f={...comp,name:'Comp '+compN},mid=window.CreateMedia&&CreateMedia.addComp?CreateMedia.addComp({name:f.name,w:f.w,h:f.h,fps:f.fps,secs:((comp.re||249)+1)/comp.fps}):undefined; // it shows in the media browser's Comps bin too
  COMPS.push({id:'c'+compN,mid,data:{fields:f,layers:[],undo:[],redo:[],T:0,trk:{}}});compCur=COMPS.length-1;compLoad(COMPS[compCur].data)}
const compNameOf=i=>i===compCur?comp.name:COMPS[i].data.fields.name;
const vhComp=el('button','vh-comp');vhComp.setAttribute('aria-label','Comp');vhComp.dataset.tip='Comp';
vhComp.innerHTML='<b></b><span class="mono"></span>'+ICON.chev;
function vhCompSync(){const b=vhComp.querySelector('b'),s=vhComp.querySelector('span');if(b.textContent!==comp.name)b.textContent=comp.name;
  const i=`${comp.w} × ${comp.h} · ${comp.fps} fps`;if(s.textContent!==i)s.textContent=i}
// the media browser's comps are the project's comps (Magnus): the picker lists them all; one that has no layers yet
// becomes a real comp (its name, size, fps and length) the first time you open it. Linked by media id, else by name.
const mediaComps=()=>window.CreateMedia&&CreateMedia.list?CreateMedia.list().filter(m=>m.type==='comp'):[];
function compLinked(m){return COMPS.findIndex((c,i)=>c.mid===m.id||(!c.mid&&compNameOf(i)===m.name))}
function compOpenMedia(m){let i=compLinked(m);if(i<0){COMPS[compCur].data=compSnap();compN=Math.max(compN,COMPS.length)+1;
    const f={...comp,name:m.name,w:m.w||comp.w,h:m.h||comp.h,fps:m.fps||comp.fps,rs:0,re:Math.max(1,Math.round((m.secs||10)*(m.fps||comp.fps)))-1};
    COMPS.push({id:'c'+compN,mid:m.id,data:{fields:f,layers:[],undo:[],redo:[],T:0,trk:{}}});i=COMPS.length-1;compCur=i;compLoad(COMPS[i].data);return}
  if(!COMPS[i].mid)COMPS[i].mid=m.id;compSwitch(i)}
function compMenu(x,y){const ms=mediaComps(),items=[];
  for(const m of ms){const i=compLinked(m);items.push({label:m.name,checked:i===compCur,action:()=>compOpenMedia(m)})}
  COMPS.forEach((c,i)=>{if(!ms.some(m=>compLinked(m)===i))items.push({label:compNameOf(i),checked:i===compCur,action:()=>compSwitch(i)})});
  openMenu(x,y,[...items,'sep',{label:'New comp',action:compNew}])}
vhComp.addEventListener('click',()=>{const r=vhComp.getBoundingClientRect();compMenu(r.left,r.bottom+4)});
for(const ev of ['pointerdown','dblclick','contextmenu'])vhComp.addEventListener(ev,e=>e.stopPropagation());
const vhBar=$('compbar');for(const ev of ['pointerdown','dblclick','contextmenu'])vhBar.addEventListener(ev,e=>e.stopPropagation());
document.getElementById('hold').append(vhComp);
function vhPlace(){const a=$('viewerHost').closest('.area'),head=a&&a.querySelector('.ahead');
  if(head){const asp=head.querySelector('.asp');if(vhComp.nextElementSibling!==asp)asp.before(vhComp);if(vhBar.previousElementSibling!==asp)asp.after(vhBar)}
  else{const h=document.getElementById('hold');if(vhComp.parentElement!==h)h.append(vhComp);if(vhBar.parentElement!==$('viewerHost'))$('viewerHost').append(vhBar)}
  vhCompSync();requestAnimationFrame(vhPlace)}
vhPlace();
COMMANDS.push({id:'comp.switch',name:'Switch comp…',aliases:['comp','composition','switch','open'],run:()=>compMenu(ptrCss.x,ptrCss.y)},
  {id:'comp.new',name:'New comp',aliases:['comp','composition','new','add'],run:compNew});

// double-click a comp in the media browser = open it here
window.CreateMedia=Object.assign(window.CreateMedia||{},{onOpenComp:id=>{const m=mediaComps().find(x=>x.id===id);if(m)compOpenMedia(m)}}); // the browser script runs after this one and keeps it
