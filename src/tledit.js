// ---------- the timeline's editing keys, as in Premiere (Magnus 2026-12-23). The keys are in KEYMAP, the conditions in CMD_NEEDS ----------
// They act on the selected clips; the ones at the playhead (split, trim) also reach the clip on the track under the pointer when no
// selected clip is there, and never a clip on another track (Magnus' rule from the prototype). Locked tracks are left alone.
// where the pointer was when a menu or the search opened, so a row does what it said when it was white
var tlAim=[0,0];addEventListener('pointermove',e=>{if(!menuEl&&!srch)tlAim=[e.clientX,e.clientY]},true);
var tlPtrTrack=()=>{const r=tracks.getBoundingClientRect(),y=tlAim[1];if(!tlHost.isConnected||y<r.top||y>r.bottom)return null;const v=vAt(cy2wy(y));return v>0?v-1:null};
var tlFree=L=>!tlLocked(L)&&tlSoloOn(L);
var tlUnder=()=>{const f=Math.round(T);return layers.filter(L=>tlFree(L)&&L.in<f&&f<L.out)}; // clips the playhead cuts through
function tlCutTargets(){const u=tlUnder(),s=u.filter(isSel);if(s.length)return s;const tr=tlPtrTrack();return tr==null?[]:u.filter(L=>L.track===tr)}
var tlPicked=()=>layers.filter(L=>isSel(L)&&!tlLocked(L));
var tlAfter=(L,skip=[])=>layers.filter(o=>o!==L&&o.track===L.track&&o.in>=L.out&&!skip.includes(o));

// ---------- split, trim ----------
function tlSplitAll(){splitLayersAt(tlUnder(),Math.round(T),false)}
// W / E: the clip is trimmed to the playhead and the clips after it on the same track close the gap. After W the playhead stands on the same picture
function tlRippleTrim(end){const f=Math.round(T),list=[],to=[];
  for(const L of tlCutTargets()){const from=clipState(L),later=tlAfter(L).map(o=>({L:o,from:clipState(o)})),d=end?L.out-f:f-L.in;
    if(end)L.out=f;else{to.push(L.in);trimStart(L,f,from);tlShift(L,-d)}
    for(const o of later)tlShift(o.L,-d);
    for(const o of [{L,from},...later])list.push({...o,to:clipState(o.L)})}
  if(!list.length)return;pushMulti(list,end?'ripple trim end':'ripple trim start');if(to.length){play(false);setT(Math.min(...to))}afterLayerEdit()}

// ---------- ripple delete ----------
// the empty space under the pointer, when there is a clip after it
function tlGapAt(){const tr=tlPtrTrack();if(tr==null)return null;const f=px2f(tlAim[0]-tracks.getBoundingClientRect().left),on=layers.filter(L=>L.track===tr);
  if(!on.length||tlLocked(on[0])||on.some(L=>L.in<=f&&f<L.out))return null;
  const next=on.filter(L=>L.in>f),a=Math.max(0,...on.filter(L=>L.out<=f).map(L=>L.out)),d=next.length?Math.min(...next.map(L=>L.in))-a:0;return d>0?{next,d}:null}
function tlRippleDelete(){const gone=tlPicked(),gap=gone.length?null:tlGapAt();if(!gone.length&&!gap)return;
  AppHistory.group(gap?'close gap':'ripple delete',()=>{
    const by=gap?gap.next.map(L=>[L,gap.d]):layers.filter(L=>!gone.includes(L)).map(L=>[L,gone.filter(o=>o.track===L.track&&o.out<=L.in).reduce((n,o)=>n+o.out-o.in,0)]).filter(x=>x[1]);
    pushMulti(by.map(([L,d])=>{const from=clipState(L);tlShift(L,-d);return {L,from,to:clipState(L)}}),'close gap');if(gone.length){selList(gone);layersDelete()}});
  afterLayerEdit()}

// ---------- the arrow keys ----------
// how far the selection can go: selected keyframes move in time, else the clips. In time they stop at the next clip; to another track they take the nearest one with room
function tlStepRoom(d,v){if(tlKsel.size)return v?null:[d,0];const pick=tlPicked();if(!pick.length)return null;const list=pick.map(L=>({in:L.in,out:L.out,tr:L.track}));
  if(v){for(let k=v;Math.abs(k)<=layers.length+usedMax();k+=v)if(tlFits(list,0,k,pick))return [0,k];return null}
  for(let n=Math.abs(d),s=Math.sign(d);n;n--)if(tlFits(list,s*n,0,pick))return [s*n,0];return null}
var tlStepLast=null; // a held key is one undo step
function tlStep(d,v,e){const by=tlStepRoom(d,v);if(!by)return;const go=()=>tlGrab({by});e&&e.repeat&&tlStepLast?AppHistory.join(tlStepLast,go):go();tlStepLast=AppHistory.last();afterLayerEdit()}
var tlEdge=dir=>{const f=[...new Set([comp.rs,...layers.filter(tlSoloOn).flatMap(L=>[L.in,L.out])])].filter(f=>f>=0&&(f-T)*dir>0);return f.length?Math[dir>0?'min':'max'](...f):null};
function tlGo(f){if(f==null)return;play(false);setT(f)}
function tlSetRange(end){rangeOk();const from={rs:comp.rs,re:comp.re};if(end)comp.re=Math.max(comp.rs,T);else comp.rs=Math.min(T,comp.re);rangeOk();
  if(comp.rs!==from.rs||comp.re!==from.re)pushUndo(comp,from,{rs:comp.rs,re:comp.re},end?'end':'start');dirty=true;tlRender(true)}

// ---------- select ----------
// the clip at the playhead: on the track under the pointer, else the topmost one
function tlAtHead(){const at=layers.filter(L=>tlFree(L)&&L.in<=T&&T<L.out),tr=tlPtrTrack();return at.filter(L=>L.track===tr).pop()||at[at.length-1]||null}
function tlPick(list){list=list.filter(Boolean);if(!list.length)return;tlKsel.clear();selList(list);panelBuild();dirty=true;tlRender(true)}

// ---------- copy, cut, paste: whole clips with keys and effects, also into another comp ----------
var tlClip=null,tlClipMasks=[]; // the clips as they were when copied, and the masks they use
function tlCopy(){const ls=tlPicked();if(!ls.length)return false;tlClip=ls.map(L=>({...structuredClone(projLayer(L)),src:L.src,video:L.video}));
  const used=new Set(ls.flatMap(L=>(L.effects||[]).map(e=>e.values.mask).filter(Boolean)));
  tlClipMasks=mskAll().filter(M=>used.has(M.uid)).map(M=>{const N=structuredClone(M);if(N.parent&&!ls.some(L=>L.uid===N.parent)){lySetParent(N,null);N.parent=null}return N});return true}
// a mask that is not here any more (another comp, or its layer was cut) comes along with the clips; layerClone copies the others
function tlPasteMasks(made,uids){for(const S of tlClipMasks){const here=mskGet(S.uid);if(here&&(!uids.has(S.parent)||here.parent===S.parent))continue;
  const es=made.flatMap(N=>N.effects||[]).filter(e=>e.values.mask===S.uid);if(!es.length)continue;
  const C=mskAdd(mskMake({...structuredClone(S),uid:undefined,name:undefined}));C.parent=uids.get(S.parent)||null;for(const e of es)e.values.mask=C.uid}}
function tlCutClips(){const ls=tlPicked();if(!tlCopy())return;selList(ls);layersDelete()}
var tlPasteOk=()=>(tlClip||[]).filter(c=>ncFits({kind:c.kind==='Comp'?'comp':'',comp:c.comp})); // a comp never goes into itself
function tlPaste(){const list=tlPasteOk();if(!list.length)return;AppHistory.group('paste clips',()=>{
  compEnsure({w:comp.w,h:comp.h,video:null});const before=[...layers],sb=[...selSet],d=Math.round(T)-Math.min(...list.map(c=>c.in)),uids=new Map();
  let up=0;while(!list.every(c=>trackFree(c.track+up,c.in+d,c.out+d,null)))up++; // the same tracks, or together on the first ones with room
  const made=list.map(c=>{const N=layerClone(c);uids.set(c.uid,N.uid);tlShift(N,d);N.track=c.track+up;lyCopyName(c,N);layers.push(N);return N});
  const owner=u=>uids.get(u)||(lyByUid(u)?u:null); // links between the copies stay between the copies; one to a layer that is not here goes
  for(const N of made){if(N.parent){N.parent=owner(N.parent);if(!N.parent)delete N.parent}if(N.drv)for(const k in N.drv){const u=owner(N.drv[k].u);if(u)N.drv[k].u=u;else delete N.drv[k]}}
  tlPasteMasks(made,uids);tlSort();tlKsel.clear();selList(made);pushStruct(before,sb,[],'paste clips')});afterLayerEdit()}
