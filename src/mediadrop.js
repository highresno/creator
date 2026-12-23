// Drag from the Media Browser onto the timeline (Magnus 2026-12-20). The clip starts at the frame under the pointer,
// on the V track under it (next free track up if that spot is taken). One undo step for the whole drop.
// While dragging, ghosts show exactly where the clips will land (Magnus: a ghost, not the big thumbnail).
// Audio goes on any track (Magnus): an audio-only clip shows a waveform on its bar and is never in the picture.
const TL_STILL_S=5; // a dropped still lasts 5 s, like Premiere
function mediaSource(m){return new Promise(res=>{
  if(m.kind==='comp'){res(ncSource(m));return}
  if(m.kind==='audio'){const c=document.createElement('canvas');c.width=c.height=64;const x=c.getContext('2d');x.fillStyle='#8a8a93';for(let i=0;i<16;i++){const h=8+((i*37)%40);x.fillRect(4+i*3.6,32-h/2,2,h)}res({src:c,w:64,h:64,audioOnly:true});return} // content, not UI: tokens-ok
  if(m.kind==='video'&&!m.url){res(null);return}
  if(m.kind==='video'){const v=document.createElement('video');v.src=m.url;v.muted=true;v.loop=false;v.preload='auto';v.playsInline=true;
    /* SPEED (Magnus 2026-12-22 "treg"): answer as soon as the size is known (metadata), not after the first frame is decoded;
       the layer starts with a 1px stand-in and gets the real picture on 'loadeddata' (tlVidLate) */
    v.addEventListener('loadedmetadata',()=>{const c=document.createElement('canvas');c.width=c.height=1;res({src:v.readyState>=2?v:c,video:v,w:v.videoWidth,h:v.videoHeight})},{once:true});v.addEventListener('error',()=>res(null),{once:true})}
  else{if(!m.url){res(null);return}const i=new Image();i.onload=()=>createImageBitmap(i,{premultiplyAlpha:'none',colorSpaceConversion:'none'}).then(b=>res({src:b,w:b.width,h:b.height}),()=>res(null));i.onerror=()=>res(null);i.src=m.url}})}
const tlMediaDrag=e=>e.dataTransfer&&[...e.dataTransfer.types].includes('text/x-create-media');
const tlMediaItems=ids=>ids.map(id=>CreateMedia.item(id)).map(m=>m&&m.type==='comp'?ncItem(m):m).filter(m=>m&&(m.url||m.kind==='audio'||m.kind==='comp'));
// where each item lands: [{m,t,in,out}], back to back from f0, each on the first free track from tr0 up
function tlMediaPlan(items,e){const v=vAt(cy2wy(e.clientY)),tr0=v>0?v-1:0;let f=Math.max(0,Math.round(px2f(e.clientX-tracks.getBoundingClientRect().left)));
  return items.filter(ncFits).map(m=>{const len=Math.max(1,Math.round((m.dur||TL_STILL_S)*comp.fps));let t=tr0;while(!trackFree(t,f,f+len,null))t++;const p={m,t,in:f,out:f+len};f+=len;return p})}
const tlGhosts=[];
// landing line (Magnus): a quiet dashed line through every track where the dragged clips start, so you see where they land against the other tracks
const tlLandEl=el('div','tl-landline');document.body.append(tlLandEl);
function tlLandShow(f){if(f==null){tlLandEl.style.display='none';return}const r=tracks.getBoundingClientRect(),x=r.left+fx2px(f);if(x<r.left||x>r.right){tlLandEl.style.display='none';return}
  tlLandEl.style.display='block';tlLandEl.style.left=x+'px';tlLandEl.style.top=r.top+'px';tlLandEl.style.height=r.height+'px'}
function tlGhostShow(plan){tlLandShow(plan.length?Math.min(...plan.map(p=>p.in)):null);
  tlBoxes(tlGhosts,'tl-ghost',plan);plan.forEach((p,k)=>{if(tlGhosts[k].textContent!==p.m.name)tlGhosts[k].textContent=p.m.name})}
// boxes laid over the clip rows: [{in,out,t}], cut off where the tracks end
function tlBoxes(pool,cls,list){const r=tracks.getBoundingClientRect();while(pool.length<list.length){const g=el('div',cls);document.body.append(g);pool.push(g)}
  pool.forEach((g,k)=>{const p=list[k];if(!p){g.style.display='none';return}
    const x0=Math.max(r.left,r.left+fx2px(p.in)),x1=Math.min(r.right,r.left+fx2px(p.out)),y=r.top+wy2px(vTop(p.t+1))+3,h=RH-6;
    g.style.display=x1>x0&&y+h>r.top&&y<r.bottom?'flex':'none';g.style.left=x0+'px';g.style.width=(x1-x0)+'px';g.style.top=y+'px';g.style.height=h+'px';
    g.style.clipPath=y<r.top||y+h>r.bottom?`inset(${Math.max(0,r.top-y)}px 0 ${Math.max(0,y+h-r.bottom)}px 0)`:''})}
function tlGhostHide(){tlGhosts.forEach(g=>g.style.display='none');tlSnapShow(null);tlLandShow(null)}
// Alt+drop media on a clip = REPLACE that clip's source, like AE (Magnus): transform, timing, keys, effects stay
const tlReplaceAt=e=>{if(!e.altKey)return null;const b=document.elementsFromPoint(e.clientX,e.clientY).find(x=>x.classList&&x.classList.contains('tl-bar'));return b?layers.find(L=>L.uid===b.dataset.uid&&!tlLocked(L))||null:null};
let tlRepBar=null;const tlRepShow=L=>{const b=L?tracks.querySelector(`.tl-bar[data-uid="${L.uid}"]`):null;if(tlRepBar&&tlRepBar!==b)tlRepBar.classList.remove('tl-rep');tlRepBar=b;if(b)b.classList.add('tl-rep')};
const pendingReplacements=new WeakMap();
function releaseMedia(source){
  if(source?.video){
    source.video.pause();
    source.video.removeAttribute('src');
    source.video.load();
  }else source?.src?.close?.();
}
// every selected layer gets the new source, one undo step
async function tlReplaceSource(L,m){
  if(!ncFits(m)){toast(NC_SELF);return}
  const owner=COMPS[compCur],request={},ls=fwAll(L).filter(o=>!c3IsCam(o));
  for(const o of ls)pendingReplacements.set(o,request);
  const got=await Promise.all(ls.map(()=>mediaSource(m)));
  const ok=ls.map((o,i)=>[o,got[i]]).filter(([o,s])=>{
    const live=layers.includes(o)&&owner===COMPS[compCur]&&pendingReplacements.get(o)===request;
    if(live)pendingReplacements.delete(o);
    if(!live&&s)releaseMedia(s);
    return live;
  });
  if(!ok.length)return;
  if(ok.some(x=>!x[1])){toast('Could not load '+m.name);for(const x of ok)if(x[1])releaseMedia(x[1]);return}
  AppHistory.group('replace source',()=>{for(const [o,s] of ok)tlPutSource(o,m,s)});
}
function tlPutSource(L,m,s){const index=layers.indexOf(L);
  const before=[...layers],sb=[...selSet];
  const N=layerClone(L,false);N.uid=L.uid;upload(N,s.src);N.video=s.video||null;if(s.video)tlVidLate(N,s.video);N.ax=L.ax/L.w*s.w;N.ay=L.ay/L.h*s.h;N.w=s.w;N.h=s.h;N.kind=s.video?'Video':'Image';delete N.comp;
  N.mid=m.id;N.cp=m.cp;if(m.url)projKeep(N,m.kind,m.url,m.fid);else N.srcRef={kind:'audio'};N.audio=!!m.audio;N.audioOnly=!!s.audioOnly;if(s.audioOnly)N.kind='Audio';if(s.comp)ncMark(N,s.comp);if(!N.nameOwn)N.name=m.name;
  if(L.video&&L.video!==N.video)L.video.pause();
  layers.splice(index,1,N);if(selSet.has(L)){selSet.delete(L);selSet.add(N)}if(sel===L)sel=N;
  pushStruct(before,sb,[],'replace source');afterLayerEdit();panelBuild();evalAll();dirty=true;tlRender(true)}
tracks.addEventListener('dragover',e=>{if(!tlMediaDrag(e))return;e.preventDefault();e.dataTransfer.dropEffect='move';
  const rep=tlReplaceAt(e);tlRepShow(rep);if(rep){tlGhostShow([]);return}
  const plan=window.CreateMedia&&CreateMedia.drag?tlMediaPlan(tlMediaItems(CreateMedia.drag),e):[];
  tlGhostShow(plan)});
tracks.addEventListener('dragleave',e=>{if(!tracks.contains(e.relatedTarget)){tlGhostHide();tlRepShow(null)}});
addEventListener('dragend',()=>{tlGhostHide();tlRepShow(null)});
tracks.addEventListener('drop',async e=>{if(!tlMediaDrag(e)||!window.CreateMedia)return;e.preventDefault();e.stopPropagation();tlGhostHide();tlRepShow(null);
  if(!COMPS[compCur]){compFromMedia(e.dataTransfer.getData('text/x-create-media').split(','));return} // no comp yet (Magnus): anywhere = a new comp, every item at frame 0, stacked
  const rep=tlReplaceAt(e);if(rep){const m=tlMediaItems(e.dataTransfer.getData('text/x-create-media').split(','))[0];if(m)tlReplaceSource(rep,m);return}
  const plan=tlMediaPlan(ncDropItems(e.dataTransfer.getData('text/x-create-media').split(',')),e);if(!plan.length)return;
  tlPlaceMedia(plan)});

async function tlPlaceMedia(plan,step){ // step: the new comp these layers belong to; they join its undo step
  const owner=COMPS[compCur];
  const srcs=await Promise.all(plan.map(p=>mediaSource(p.m)));
  if(owner!==COMPS[compCur] || srcs.some(s=>!s)){
    srcs.forEach(releaseMedia);
    toast('Media drop cancelled');
    return;
  }
  AppHistory.join(step,()=>AppHistory.group('add media',()=>tlPutMedia(plan,srcs)))} // with the comp the first layer makes
function tlVidLate(L,v){if(v.readyState>=2)return;v.addEventListener('loadeddata',()=>{if(L.video===v){upload(L,v);dirty=true;tlRender(true)}},{once:true})} // the real first frame once decoded
function tlPutMedia(plan,srcs){
  compEnsure({w:srcs[0].w,h:srcs[0].h,video:srcs[0].video||null});const before=[...layers],sb=[...selSet],made=[],wasEmpty=!layers.length;
  plan.forEach((p,k)=>{const s=srcs[k];if(!s)return;
    const k2=Math.max(comp.w/s.w,comp.h/s.h); // cover the comp, like the first photo layer
    const L=addLayer(p.m.name,s.src,s.w,s.h,(comp.w-s.w)/2,(comp.h-s.h)/2,s.video||null);L.sx=L.sy=k2;
    L.track=p.t;
    while(!trackFree(L.track,p.in,p.out,L))L.track++;
    if(s.video)tlVidLate(L,s.video);
    L.in=p.in;L.out=p.out;if(p.m.id)L.mid=p.m.id;L.cp=p.m.cp;if(p.m.audio)L.audio=true;if(p.m.url)projKeep(L,p.m.kind,p.m.url,p.m.fid);else L.srcRef={kind:'audio'};if(s.audioOnly){L.audioOnly=true;L.kind='Audio';L.sx=L.sy=1}if(s.comp){ncMark(L,s.comp);L.sx=L.sy=1}made.push(L)});
  if(!made.length)return;
  selSet=new Set(made);sel=made[made.length-1];
  pushStruct(before,sb,[],'add media');panelBuild();evalAll();dirty=true;
  if(wasEmpty)tlFit();else tlRender(true)} /* first media in an empty timeline (Magnus): frame everything, like F F; otherwise the view stays */

// Search (Ctrl+Space) finds media too (Magnus): the picked item rides on the pointer as a ghost;
// click in the timeline places it there, Esc / right-click / a click elsewhere drops it.
let tlCarryIds=null,tlCarryPlan=[];
function tlCarryAt(x,y){if(!tlCarryIds)return;const r=tracks.getBoundingClientRect(),inside=tracks.isConnected&&r.width>0&&x>=r.left&&x<r.right&&y>=r.top&&y<r.bottom;
  tlCarryPlan=inside?tlMediaPlan(tlMediaItems(tlCarryIds),{clientX:x,clientY:y}):[];
  if(tlCarryPlan.length){tlGhostShow(tlCarryPlan)}else tlGhostHide()}
function tlCarry(ids){if(!tlMediaItems(ids).length)return;tlCarryIds=ids;document.body.classList.add('tl-carry');tlCarryAt(ptrCss.x,ptrCss.y)}
function tlCarryEnd(){tlCarryIds=null;tlCarryPlan=[];document.body.classList.remove('tl-carry');tlGhostHide()}
addEventListener('pointermove',e=>{if(tlCarryIds)tlCarryAt(e.clientX,e.clientY)},{passive:true});
addEventListener('pointerdown',e=>{if(!tlCarryIds)return;e.preventDefault();e.stopPropagation();tlCarryAt(e.clientX,e.clientY);
  const plan=e.button===0?tlCarryPlan:[];tlCarryEnd();if(plan.length)tlPlaceMedia(plan)},true);
addEventListener('contextmenu',e=>{if(document.body.classList.contains('tl-carry')){e.preventDefault();e.stopPropagation()}},true);
addEventListener('keydown',e=>{if(tlCarryIds&&e.key==='Escape'){e.preventDefault();e.stopPropagation();tlCarryEnd()}},true);
// Drop media on the viewer (Magnus): the clips start at the playhead, back to back, on the first video track
// that is empty above all others (on top). The timeline shows the ghost while you drag over the viewer.
function tlMediaPlanViewer(items){const t=layers.reduce((m,L)=>Math.max(m,L.track+1),0); // first empty track above everything (Magnus)
 let f=Math.max(0,Math.round(T));
  return items.filter(ncFits).map(m=>{const len=Math.max(1,Math.round((m.dur||TL_STILL_S)*comp.fps));const p={m,t,in:f,out:f+len};f+=len;return p})}
{const vh=document.getElementById('viewerHost');
  vh.addEventListener('dragover',e=>{if(!tlMediaDrag(e))return;e.preventDefault();e.stopPropagation();e.dataTransfer.dropEffect='move';
    const plan=window.CreateMedia&&CreateMedia.drag?tlMediaPlanViewer(tlMediaItems(CreateMedia.drag)):[];
    if(plan.length&&tracks.isConnected&&tracks.getBoundingClientRect().width){tlGhostShow(plan)}});
  vh.addEventListener('dragleave',e=>{if(!vh.contains(e.relatedTarget))tlGhostHide()});
  vh.addEventListener('drop',e=>{if(!tlMediaDrag(e)||!window.CreateMedia)return;e.preventDefault();e.stopPropagation();tlGhostHide();
    if(!COMPS[compCur]){compFromMedia(e.dataTransfer.getData('text/x-create-media').split(','));return} // no comp yet: a new comp, stacked at frame 0
    const plan=tlMediaPlanViewer(ncDropItems(e.dataTransfer.getData('text/x-create-media').split(',')));if(plan.length)tlPlaceMedia(plan)})}
