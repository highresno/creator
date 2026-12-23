// =====================================================================
// TIMELINE (Magnus 2026-12-19). One editor, mounted into a layout area.
// TRACKS and CLIPS: video tracks V1, V2 ... go UP from the divider, audio tracks A1, A2 ... go DOWN (Premiere). Track
// numbers are fixed places (L.track 0 = V1; nothing compacts); every track that has no clip is drawn greyed, forever in
// both directions. Time is endless too: grey before 0 and outside Start..End. Start/End ARE the comp (no Duration).
// The ruler + timecode stay pinned on top and the track names pinned left; under them the view moves like a picture
// on a canvas: wheel zooms time at the pointer, and zooming out also makes the clip rows lower (rowHeight), MMB /
// Space+drag pans, Ctrl+MMB drag zooms, Home = Start..End + every used track, F = the selected clip.
// Alt+wheel ANYWHERE steps the playhead one frame per notch, Ctrl+wheel moves sideways (Magnus).
// =====================================================================
let T=0,playing=null,overTimeline=false;
// play range = the comp (Blender's Start / End, Magnus): comp.rs..comp.re, end inclusive, Start >= 0 (Magnus)
const rangeGet=k=>(rangeOk(),k==='len'?comp.re-comp.rs+1:comp[k]);
const rangeOk=()=>{if(comp.rs==null)comp.rs=0;if(comp.re==null)comp.re=(comp.dur||250)-1;comp.rs=Math.max(0,Math.round(comp.rs));comp.re=Math.max(comp.rs,Math.round(comp.re));comp.dur=comp.re+1};
// auto keying (Blender's record button, Magnus 2026-12-19): on = a changed property that ALREADY has keys gets a key at the playhead; never a first key (Magnus 2026-12-20)
// SOLO (Magnus, Num /): one layer alone, in the timeline and the viewer; the timeline shows ALL its properties, keyed or not.
// Num / again (or the solo button) brings everything back.
let tlSolo=null; // a Set of the soloed layers (Num / solos everything selected)
let tlSoloView=(()=>{try{return localStorage.getItem('create.proto.soloview')!=='0'}catch(e){return true}})(); // solo also in the viewer (remembered)
const tlSoloOn=L=>!tlSolo||tlSolo.has(L);
function tlSoloToggle(){const pick=selSet.size?[...selSet]:sel?[sel]:[];
  if(tlSolo&&(!pick.length||pick.every(L=>tlSolo.has(L)))){tlSolo=null;if(tlSoloPrev){Object.assign(tl,tlSoloPrev);tlSoloPrev=null}}
  else if(pick.length){if(!tlSolo)tlSoloPrev={f0:tl.f0,y0:tl.y0,z:tl.z,fit:tl.fit};tlSolo=new Set(pick);tlRender(true);tlFrameSel()} // frame them in the timeline (Magnus); leaving solo restores the view
  dirty=true;tlRender(true)}
let tlSoloPrev=null;
function tlSoloViewToggle(){tlSoloView=!tlSoloView;try{localStorage.setItem('create.proto.soloview',tlSoloView?'1':'0')}catch(e){}dirty=true;tlRender(true)}
// clip mode (Magnus): selecting a clip does not open its keyframe rows; for cutting clips together when keys don't matter.
// Pinned tracks, P/S/R/T/A and the property search still show rows.

let autoKeyOn=(()=>{try{return localStorage.getItem('create.proto.autokey')==='1'}catch(e){return false}})();
// per-track switches (Magnus 2026-12-20): eye = shown in the viewer, lock = can't be picked or changed. Pin was dropped
// (Magnus 2026-12-22); an old saved 'pin' flag is simply ignored. View state, keyed by track number.
const tlTrk={},trkOf=tr=>tlTrk[tr]||{};
// one field of some tracks (name, colour, hidden, locked) = one undo step
function tlTrkSet(trs,k,v,label){const old=trs.map(tr=>trkOf(tr)[k]),comp0=COMPS[compCur]&&COMPS[compCur].id;
  const put=vals=>{trs.forEach((tr,i)=>{const s=tlTrk[tr]=tlTrk[tr]||{};if(vals[i]===undefined)delete s[k];else s[k]=vals[i]});
    if(k==='locked'){const on=tlTrkOn(),held=tlTrkPicked();for(const L of [...selSet])if(tlLocked(L))selSet.delete(L);
      for(const L of layers)if(trs.includes(L.track)&&held.includes(L.track)&&!tlLocked(L))selSet.add(L); // unlocked again: its clips are selected
      if(!sel||sel===comp||!selSet.has(sel))sel=[...selSet].pop()||null;tlTrkHold(on)} // locking lets go of the clips, the tracks stay selected
    panelBuild();dirty=true;tlRender(true)};
  const to=trs.map((tr,i)=>typeof v==='function'?v(old[i]):v);put(to);
  if(label&&JSON.stringify(old)!==JSON.stringify(to))AppHistory.push({label,run(key){if(comp0)compShow(comp0);put(key==='from'?old:to)}})}
const TL_TRK_LABEL={hidden:'show / hide track',locked:'lock / unlock track'};
// an empty track shows no switches, so it gets none
const tlTrkToggle=(trs,k)=>(trs=trs.filter(tr=>onTrack(tr).length)).length&&tlTrkSet(trs,k,trs.every(tr=>trkOf(tr)[k])?undefined:true,TL_TRK_LABEL[k]);
// the selected tracks: those with selected clips, and those picked by their header that have no clip to select, locked or empty
// (Magnus 2026-12-23). What is done to one of them (switch, colour, name, move) is done to all. A pick by header lasts until
// something else is selected.
let tlTrkPick=new Set(),tlTrkSig='';
const tlSelSig=()=>compCur+'|'+[...selSet].map(L=>L.uid).sort().join();
const tlTrkPicked=()=>tlTrkPick.size&&tlTrkSig===tlSelSig()?[...tlTrkPick]:[];
function tlTrkHold(trs){tlTrkPick=new Set(trs);tlTrkSig=tlSelSig()}
const tlTrkOn=()=>[...new Set([...[...selSet].filter(L=>layers.includes(L)).map(L=>L.track),...tlTrkPicked()])].sort((a,b)=>a-b);
const tlTrkAll=tr=>{const ts=tlTrkOn();return ts.includes(tr)?[tr,...ts.filter(t=>t!==tr)]:[tr]};
const tlHidden=L=>!!trkOf(L.track).hidden,tlLocked=L=>!L.ng&&!!trkOf(L.track).locked;
const inTime=L=>T>=L.in&&T<L.out&&!tlHidden(L)&&!L.audioOnly&&(!tlSolo||!tlSoloView||tlSolo.has(L)); // audio-only clips are never in the picture
// the view: f0 = frame at the left edge of the tracks, y0 = world y (unscaled px) at their top, z = zoom.
// x: TL_PPF px per frame at z=1; y: px, rows from rowHeight() and the CSS (--tl-row, --tl-sub); y 0 = the bottom of T1.
const TL_PPF=6,tl={f0:0,y0:0,z:1,fit:true};
const tlHost=el('div','tl');tlHost.id='timelineHost';
tlHost.innerHTML='<div class="tl-head"><span class="tl-tc"><b></b><i></i></span><canvas class="tl-ruler"></canvas><div class="tl-rh"><i class="tl-rg" data-k="rs"></i><i class="tl-rg" data-k="re"></i></div></div><div class="tl-rows"><div class="tl-names"></div><div class="tl-tracks"></div></div><div class="tl-zero"></div><div class="tl-ph"></div>';
document.getElementById('hold').append(tlHost);
tlHost.addEventListener('pointerenter',()=>{overTimeline=true});tlHost.addEventListener('pointerleave',()=>{overTimeline=false});
// header tools (Magnus: on the same line as the area's editor chip): collapse all, auto keying, Start / End
const tlTools=el('div','tl-tools');
tlTools.innerHTML='<button class="tl-solov" aria-label="Solo in the viewer too" data-tip="Solo in the viewer too" aria-pressed="true" hidden><svg viewBox="0 0 24 24" aria-hidden="true"><circle cx="7.5" cy="7.5" r="1.5"/><path d="M2.5 12C2.5 7.52166 2.5 5.28249 3.89124 3.89124C5.28249 2.5 7.52166 2.5 12 2.5C16.4783 2.5 18.7175 2.5 20.1088 3.89124C21.5 5.28249 21.5 7.52166 21.5 12C21.5 16.4783 21.5 18.7175 20.1088 20.1088C18.7175 21.5 16.4783 21.5 12 21.5C7.52166 21.5 5.28249 21.5 3.89124 20.1088C2.5 18.7175 2.5 16.4783 2.5 12Z"/><path d="M5 21C9.37246 15.775 14.2741 8.88406 21.4975 13.5424"/></svg></button><button class="tl-solo" aria-label="Solo" data-tip="Solo (Num /)" aria-pressed="true" hidden><svg viewBox="0 0 24 24" aria-hidden="true"><path d="M17 12C17 14.7614 14.7614 17 12 17C9.23858 17 7 14.7614 7 12C7 9.23858 9.23858 7 12 7"/><path d="M14 2.20004C13.3538 2.06886 12.6849 2 12 2C6.47715 2 2 6.47715 2 12C2 17.5228 6.47715 22 12 22C17.5228 22 22 17.5228 22 12C22 11.3151 21.9311 10.6462 21.8 10"/><path d="M12.0303 11.9625L16.5832 7.4096M19.7404 4.34462L19.1872 2.35748C19.0853 2.03011 18.6914 1.89965 18.4259 2.11662C16.9898 3.29018 15.4254 4.87091 16.703 7.36419C19.2771 8.56455 20.7466 6.94584 21.8733 5.5853C22.0975 5.3146 21.9623 4.90767 21.6247 4.81005L19.7404 4.34462Z"/></svg><span class="tl-solo-t">Solo</span></button><button class="tl-ak" aria-label="Auto keying" data-tip="Auto keying"><i></i></button><div class="tl-range"><label class="tl-rf" data-k="rs"><span>Start</span><b></b></label><label class="tl-rf" data-k="re"><span>End</span><b></b></label><label class="tl-rf" data-k="len"><span>Length</span><b></b></label></div>';
document.getElementById('hold').append(tlTools);
// MODE CORNERS (Magnus 2026-12-21, replaces the one global corner): an active mode shows in the bottom-right corner
// of ITS OWN panel (timeline solo in the timeline, effect solo in Properties, node solo in Nodes). Empty = hidden.
function modePlace(box,hostId){const h=document.getElementById(hostId),a=h&&h.isConnected&&h.closest('.area');
  if(!a){if(box.parentElement)box.remove();return}
  let c=a.querySelector(':scope>.modes');if(!c){c=el('div','modes');a.append(c)}if(box.parentElement!==c)c.append(box)}
const tlSoloBox=el('div','modes-item tl-solobox');tlSoloBox.append(tlTools.querySelector('.tl-solov'),tlTools.querySelector('.tl-solo'));
const tlLead=el('div','tl-lead');document.getElementById('hold').append(tlLead); // left of the header: the tool button (tltools.js)
for(const ev of ['pointerdown','dblclick','contextmenu'])tlLead.addEventListener(ev,e=>e.stopPropagation());
for(const ev of ['pointerdown','dblclick','contextmenu'])tlTools.addEventListener(ev,e=>e.stopPropagation());
function tlPlaceTools(){const a=tlHost.closest('.area'),head=a&&a.querySelector('.ahead');
  if(head){const after=head.querySelector('.asp');if(tlTools.parentElement!==head||tlTools.previousElementSibling!==after)after.after(tlTools);
    if(tlLead.parentElement!==head||tlLead.nextElementSibling!==after)after.before(tlLead)}
  else{const h=document.getElementById('hold');if(tlTools.parentElement!==h)h.append(tlTools);if(tlLead.parentElement!==h)h.append(tlLead)}}
const tlq=s=>tlHost.querySelector(s),akB=tlTools.querySelector('.tl-ak'),rangeEls=[...tlTools.querySelectorAll('.tl-rf')],ruler=tlq('.tl-ruler'),names=tlq('.tl-names'),tracks=tlq('.tl-tracks'),ph=tlq('.tl-ph'),zeroEl=tlq('.tl-zero'),tcEl=tlq('.tl-tc');
const tlNameW=()=>names.offsetWidth;
const tlW=()=>Math.max(1,tracks.clientWidth),tlH=()=>Math.max(1,tracks.clientHeight);
const cssPx=n=>parseFloat(getComputedStyle(tlHost).getPropertyValue(n))||0;
let RH=48,SH=22,GAP=8; // clip row (rowSync), value row and divider gap, in px
const ppf=()=>TL_PPF*tl.z;
const fx2px=f=>(f-tl.f0)*ppf(),px2f=x=>x/ppf()+tl.f0;
// ROW HEIGHT (Magnus 2026-12-23, replaces the setting and the 1-2x growth): clip rows are --tl-row tall and get lower as you
// zoom out, never under a value row (--tl-sub), so names and buttons always fit. Value rows, text and icons keep one size.
// It follows from the zoom, the panel height and the number of tracks alone, so the same view always looks the same.
// Two halves meet where Start..End fills the width (F F): twice as far in = tallest; there = low enough for every track
// to fit; twice as far out = lowest. A long film also follows the time you see: tallest up to 1 minute, lowest from 10, and the
// lower of the two counts, so F F in a long film is always lowest. Clips outside Start..End do not count, so moving one never changes a height.
let rowTracks=1; // the number of tracks, kept while something is dragged: a new track must not move the rows under the pointer
function rowHeight(){const max=cssPx('--tl-row')||48,min=cssPx('--tl-sub')||22,m=tvM();
  if(!document.body.classList.contains('tl-drag'))rowTracks=Math.max(1,usedMax());
  const all=Math.max(min,Math.min(max,(tlH()-2*m)/rowTracks)),fit=(tlW()-2*m)/((comp.re+1-comp.rs)*TL_PPF);
  const t=Math.max(-1,Math.min(1,Math.log2(tl.z/Math.max(fit,1e-6))));const mins=tlW()/ppf()/comp.fps/60,long=max*Math.pow(min/max,Math.max(0,Math.min(1,Math.log10(Math.max(mins,1e-6))))); // minutes across the panel
  return Math.min(long,all*Math.pow((t<0?min:max)/all,Math.abs(t)))}
function rowSync(){RH=rowHeight();SH=cssPx('--tl-sub')||22;GAP=cssPx('--tl-gap')||8;tlHost.style.setProperty('--tl-rowk',RH/(cssPx('--tl-row')||48))}
const wy2px=y=>y-tl.y0,px2wy=p=>p+tl.y0;
// typed time -> frames at the comp fps: 120 = frames, 55s, 1.5m, 2m30s, 1:30 (m:s), 00:00:55:10 (timecode). null if not a time.
// ONE rule for "key outside its clip" (Magnus 2026-12-22): a key on either EDGE of the clip is inside, like the start;
// red only from one frame further out (L.out is the clip's right edge)
function tlKeyOut(L,f){return f<L.in||f>L.out}
function tlParseTime(t){t=String(t).trim().toLowerCase().replace(',','.');const r=comp.fps,n=Number;let m;
  if(/^-?\d+(\.\d+)?f?$/.test(t))return Math.round(parseFloat(t));
  if((m=t.match(/^(?:(\d+(?:\.\d+)?)h)?\s*(?:(\d+(?:\.\d+)?)m)?\s*(?:(\d+(?:\.\d+)?)s)?\s*(?:(\d+)f)?$/))&&(m[1]||m[2]||m[3]||m[4]))return Math.round(((n(m[1]||0)*60+n(m[2]||0))*60+n(m[3]||0))*r+n(m[4]||0));
  const p=t.split(':');if(p.length>=2&&p.length<=4&&p.every(x=>/^\d+(\.\d+)?$/.test(x))){const v=p.map(n);if(p.length===4)return Math.round(((v[0]*60+v[1])*60+v[2])*r+v[3]);if(p.length===3)return Math.round(((v[0]*60+v[1])*60+v[2])*r);return Math.round((v[0]*60+v[1])*r)}
  return null}
// typed time with maths (Magnus): every time field (playhead frame, Start, End) takes frames, 2s, 1m30s, 1:30, timecode,
// and sums of them ("2s+10", "1:00-12f"); starting with + * / works on the current value ("+2s", "*2")
function tlTimeIn(raw,cur){let t=String(raw).trim().toLowerCase().replace(/,/g,'.');if(!t)return null;const d=tlParseTime(t);if(d!=null)return d;
  if(/^[+*/]/.test(t))t=cur+t;
  t=t.replace(/\d+(?::\d+(?:\.\d+)?){1,3}|(?:\d+(?:\.\d+)?[hms]\s*)+(?:\d+f)?|\d+(?:\.\d+)?f/g,m=>{const v=tlParseTime(m.trim());return v==null?'NaN':'('+v+')'});
  if(!/^[\d.\s+\-*/()]+$/.test(t))return null;try{const v=Function('return ('+t+')')();return isFinite(v)?Math.round(v):null}catch(_){return null}}
function tc(f){const r=Math.round(comp.fps),neg=f<0;f=Math.abs(f);const s=Math.floor(f/r),ff=f-s*r,p=n=>String(n).padStart(2,'0');
  return (neg?'-':'')+`${p(Math.floor(s/3600))}:${p(Math.floor(s/60)%60)}:${p(s%60)}:${p(ff)}`}
function setT(f,seek=true){f=Math.max(0,Math.round(f));if(f===T&&seek)return;T=f;
  evalAll()}
// video follows the playhead (Magnus: it played by itself and ignored the timeline). Stopped = paused on the frame
// at T; playing = runs in step with the comp clock, corrected when it drifts. Runs after every evalAll.
const syncedPlayers=new WeakSet();
function watchVideo(layer,video){
  if(syncedPlayers.has(video))return;
  syncedPlayers.add(video);
  video.addEventListener('seeked',()=>{
    if(layer.video!==video || video.readyState<2)return;
    upload(layer,video);
    dirty=true;
  });
}
function vidSync(){const fps=comp.fps||25;
  for(const L of layers){const v=L.video;if(!v)continue;watchVideo(L,v);const t=sourceTime(L,T+0.5,fps),d=v.duration,inR=T>=L.in&&T<L.out&&t>=0&&(!isFinite(d)||t<d);
    if(playing&&inR){if(v.paused)v.play().catch(()=>{});if(Math.abs(v.currentTime-t)>0.25)try{v.currentTime=t}catch(e){}}
    else{if(!v.paused)v.pause();if(inR&&Math.abs(v.currentTime-t)>0.4/fps){if(v.seeking){if(!v._resync){v._resync=1;v.addEventListener('seeked',()=>{v._resync=0;vidSync()},{once:true})}}else try{v.currentTime=t}catch(e){}}}}} // one seek at a time: piling seeks flooded the server
{const ea=evalAll;evalAll=function(){ea();vidSync()}}
function play(on){
  if(on===undefined)on=!playing;
  if(!on){if(playing){cancelAnimationFrame(playing.raf);playing=null;vidSync();panelRefresh()}return}
  rangeOk();const start=performance.now(),t0=T<comp.rs||T>=comp.re?comp.rs:T;setT(t0);
  const step=now=>{const f=t0+Math.floor((now-start)/1000*comp.fps);
    if(f>comp.re){setT(comp.rs);play(false);play(true);return} // loop the comp
    if(f!==T){T=f;evalAll()}playing.raf=requestAnimationFrame(step)};
  playing={raf:requestAnimationFrame(step)};
}
// ---------- the track layout (world y, unscaled) ----------
const KORDER=['volume','opacity','anchor','position','scale','rotation'];
const tlOpen=L=>selSet.has(L); // keyframe rows show only for what is selected (Magnus)
// an audio clip opens with its Volume row even before it has keys (Magnus); a video's sound shows with A
const kgList=L=>L.keys?[...KORDER.filter(g=>L.keys[g]&&L.keys[g].length&&c3Has(L,g)),...(typeof tlFxKeyed==='function'?tlFxKeyed(L):[])]:[]; // keyed effect values after transform (tlfx.js)
const onTrack=tr=>layers.filter(L=>L.track===tr);

const tlSelKey=()=>[...selSet].map(L=>L.uid).join();
const subsOf=tr=>onTrack(tr).filter(tlSoloOn).flatMap(tlRowsFor); // the rows each layer shows (tlrows.js): solo shows them as they were (Magnus 2026-12-21)
// AE property controls on every property row (Magnus 2026-12-20): stopwatch (animate on/off), then the name, then
// the keyframe navigator: previous key, add/remove a key here, next key
const TL_SW='<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M18.0104 7.48959L19.5 6M20.5 13.5C20.5 18.1944 16.6944 22 12 22C7.30558 22 3.5 18.1944 3.5 13.5C3.5 8.80558 7.30558 5 12 5C16.6944 5 20.5 8.80558 20.5 13.5Z"/><path d="M14.5 2H9.5"/><path d="M12 13.5L15.5 10"/></svg>'; // Hugeicons StopWatchIcon
const TL_PREV='<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M15 6C15 6 9.00001 10.4189 9 12C8.99999 13.5812 15 18 15 18"/></svg>'; // ArrowLeft01Icon
const TL_NEXT='<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M9.00005 6C9.00005 6 15 10.4189 15 12C15 13.5812 9 18 9 18"/></svg>'; // ArrowRight01Icon
// value fields on a keyframe row (Magnus): the property's value at the playhead. They are built by the SAME valueFields as
// Properties (units, pairs, link toggle, drivers, expressions, hover+Backspace, right-click menu) from the same XF_VALS table.
// On a key frame the edit changes that key; elsewhere it acts like the same field in Properties.
let tlLive=[],tlLastFrame=null;
// one box width for every value row: as wide as the longest number on show. It only grows until the rows are built again, so it never jitters in play
let tlValCh=0,tlFitOf=null;
function tlFitVals(fresh){let n=fresh?0:tlValCh;
  for(const f of tlHost.querySelectorAll('.tl-pc .nf.tl-val')){const u=f.querySelector('.unit')?.textContent.length||0;n=Math.max(n,f.querySelector('.val').textContent.length+(u?u+1:0)+.5)} // + the air before a unit
  if(n!==tlValCh){tlValCh=n;tlHost.style.setProperty('--tl-val-ch',n)}}
function tlTypeOf(L){const m=L.mid&&window.CreateMedia&&typeof CreateMedia.item==='function'?CreateMedia.item(L.mid):null;
  if(m)return m.type||m.kind; /* the browser's media type: video, sequence, image, audio, comp */if(L.audioOnly)return 'audio';if(L.video)return 'video';if(L.kind==='Solid'||L.kind==='Adjustment'||L.kind==='Camera'||L.kind==='Empty'||L.kind==='Text'||L.kind==='Paint')return L.kind.toLowerCase();if(L.kind==='Shape')return 'shape';if(L.comp||L.kind==='Comp')return 'comp';return 'image'}
function tlValDefs(L,g){if(XF_VALS[g])return XF_VALS[g].map(d=>[d[5],d[6],xfParam(L,d)]);return typeof tlFxVals==='function'?tlFxVals(L,g):[]}
function tlValFields(L,g){if(g.startsWith('ng.'))return ngKeyFields(g);if(g.startsWith('msk.'))return tlValFields(...kOwn(L,g));const tc=g.startsWith('fx.')&&tlFxControl(L,g);if(tc)return [tc];
  const ctxs=[];let from=null;
  const commit=label=>{if(!from)return;const f0=from;from=null;if(keyAt(L,g,T))setKey(L,g,T);pushUndo(L,f0,stateOf(L),label);tlRender(true)}; // no evalAll: off a key the typed value stays until the frame changes (like Properties)
  for(const [get,set,schema] of tlValDefs(L,g)){
    const p={...schema,field:true}; // a timeline row is too small for a slider
    const ctx={p,label:KLABEL[g],kg:g,onKey:true,get:()=>get(L),base:()=>p.default??get(L),begin:()=>{if(!from)from=stateOf(L)},set:v=>{set(L,v);dirty=true;if(typeof panelRefresh==='function')panelRefresh()},
      commit:()=>commit(KLABEL[g]),change:v=>{ctx.begin();set(L,v);commit(KLABEL[g])},reset:()=>{if(p.default!==undefined)ctx.change(p.default)}};
    if(g.startsWith('fx.'))ctx.inst=fxKInst(L,g);ctxs.push(ctx)}
  if(!ctxs.length)return [];
  const vf=valueFields(ctxs,{L,kg:g});
  for(const c of vf.cs){c.el.classList.add('tl-val');c.el.addEventListener('pointerdown',e=>e.stopPropagation())}
  vf.el.addEventListener('pointerdown',e=>e.stopPropagation());
  const up=()=>{vf.update();const k=!!keyAt(L,g,T);for(const c of vf.cs)c.el.classList.toggle('k',k)};up();tlLive.push(up);
  return [vf.el]}
// Blend mode: not keyable, so no stopwatch or key buttons; the same dropdown as in Properties (one value component)
function tlBlendRow(L,label){const f=el('div','tl-pc tl-nokey'),from=()=>stateOf(L);
  const ctx={p:BLEND_PARAM,label:'blend mode',get:()=>L.blend||'normal',base:()=>'normal',begin(){},set(v){L.blend=v;dirty=true},commit(){},
    change:v=>{const f0=from();L.blend=v;dirty=true;pushUndo(L,f0,stateOf(L),'blend mode');panelRefresh();tlRender(true)},reset:()=>ctx.change('normal')};
  const vf=valueFields([ctx],{L});vf.el.classList.add('tl-dd');vf.el.addEventListener('pointerdown',e=>e.stopPropagation());vf.update();tlLive.push(vf.update);
  f.append(el('i','tl-sw-gap'),label,vf.el,el('i','tl-nav-gap'));return f}
function tlPropBtns(L,g,label){if(g==='blend')return tlBlendRow(L,label);const f=el('div','tl-pc'),[O,k]=kOwn(L,g),a=(O.keys&&O.keys[k])||[],anim=a.length>0; // O = who holds the keys
  let here,prev,next;
  const b=(cls,html,tip,run,off)=>{const x=el('button','tl-pb '+cls);x.innerHTML=html;x.dataset.tip=tip;x.setAttribute('aria-label',tip);x.disabled=!!off;
    x.addEventListener('pointerdown',e=>e.stopPropagation());x.addEventListener('click',e=>{e.stopPropagation();run()});return x};
  const sw=b('sw'+(anim?' on':''),TL_SW,'Stopwatch',()=>{keyEach(L,[g],(anim?'stop animating ':'animate ')+KLABEL[g],(O,k)=>{if(!anim){if(!O.keys?.[k]?.length)setKey(O,k,T);return}if(O.keys)delete O.keys[k];if(O.keys&&!Object.keys(O.keys).length)O.keys=null});tlRender(true)});
  const nav=el('div','tl-nav');
  const back=b('',TL_PREV,'Previous keyframe',()=>setT(prev.f),!prev);
  const toggle=b('kd','<i></i>','Add keyframe',()=>{keyGroup(L,g,!here);tlRender(true)});
  const forward=b('',TL_NEXT,'Next keyframe',()=>setT(next.f),!next);
  nav.append(back,toggle,forward);
  let lastFrame;
  function syncNav(){
    if(lastFrame===T)return;
    lastFrame=T;
    here=keyAt(L,g,T);
    const keys=O.keys?.[k]||[];
    prev=keys.findLast(k=>k.f<T);
    next=keys.find(k=>k.f>T);
    back.disabled=!prev;
    forward.disabled=!next;
    toggle.classList.toggle('on',!!here);
    toggle.dataset.tip=here?'Remove keyframe':'Add keyframe';
    toggle.setAttribute('aria-label',toggle.dataset.tip);
  }
  syncNav();
  tlLive.push(syncNav);
  f.append(sw,label,...tlValFields(L,g),nav);return f}
// Hugeicons View / ViewOffSlash / SquareLock02 / SquareUnlock02
const TL_EYE='<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M21.544 11.045C21.848 11.4713 22 11.6845 22 12C22 12.3155 21.848 12.5287 21.544 12.955C20.1779 14.8706 16.6892 19 12 19C7.31078 19 3.8221 14.8706 2.45604 12.955C2.15201 12.5287 2 12.3155 2 12C2 11.6845 2.15201 11.4713 2.45604 11.045C3.8221 9.12944 7.31078 5 12 5C16.6892 5 20.1779 9.12944 21.544 11.045Z"/><path d="M15 12C15 10.3431 13.6569 9 12 9C10.3431 9 9 10.3431 9 12C9 13.6569 10.3431 15 12 15C13.6569 15 15 13.6569 15 12Z"/></svg>',TL_EYE_OFF='<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M19.439 15.439C20.3636 14.5212 21.0775 13.6091 21.544 12.955C21.848 12.5287 22 12.3155 22 12C22 11.6845 21.848 11.4713 21.544 11.045C20.1779 9.12944 16.6892 5 12 5C11.0922 5 10.2294 5.15476 9.41827 5.41827M6.74742 6.74742C4.73118 8.1072 3.24215 9.94266 2.45604 11.045C2.15201 11.4713 2 11.6845 2 12C2 12.3155 2.15201 12.5287 2.45604 12.955C3.8221 14.8706 7.31078 19 12 19C13.9908 19 15.7651 18.2557 17.2526 17.2526"/><path d="M9.85786 10C9.32783 10.53 9 11.2623 9 12.0711C9 13.6887 10.3113 15 11.9289 15C12.7377 15 13.47 14.6722 14 14.1421"/><path d="M3 3L21 21"/></svg>',TL_LOCK='<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M12 14.5V17.5M13 14.5C13 15.0523 12.5523 15.5 12 15.5C11.4477 15.5 11 15.0523 11 14.5C11 13.9477 11.4477 13.5 12 13.5C12.5523 13.5 13 13.9477 13 14.5Z"/><path d="M16.5 9V6.5C16.5 4.01472 14.4853 2 12 2C9.51471 2 7.49999 4.01472 7.49999 6.5V9"/><path d="M4.2678 18.8447C4.49268 20.515 5.87612 21.8235 7.55965 21.9009C8.97627 21.966 10.4153 22 12 22C13.5847 22 15.0237 21.966 16.4403 21.9009C18.1239 21.8235 19.5073 20.515 19.7322 18.8447C19.8789 17.7547 20 16.6376 20 15.5C20 14.3624 19.8789 13.2453 19.7322 12.1553C19.5073 10.485 18.1239 9.17649 16.4403 9.09909C15.0237 9.03397 13.5847 9 12 9C10.4153 9 8.97627 9.03397 7.55965 9.09909C5.87612 9.17649 4.49268 10.485 4.2678 12.1553C4.12104 13.2453 3.99999 14.3624 3.99999 15.5C3.99999 16.6376 4.12104 17.7547 4.2678 18.8447Z"/></svg>',TL_UNLOCK='<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M12 14.5V17.5M13 14.5C13 15.0523 12.5523 15.5 12 15.5C11.4477 15.5 11 15.0523 11 14.5C11 13.9477 11.4477 13.5 12 13.5C12.5523 13.5 13 13.9477 13 14.5Z"/><path d="M7.5 9V6.5C7.5 4.01472 9.51472 2 12 2C13.9593 2 15.8664 3.25221 16.5 5"/><path d="M4.26781 18.8447C4.49269 20.515 5.87613 21.8235 7.55966 21.9009C8.97627 21.966 10.4153 22 12 22C13.5847 22 15.0237 21.966 16.4403 21.9009C18.1239 21.8235 19.5073 20.515 19.7322 18.8447C19.879 17.7547 20 16.6376 20 15.5C20 14.3624 19.879 13.2453 19.7322 12.1553C19.5073 10.485 18.1239 9.17649 16.4403 9.09909C15.0237 9.03397 13.5847 9 12 9C10.4153 9 8.97627 9.03397 7.55966 9.09909C5.87613 9.17649 4.49269 10.485 4.26781 12.1553C4.12104 13.2453 4 14.3624 4 15.5C4 16.6376 4.12104 17.7547 4.26781 18.8447Z"/></svg>';
function tlTrkBtns(tr){const st=trkOf(tr),f=el('div','tl-tb');f.addEventListener('pointerdown',e=>e.stopPropagation()); // the switches never select the track
  const b=(k,html,tip,on)=>{const x=el('button','tl-pb');x.innerHTML=html;x.dataset.tip=tip;x.setAttribute('aria-label',tip);x.setAttribute('aria-pressed',String(!!on));
    x.addEventListener('pointerdown',e=>e.stopPropagation());
    x.addEventListener('click',e=>{e.stopPropagation();tlTrkToggle(trkOf(tr)[k]?[tr,...tlTrkAll(tr).filter(t=>t!==tr&&trkOf(t)[k])]:tlTrkAll(tr),k)});return x};
  f.append(b('hidden',st.hidden?TL_EYE_OFF:TL_EYE,st.hidden?'Show track':'Hide track',st.hidden),b('locked',st.locked?TL_LOCK:TL_UNLOCK,st.locked?'Unlock track':'Lock track',st.locked));
  return f}
let tlKeep=null; // tracks kept at their size during a drag
function usedMax(){let m=0;for(const L of layers)m=Math.max(m,L.track+1);return m} // highest used V number
const vH=n=>RH+(n<=usedMax()?subsOf(n-1).length*SH:0); // block height of Vn (row + its keyframe rows)
function vTop(n){ // world top of Vn (n>=1); video goes up from 0
  const M=usedMax();let c=0;for(let k=1;k<=Math.min(n,M);k++)c+=vH(k);if(n>M)c+=(n-M)*RH;return -c}
const aTop=n=>GAP+(n-1)*RH; // audio An goes down from the divider
function vAt(wy){if(wy>=0)return 0; // the V number at world y (0 = not video)
  const M=usedMax();let c=0;for(let k=1;k<=M;k++){c+=vH(k);if(-c<=wy)return k}return M+Math.ceil((-wy-c)/RH)}
// ---------- ruler ----------
// ONE set of ticks for the timeline's ruler and the ruler on a clip (tltools.js): seconds, and frame numbers when zoomed in.
// Drawn at the timeline's zoom from frame f0 at x = 0; ty = the top of the numbers
function tlTicks(x,w,h,f0,color,ty){
  const fps=Math.round(comp.fps),steps=[1,2,5,10,fps,2*fps,5*fps,10*fps,30*fps,60*fps,300*fps,600*fps,1800*fps,3600*fps];
  let st=steps[steps.length-1];for(const s of steps)if(s*ppf()>=64){st=s;break}
  let minor=st>=fps?st/(st===fps?5:st/fps>=10?10:st/fps):Math.max(1,st/5);
  x.strokeStyle=color;x.fillStyle=color;x.lineWidth=1;x.font='10px "Google Sans Code", monospace';x.textBaseline='top';
  x.beginPath();
  const a=Math.floor(f0/minor)*minor,b=f0+w/ppf();
  for(let f=a;f<=b;f+=minor){const p=Math.round((f-f0)*ppf())+.5,major=Math.abs(f/st-Math.round(f/st))<1e-6;if(p<0)continue;
    x.moveTo(p,h);x.lineTo(p,h-(major?8:4));
    if(major)x.fillText(st>=fps?(Math.round(f/fps))+'s':String(Math.round(f)),p+3,ty)}
  x.stroke()}
function tlRuler(){
  const d=devicePixelRatio||1,w=ruler.clientWidth,h=ruler.clientHeight;if(!w||!h)return;
  if(ruler.width!==Math.round(w*d)||ruler.height!==Math.round(h*d)){ruler.width=Math.round(w*d);ruler.height=Math.round(h*d)}
  const x=ruler.getContext('2d');x.setTransform(d,0,0,d,0,0);x.clearRect(0,0,w,h);
  rangeOk();const r0=fx2px(comp.rs),r1=fx2px(comp.re+1);
  x.fillStyle=col.dim;if(r0>0)x.fillRect(0,0,Math.min(w,r0),h);if(r1<w)x.fillRect(Math.max(0,r1),0,w-Math.max(0,r1),h);
  tlTicks(x,w,h,tl.f0,col.muted,3);
  for(const g of tlHost.querySelectorAll('.tl-rg'))g.style.left=(g.dataset.k==='rs'?r0:r1)+'px'; // Start / End handles
}
// ---------- tracks ----------
const TL_IC={open:'<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><path d="M18 9.00005C18 9.00005 13.5811 15 12 15C10.4188 15 6 9 6 9"/></svg>',closed:'<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><path d="M9.00005 6C9.00005 6 15 10.4189 15 12C15 13.5812 9 18 9 18"/></svg>',
  collapse:'<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><path d="M18 11.5C18 11.5 13.5811 5.50001 12 5.5C10.4188 5.49999 6 11.5 6 11.5"/><path d="M18 18.5C18 18.5 13.5811 12.5 12 12.5C10.4188 12.5 6 18.5 6 18.5"/></svg>',expand:'<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><path d="M17.9997 12.5C17.9997 12.5 13.5807 18.5 11.9996 18.5C10.4185 18.5 5.99966 12.5 5.99966 12.5"/><path d="M17.9997 5.50005C17.9997 5.50005 13.5807 11.5 11.9996 11.5C10.4185 11.5 5.99966 5.5 5.99966 5.5"/></svg>'}; // Hugeicons Free 4.5.0
const TL_LABELS=['red','orange','yellow','green','cyan','blue','violet','pink'];
const labelCss=c=>!c?'':c[0]==='#'?c:`var(--label-${c})`; // a label name, or any colour (#hex) from the picker / auto colour
function tlSort(){layers.sort((a,b)=>a.track-b.track)} // V1 drawn first; layers on one track keep their order
function tlNormalize(){const m=Math.min(0,...layers.map(L=>L.track));for(const L of layers)L.track=Math.round(L.track-m);tlSort()} // fixed track numbers, never compacted; only lifts everything when something sits below V1
const overlaps=(L,tr,a,b)=>layers.some(o=>o!==L&&o.track===tr&&a<o.out&&b>o.in);
let tlKsel=new Set(); // selected keyframes: 'uid~group~frame' (group '' = the summary on the bar)
// does the layer's picture have see-through pixels? (checked once per source on a tiny copy; videos count as solid)
// a clip's small picture on its bar
function tlThumb(th,L){const c=th.getContext('2d'),k=Math.max(128/L.w,128/L.h);c.clearRect(0,0,128,128);cpFilter(c,L);try{c.drawImage(L.src,(128-L.w*k)/2,(128-L.h*k)/2,L.w*k,L.h*k)}catch(e){}
  th.classList.toggle('al',thumbAlpha(L))}
function thumbAlpha(L){if(!L.src||L.video||L.audioOnly)return false;if(L._alphaOf===L.src)return L._alpha;L._alphaOf=L.src;L._alpha=false;
  try{const c=document.createElement('canvas');c.width=c.height=32;const x=c.getContext('2d',{willReadFrequently:true});x.drawImage(L.src,0,0,32,32);const d=x.getImageData(0,0,32,32).data;for(let i=3;i<d.length;i+=4)if(d[i]<250){L._alpha=true;break}}catch(e){}
  return L._alpha}
// X or Delete removes the selected keyframes (Magnus 2026-12-20), one undo step
function tlDeleteKeys(){if(!tlKsel.size)return false;const by=new Map();
  for(const k of tlKsel){const [u,g,f]=k.split('~'),L=kidL(u);if(!L||!L.keys||tlLocked(L))continue;if(!by.has(L))by.set(L,[]);by.get(L).push([g,+f])}
  const list=[];for(const [L,ks] of by){const from=stateOf(L);for(const [g,f] of ks)for(const gg of (g?[g]:Object.keys(L.keys||{})))delKey(L,gg,f);list.push({L,from,to:stateOf(L)})}
  tlKsel.clear();if(list.length)pushMulti(list,'delete keyframes');evalAll();tlRender(true);return true}
const kid=(L,g,f)=>{[L,g]=kOwn(L,g);return L.uid+'~'+(g||'')+'~'+f};
const kidL=u=>u.startsWith('ng:')?ngKeyHolder(u.slice(3)):u.startsWith('mask')?mskGet(u):layers.find(x=>x.uid===u); // whose key it is: a layer's or a graph's
let tlSig='',tlBoxEl=null;
function place(e,top,h){e.style.top=wy2px(top)+'px';e.style.height=h+'px'}
function tlRender(force){tlAsShown(()=>tlDraw(force))} // while a clip's end is dragged it is drawn as it will be (tltools.js)
function tlDraw(force){
  if(!tlHost.isConnected||!tlHost.offsetParent)return;
  if(layers.some(L=>L.track<0||L.track!==Math.round(L.track)))tlNormalize();
  rangeOk();rowSync();const W=tlW(),H=tlH();
  if(tl.fit&&tl.fitWH!==W+'x'+H){tl.fitWH=W+'x'+H;tlFitCalc()} // Fit holds on resize; selecting never moves the view
  const sig=[tlSolo&&[...tlSolo].map(L=>L.uid).join(),tlSoloView,tlRowsSig(),mskRowsSig(),JSON.stringify(tlTrk),W,H,tl.f0,tl.y0,tl.z,[...selSet].map(L=>L.uid).join(),[...tlKsel].join(),comp.rs,comp.re,sel&&sel.uid,comp.fps,...layers.map(L=>L.uid+L.name+L.in+':'+L.out+':'+(L.sourceStart||0)+':'+L.track+':'+L.color+':'+(L.keys?JSON.stringify(L.keys):'')),JSON.stringify(NG.map(g=>g.nodes.map(n=>n.keys)))].join('|');
  if(srOn)return; // a list is being sorted: its rows must stay
  if(force||sig!==tlSig){tlSig=sig;
    names.textContent='';tracks.textContent='';tlLive=[];
    const y0=tl.y0,y1=px2wy(H),M=usedMax();
    // video: V1 up from the divider; past the highest used track every row is a plain grey RH row
    for(let n=1;n<=M;n++){const t=vTop(n);if(t<y1&&t+vH(n)>y0)tlTrackRow(n,t)}
    {const base=vTop(M);for(let n=M+1+Math.max(0,Math.floor((base-y1)/RH));;n++){const t=base-(n-M)*RH;if(t+RH<=y0)break;if(t<y1)tlTrackRow(n,t)}}
    // ONE set of tracks T1, T2 ... (Magnus 2026-12-20: no separate audio tracks; audio goes on any track)
    // time outside the comp is greyed, endlessly
    const o1=el('div','tl-out');o1.style.left='0';o1.style.width=Math.max(0,Math.min(W,fx2px(comp.rs)))+'px';
    const o2=el('div','tl-out');const r1=Math.max(0,fx2px(comp.re+1));o2.style.left=r1+'px';o2.style.width=Math.max(0,W-r1)+'px';tracks.append(o1,o2);
    if(tlBoxEl)tracks.append(tlBoxEl);
    tlRuler();tlLastFrame=null}
  if(tlLastFrame!==T){
    for(const dot of tracks.querySelectorAll(".tl-key[data-f]"))dot.classList.toggle("now",Number(dot.dataset.f)===T);
    tlLastFrame=T;
  }
  {const [b,i]=tcEl.children,t=tlGInfo?(tlGInfo[0]==='×'?'S':'G'):tc(T),f=tlGInfo||String(T);if(b.textContent!==t)b.textContent=t;if(i.textContent!==f&&!i.classList.contains('edit'))i.textContent=f} // timecode + frame
  for(const f of rangeEls){const v=String(rangeGet(f.dataset.k));const b=f.querySelector('b');if(b.textContent!==v&&!f.classList.contains('edit'))b.textContent=v}
  akB.classList.toggle('on',autoKeyOn);akB.setAttribute('aria-pressed',String(autoKeyOn));
  const x=fx2px(T);ph.style.transform=`translateX(${tlNameW()+x}px)`;ph.hidden=x<0||x>W;{const z=fx2px(0);zeroEl.style.transform=`translateX(${tlNameW()+z}px)`;zeroEl.hidden=z<0||z>W}
}
function tlTrackRow(n,top){ // one video track: header + clip row + its keyframe rows
  const tr=n-1,on=onTrack(tr).filter(tlSoloOn),used=on.length>0;
  const nm=el('div','tl-name'+(used?'':' empty')+(tlTrkOn().includes(tr)?' on':''));nm.dataset.track=tr;place(nm,top,RH);if(tlTrackColor(tr)){nm.classList.add('tc');nm.style.setProperty('--tc',labelCss(tlTrackColor(tr)))}
  const t=el('span','tl-tn');t.textContent=tlTrackName(tr);InlineName.mark(t,'track',tr);nm.append(t);if(used)nm.append(tlTrkBtns(tr));names.append(nm);
  const row=el('div','tl-row'+(used?'':' empty'));row.dataset.track=tr;place(row,top,RH);if(tlTrackColor(tr)){row.classList.add('tc');row.style.setProperty('--tc',labelCss(tlTrackColor(tr)))}
  for(const L of on){
    const bar=el('div','tl-bar'+(tlLocked(L)?' lk':'')+(tlHidden(L)?' hid':'')+(isSel(L)?' on':'')+(L===sel?' act':''));bar.dataset.uid=L.uid;if(L.color)bar.style.setProperty('--lc',labelCss(L.color));
    const lx=fx2px(L.in);bar.style.left=lx+'px';bar.style.width=Math.max(2,(L.out-L.in)*ppf())+'px';
    const lab=el('span','tl-bn'),th=el('canvas','tl-th'),nn=el('span');th.width=th.height=128;nn.textContent=L.name;InlineName.mark(nn,'layer',L.uid); // sharp also when zoomed in
    tlThumb(th,L); // a see-through picture gets a frame so the thumbnail reads (Magnus)
    const ti=el('span','tl-ico tl-ti');ti.innerHTML=cmdIcon('media.'+tlTypeOf(L));ti.dataset.tip=tlTypeOf(L);lab.append(ti);
    {const P=L.parent&&lyByUid(L.parent);if(P){const pi=el('span','tl-ico tl-par');pi.innerHTML=cmdIcon('layer.parent');pi.dataset.tip='Parent: '+P.name;lab.append(pi)}} // a child shows a link (Magnus)
    // type icon before the thumbnail, same icons as the media browser (Magnus)
    if(L.kind!=='Text')lab.append(th);lab.append(nn); // (letters are unreadable this small) no sticky label: out of view is out of view (Magnus, like Premiere)
    if(L.soundOff)bar.classList.add('snd-off');if(L.audioOnly){const w=tlWave(L);w.classList.add('in');bar.append(w)} // an audio clip shows its sound on the bar
    bar.append(lab);
    if(L.keys){const fs=new Set();for(const g in L.keys)if(!pdIsMark(g))for(const k of L.keys[g])fs.add(k.f);
      for(const f of fs){if(tlKeyOut(L,f))continue;const d=el('i','tl-key sum'+(f===T?' now':''));/* display only (Magnus 2026-12-22): open the rows to move keys */d.dataset.f=f;d.style.left=((f-L.in)*ppf())+'px';bar.append(d)}
      if(pdIs(L))for(const k of pdMarks(L)){if(tlKeyOut(L,k.f))continue;const g=pdKey(L),d=el('i','tl-key drw'+(k.f===T?' now':'')+(tlKsel.has(kid(L,g,k.f))?' on':''));d.dataset.f=k.f;d.dataset.g=g;d.style.left=((k.f-L.in)*ppf())+'px';bar.append(d)}} // the drawings of a paint layer (paintlayer.js): these can be grabbed
    bar.append(el('i','tl-trim l'+(tlHotOn(L,'in')?' hot':'')),el('i','tl-trim r'+(tlHotOn(L,'out')?' hot':'')));tlClipRuler(bar,L);row.append(bar)}
  tracks.append(row);
  let y=top+RH;
  for(const {L,g,inG} of subsOf(tr)){
    if(g.startsWith('grp:')){tlGrpRow(L,g,y,on.length>1,tr);y+=SH;continue} // a group header (tlrows.js)
    const sn=el('div','tl-name sub'+(inG?' in':''));sn.dataset.uid=L.uid;sn.dataset.g=g;place(sn,y,SH);const st=el('span');tlNameParts(st,on.length>1&&L,tlRowParts(L,g,inG));if(g==='volume')st.append(tlSoundBtn(L)); /* speaker AFTER the name so all row names start flush (Magnus 2026-12-22) */if(g.startsWith('ng.'))st.prepend(ngKeyMark(g)); // the speaker sits on the Audio row (Magnus)
    sn.append(tlPropBtns(L,g,st));names.append(sn);
    const sr=el('div','tl-row sub');sr.dataset.uid=L.uid;sr.dataset.g=g;place(sr,y,SH);
    if(tlTrackColor(tr))for(const x of [sn,sr]){x.classList.add('tc');x.style.setProperty('--tc',labelCss(tlTrackColor(tr)))} // the track colour, faded, on its keyframe rows (Magnus)
    if(g==='volume'&&L.audio&&!L.audioOnly){const w=tlWave(L);w.style.left=fx2px(L.in)+'px';w.style.width=Math.max(2,(L.out-L.in)*ppf())+'px';sr.append(w)}
    for(const k of (([O,q])=>O.keys&&O.keys[q]||[])(kOwn(L,g))){const d=el('i','tl-key'+(k.f===T?' now':'')+(tlKeyOut(L,k.f)?' out':'')+(tlKsel.has(kid(L,g,k.f))||tlKsel.has(kid(L,'',k.f))?' on':''));d.dataset.f=k.f;d.style.left=fx2px(k.f)+'px';sr.append(d)}
    tracks.append(sr);y+=SH}
}
// ONE selection (Magnus): viewer, timeline and Properties always show the same object, whoever changed it
let tlLastSel=sel;
// a layer's name follows its media item's name (renamed in the media browser = everywhere) until the layer gets its own
function tlNamesFollow(){if(!window.CreateMedia||typeof CreateMedia.item!=='function')return;for(const L of layers){if(!L.mid||L.nameOwn)continue;const m=CreateMedia.item(L.mid);
  if(m&&m.name!==L.name){L.name=m.name;if(L===sel&&typeof panelBuild==='function')panelBuild()}}}
(function tlLoop(){requestAnimationFrame(tlLoop); // scheduled first: one bad frame must never stop the timeline
  selSync();tlNamesFollow(); // open rows stay until U closes them (Magnus 2026-12-22)
  if(tlSolo){for(const L of [...tlSolo])if(!layers.includes(L))tlSolo.delete(L);if(!tlSolo.size)tlSolo=null}tlSoloBox.querySelector('.tl-solo').hidden=!tlSolo;tlSoloFrame();{const v=tlSoloBox.querySelector('.tl-solov');v.hidden=!tlSolo;v.classList.toggle('on',tlSoloView);v.setAttribute('aria-pressed',String(tlSoloView))}for(const u of tlLive)u();tlFitVals(tlLive!==tlFitOf);tlFitOf=tlLive;if(sel!==tlLastSel){tlLastSel=sel;panelBuild();dirty=true}tlPlaceTools();modePlace(tlSoloBox,'timelineHost');tlRender();})();
new ResizeObserver(()=>tlRender(true)).observe(tlHost);
// scrub on the ruler (Ctrl: every 5th frame, Magnus)
ruler.addEventListener('pointerdown',e=>{if(e.button)return;play(false);ruler.setPointerCapture(e.pointerId);
  const r=ruler.getBoundingClientRect(),go=ev=>{const f=px2f(ev.clientX-r.left);setT(ev.ctrlKey?Math.round(f/5)*5:f)};go(e);
  const mvh=ev=>go(ev),up=()=>{ruler.removeEventListener('pointermove',mvh);ruler.removeEventListener('pointerup',up)};
  ruler.addEventListener('pointermove',mvh);ruler.addEventListener('pointerup',up)});
const cy2wy=cy=>px2wy(cy-tracks.getBoundingClientRect().top);
function tlSelect(L){if(sel!==L||selSet.size!==1)selOnly(L)}
// track header: click selects (the clip under the playhead, else the first); drag = move the track, the others slide aside (reorder.js)
names.addEventListener('pointerdown',e=>{const n=e.target.closest('.tl-name');if(!n||e.button||n.classList.contains('empty')&&!n.dataset.track)return;
  const add=e.ctrlKey||e.metaKey;
  if(n.classList.contains('sub')){const L=layers.find(x=>x.uid===n.dataset.uid);if(L)add?selToggle(L):selOnly(L);return}
  const tr=+n.dataset.track,on=onTrack(tr).filter(L=>!tlLocked(L));
  const pick=()=>{const held=add?tlTrkPicked():[],act=on.find(inTime)||on[0];selList(on.length?[...on.filter(L=>L!==act),act]:[],add);tlTrkHold(on.length?held:[...held,tr]);panelBuild();tlRender(true)}, // click a track = all its clips
    several=!add&&tlTrkAll(tr).length>1; // one of several selected tracks: maybe a drag of them all, selected alone on release
  if(!several)pick();
  tl.fit=false;
  // every visible track with its open rows, name column and lane together
  const items=()=>{const out=new Map();for(const x of [...names.children,...tracks.children]){let k=x.dataset.track;
      if(k==null){const L=x.dataset.uid&&layers.find(q=>q.uid===x.dataset.uid);if(!L)continue;k=L.track}
      k=+k;if(!out.has(k))out.set(k,{key:k,els:[]});out.get(k).els.push(x)}
    return [...out.values()].sort((p,q)=>q.key-p.key)};
  sortDrag(e,{key:tr,moved:()=>tlTrkAll(tr).filter(t=>!tlLocked({track:t})),tap:()=>{if(several)pick()},items:()=>on.length?items():[],box:()=>tlSortBox(items),drop:order=>{const was=[...order].sort((p,q)=>q-p),to=new Map(order.map((k,i)=>[k,was[i]])); // track -> its new number
    const snap=layers.map(L=>({L,from:snapT(L)}));
    for(const L of layers)if(to.has(L.track))L.track=to.get(L.track);
    const tf=JSON.stringify(tlTrk),old={...tlTrk};for(const k of to.keys())delete tlTrk[k];for(const [k,v] of to)if(old[k])tlTrk[v]=old[k];if(tlTrkPicked().length)tlTrkHold(tlTrkPicked().map(t=>to.get(t)??t)); // the name, colour and switches travel with the track
    const u0=undo[undo.length-1];tlSort();pushMulti(snap.map(o=>({L:o.L,from:o.from,to:snapT(o.L)})),'move track');if(undo[undo.length-1]!==u0)undo[undo.length-1].trk={from:tf,to:JSON.stringify(tlTrk)};dirty=true;tlRender(true)}})});
// clips and keys: click selects (Ctrl adds / removes); a drag ALWAYS draws a box (Magnus) that selects the clips and
// keyframes it touches; G moves. Only a clip's ends still drag (trim, Ctrl snaps).
tracks.addEventListener('pointerdown',e=>{
  if(e.button)return;if(!(e.ctrlKey||e.metaKey||e.shiftKey))tlTrkHold([]);
  {const b=e.target.closest('.tl-bar,.tl-row.sub'),L=b&&layers.find(x=>x.uid===b.dataset.uid);if(L&&tlLocked(L)){e.preventDefault();return}} // locked track: hands off
  if(typeof tlTool!=='undefined'&&tlTool!=='select'&&tlToolDown(e)){e.preventDefault();return} // Q tools (razor, ripple, roll, slide, track select)
  const add=e.ctrlKey||e.metaKey||e.shiftKey,trim=e.target.closest('.tl-trim');
  if(trim){const L=layers.find(x=>x.uid===trim.closest('.tl-bar').dataset.uid);if(L)tlTrim(e,L,trim.classList.contains('l')?'in':'out');return}
  const r0=tracks.getBoundingClientRect(),x0=e.clientX,y0=e.clientY;let box=null,x1=x0,y1=y0;
  // Magnus: a plain drag on a clip or key MOVES it (Premiere); from empty space, or with Ctrl, it draws a box
  const onKey=e.target.closest('.tl-key'),onBar=e.target.closest('.tl-bar');
  const thR=onBar&&onBar.querySelector('.tl-th')?.getBoundingClientRect(),onTh=!!thR&&x0>=thR.left&&x0<=thR.right&&y0>=thR.top&&y0<=thR.bottom; // the label lets the pointer through to the clip
  if(!(e.ctrlKey||e.metaKey)&&(onKey||onBar)){
    const mv0=ev=>{if(Math.hypot(ev.clientX-x0,ev.clientY-y0)<4)return;tracks.removeEventListener('pointermove',mv0);tracks.removeEventListener('pointerup',up0);
      const sr=e.target.closest('.tl-row.sub'),L=layers.find(x=>x.uid===(onBar||sr).dataset.uid);if(!L)return;
      if(onKey){const id=kid(L,sr?sr.dataset.g:onKey.dataset.g||'',+onKey.dataset.f);if(!tlKsel.has(id))tlKsel=new Set([id]);if(!isSel(L))selOnly(L)}
      else{if(!isSel(L))selOnly(L);tlKsel.clear()}
      tlGrab({p0:[x0,y0],drag:true,dup:e.altKey&&!onKey});tlG&&tlG.move(ev)};
    const up0=()=>{tracks.removeEventListener('pointermove',mv0);tracks.removeEventListener('pointerup',up0);const was=[...selSet];tlClick(e,add);
      if(lyThumbTap(!add&&!onKey&&onTh?layers.find(x=>x.uid===onBar.dataset.uid):null,was))return; // double-click a solid's thumbnail = its colour (layers.js)
      if(ncClipTap(!add&&!onKey&&onBar?layers.find(x=>x.uid===onBar.dataset.uid):null))return; // double-click a comp clip = into it
      if(onKey){const f=+onKey.dataset.f,now=performance.now();if(tlKeyTap.f===f&&now-tlKeyTap.t<400){tlKeyTap={t:0,f:null};setT(f);tlRender(true)}else tlKeyTap={t:now,f}}
      }; // rows open with U (Magnus 2026-12-22), not double-click; double-click a key = playhead to it
    tracks.setPointerCapture(e.pointerId);tracks.addEventListener('pointermove',mv0);tracks.addEventListener('pointerup',up0);return}
  tracks.setPointerCapture(e.pointerId);
  const mvh=ev=>{if(!box&&Math.hypot(ev.clientX-x0,ev.clientY-y0)<4)return;
    x1=ev.clientX;y1=ev.clientY;if(!box){box=tlBoxEl=el('div','tl-box');tracks.append(box)}
    box.style.left=(Math.min(x0,ev.clientX)-r0.left)+'px';box.style.top=(Math.min(y0,ev.clientY)-r0.top)+'px';
    box.style.width=Math.abs(ev.clientX-x0)+'px';box.style.height=Math.abs(ev.clientY-y0)+'px'};
  const up=ev=>{tracks.removeEventListener('pointermove',mvh);tracks.removeEventListener('pointerup',up);
    if(!box){tlClick(e,add);return}
    const R={left:Math.min(x0,x1),right:Math.max(x0,x1),top:Math.min(y0,y1),bottom:Math.max(y0,y1)};box.remove();tlBoxEl=null;
    const hitR=q=>q.right>=R.left&&q.left<=R.right&&q.bottom>=R.top&&q.top<=R.bottom;
    const got=new Set(),ks=new Set();
    for(const k of tracks.querySelectorAll('.tl-key:not(.sum)')){if(!hitR(k.getBoundingClientRect()))continue;
      const bar=k.closest('.tl-bar'),sr=k.closest('.tl-row.sub'),L=layers.find(x=>x.uid===(bar||sr).dataset.uid);if(!L||tlLocked(L))continue;
      ks.add(kid(L,sr?sr.dataset.g:k.dataset.g||'',+k.dataset.f));got.add(L)} // a key's layer stays selected, so its rows stay open
    for(const b of tracks.querySelectorAll('.tl-bar'))if(hitR(b.getBoundingClientRect())){const L=layers.find(x=>x.uid===b.dataset.uid);if(L&&!tlLocked(L))got.add(L)}
    if(!add)tlKsel.clear();for(const k of ks)tlKsel.add(k);
    selList([...got],add);tlRender(true)};
  tracks.addEventListener('pointermove',mvh);tracks.addEventListener('pointerup',up);
});
function tlClick(e,add){ // a click without a drag
  const key=e.target.closest('.tl-key'),bar=e.target.closest('.tl-bar'),sr=e.target.closest('.tl-row.sub');
  const L=(bar||sr)&&layers.find(x=>x.uid===(bar||sr).dataset.uid);
  if(key&&L){const id=kid(L,sr?sr.dataset.g:key.dataset.g||'',+key.dataset.f);
    if(add){tlKsel.has(id)?tlKsel.delete(id):tlKsel.add(id);if(!isSel(L))selToggle(L)}else{tlKsel=new Set([id]);if(!isSel(L))selOnly(L);else{sel=L;dirty=true}}
    tlRender(true);return}
  if(bar&&L){add?selToggle(L):selOnly(L);if(!add)tlKsel.clear();tlRender(true);return}
  if(sr&&L){if(!add){tlKsel.clear();sel=L;dirty=true}tlRender(true);return}
  if(!add){selOnly(null);tlKsel.clear()}tlRender(true)}
// Ctrl snapping everywhere in the timeline (Magnus 2026-12-20): a hit shows a guide line across the tracks.
// Clips snap to clip ends, the playhead and Start/End; keys snap to other keys, clip ends, the playhead and Start/End.
const TL_SNAP_PX=12,tlSnapEl=el('div','tl-snapline');document.body.append(tlSnapEl);
function tlSnapShow(f){if(f==null){tlSnapEl.style.display='none';return}const r=tracks.getBoundingClientRect();
  tlSnapEl.style.display='block';tlSnapEl.style.left=(r.left+fx2px(f))+'px';tlSnapEl.style.top=r.top+'px';tlSnapEl.style.height=r.height+'px'}
// best offset that puts any of refs on any of targets (within TL_SNAP_PX); null when nothing is near
function tlBestSnap(refs,targets){let best=null;for(const t of targets)for(const r of refs){const d=t-r;if(Math.abs(d*ppf())<TL_SNAP_PX&&(!best||Math.abs(d)<Math.abs(best.d)))best={d,at:t}}return best}
const tlEdgeTargets=skip=>[T,comp.rs,comp.re+1,...layers.filter(o=>!skip.includes(o)&&!tlHidden(o)).flatMap(o=>[o.in,o.out])];
const tlKeyTargets=skipIds=>[...layers,...NG.filter(g=>ngKeyUsers(g.id).length).map(g=>ngKeyHolder(g.id))].filter(o=>!tlHidden(o)&&o.keys).flatMap(o=>Object.entries(o.keys).flatMap(([g,a])=>a.filter(k=>!skipIds.has(kid(o,g,k.f))&&!skipIds.has(kid(o,'',k.f))).map(k=>k.f)));
// A clip end that is dragged (Magnus 2026-12-23): the part that goes away or is added is dark, a dashed line stands where the clip
// ended or started; the change comes on release (tlToolDrag, tltools.js). Every selected clip follows: all ends move the
// same number of frames, one that meets its neighbour or is down to one frame stops there and the others go on.
// ends: [{A,B}] = the clip that ends and the clip that starts at the cut; a plain trim has only one of them
function tlEndsDrag(e,L,ends,label){const own=[...new Set(ends.flatMap(c=>[c.A,c.B]).filter(Boolean))],first=ends[0];
  for(const c of ends){c.f=c.A?c.A.out:c.B.in;const near=layers.filter(o=>o!==c.A&&o!==c.B&&o.track===(c.A||c.B).track);
    c.lo=c.A?c.A.in+1:Math.max(-Infinity,...near.filter(o=>o.out<=c.f).map(o=>o.out));c.hi=c.B?c.B.out-1:Math.min(Infinity,...near.filter(o=>o.in>=c.f).map(o=>o.in))}
  tlToolDrag(e,own,(d,ev)=>{d=tlSnapF(first.f+d,ev,own)-first.f;for(const {A,B,f,lo,hi} of ends){const n=clamp(f+d,lo,hi);if(A)A.out=n;if(B)trimStart(B,n)}},label,L)}
function tlTrim(e,L,kind){if(!isSel(L))selOnly(L);const ls=fwAll(L);tlEndsDrag(e,L,ls.map(o=>kind==='in'?{B:o}:{A:o}),ls.length>1?'trim '+ls.length+' clips':'trim '+L.name)}
// G over the timeline (Magnus): selected keyframes move in time; with no keys selected the selected clips move,
// in time with X and to other V tracks with Y. Click / Enter = keep, Esc / right-click = cancel, Ctrl snaps.
let tlPtr=null,tlG=null,tlGInfo=null; // tlGInfo: the G readout, shown in the timecode cell (no floating labels)
tlHost.addEventListener('pointermove',e=>{tlPtr=[e.clientX,e.clientY]});
// Shift+D (Magnus 2026-12-22, like Blender): duplicate the selected clips; the copies follow the pointer in the G move and a
// click places them (keys, snapping, X/Y, typed offsets as G). Esc / right-click = no copy. One undo step.
function tlDupMove(){tlKsel=new Set();if(!selSet.size)return;tlGrab({dup:true})}
// is there room for clips {in, out, tr} moved df frames and dv tracks? skip = clips that are not in the way
const tlFits=(list,df,dv,skip)=>list.every(o=>o.tr+dv>=0&&!layers.some(x=>!skip.includes(x)&&x.track===o.tr+dv&&o.in+df<x.out&&o.out+df>x.in));
// opt.by = [frames, tracks]: move that far at once, no pointer (the arrow keys, tledit.js)
function tlGrab(opt={}){
  if(tlG)return;
  const picks=[...tlKsel].map(k=>{const [u,gg,ff]=k.split('~');return {L:kidL(u),g:gg,f:+ff}}).filter(p=>p.L&&p.L.keys);
  const clips=[...selSet];if(!picks.length&&!clips.length)return;
  const keysMode=picks.length>0,p0=opt.p0||tlPtr||[0,0];tl.fit=false;play(false);
  const Ls=keysMode?[...new Set(picks.map(p=>p.L))]:clips,
    snaps=Ls.map(L=>({L,from:snapT(L),kj:JSON.stringify(L.keys||null),in:L.in,out:L.out,tr:L.track}));
  const v0=vAt(cy2wy(p0[1]));let last={df:0,dv:0};
  const dup=!keysMode&&!!opt.dup,ghost=dup,stay=!keysMode&&!dup; // G moves clips the same way as a plain drag (Magnus): ghost stays at the original place; // Alt+drag: ghosts show where the copies land. Plain drag (Magnus, inverted): the clip itself moves with its keys, a ghost stays at the original place // Alt+drag (Magnus): the clips stay, copies land where the ghost is // dragging clips (Magnus): they stay put, a ghost shows where they land; release = there, right-click = cancel
  if(!opt.by)document.body.classList.add('tl-drag');
  const fits=(df,dv)=>tlFits(snaps,df,dv,dup?[]:clips);
  const apply=(df,dv)=>{if(keysMode){
      for(const o of snaps){o.L.keys=JSON.parse(o.kj);
        for(const gg in o.L.keys){const mine=new Set(picks.filter(p=>p.L===o.L&&(!p.g||p.g===gg)).map(p=>p.f));if(!mine.size)continue;
          const a=o.L.keys[gg],moved=a.filter(k=>mine.has(k.f)).map(k=>({f:k.f+df,v:k.v}));
          const kept=a.filter(k=>!mine.has(k.f)&&!moved.some(m=>m.f===k.f));o.L.keys[gg]=[...kept,...moved].sort((x,y)=>x.f-y.f)}}
      tlKsel=new Set(picks.map(p=>kid(p.L,p.g,p.f+df)));evalAll()}
    else{for(const o of snaps){o.L.in=o.in+df;o.L.out=o.out+df;o.L.track=o.tr+dv;
        o.L.keys=JSON.parse(o.kj);if(o.L.keys)for(const gg in o.L.keys)for(const k of o.L.keys[gg])k.f+=df} // the keys travel with their clip (Magnus)
      tlSort();evalAll()}
    last={df,dv};dirty=true};
  const save=()=>pushMulti(snaps.map(o=>({L:o.L,from:o.from,to:snapT(o.L)})),keysMode?'move keys':'move clips');
  if(opt.by){apply(...opt.by);save();tlRender(true);return}
  // the same modal grammar as G in the viewer: X / Y lock an axis (again = free), Shift = the main direction,
  // typed numbers = exact offset (frames, or tracks with Y), Backspace edits, Ctrl snaps
  let axis=null,typed='',lastEv={clientX:p0[0],clientY:p0[1],ctrlKey:false,shiftKey:false};
  const recompute=()=>{const ev=lastEv;let df=Math.round((ev.clientX-p0[0])/ppf()),dv=0;
    if(!keysMode){const v=vAt(cy2wy(ev.clientY));dv=v>0&&v0>0?v-v0:last.dv}
    let ax=axis;if(!ax&&ev.shiftKey)ax=Math.abs(ev.clientX-p0[0])>=Math.abs(ev.clientY-p0[1])?'x':'y';
    const n=typed&&typed!=='-'?parseFloat(typed):null;
    if(n!==null&&Number.isFinite(n)){if(ax==='y'){dv=Math.round(n);df=0}else{df=Math.round(n);if(!ax)dv=0}}
    let hit=null;
    if(n===null&&ev.ctrlKey&&ax!=='y'){ // snap every moving key / clip end, at its dragged place, to the targets
      const refs=keysMode?picks.map(p=>p.f+df):snaps.flatMap(o=>[o.in+df,o.out+df]);
      const ts=keysMode?[...tlKeyTargets(new Set(picks.map(p=>kid(p.L,p.g,p.f)))),...tlEdgeTargets([])]:tlEdgeTargets(clips);
      hit=tlBestSnap(refs,ts);if(hit)df+=hit.d}
    tlSnapShow(hit&&hit.at);
    if(ax==='x')dv=0;if(ax==='y')df=0;if(keysMode)dv=0;
    if(ghost){if(fits(df,dv))last={df,dv};else if(fits(df,last.dv))last={df,dv:last.dv};tlGhostShow(snaps.map(o=>({in:o.in+last.df,out:o.out+last.df,t:o.tr+last.dv,m:{name:o.L.name}})))}
    else if(keysMode||fits(df,dv))apply(df,dv);else if(fits(df,last.dv))apply(df,last.dv);
    if(stay){tlGhostShow(snaps.map(o=>({in:o.in,out:o.out,t:o.tr,m:{name:o.L.name}})));tlLandShow(Math.min(...snaps.map(o=>o.in))+last.df)}
    tlGInfo=(last.df>=0?'+':'')+last.df+'f'+(keysMode?'':' · T'+(last.dv>=0?'+':'')+last.dv)+(axis?' · '+axis.toUpperCase():'')+(typed?' · '+typed:'');tlRender(true)};
  const mv=ev=>{if(ev.buttons&2){done(false);const sup=e=>{e.preventDefault();e.stopPropagation()};addEventListener('contextmenu',sup,true);const f=e=>{if(e.button===2){removeEventListener('mouseup',f,true);setTimeout(()=>removeEventListener('contextmenu',sup,true),60)}};addEventListener('mouseup',f,true);return}lastEv=ev;recompute()}; // the right button while dragging cancels (no pointerdown fires for a second button)
  const done=ok=>{tlSnapShow(null);removeEventListener('pointermove',mv,true);removeEventListener('pointerdown',pd,true);removeEventListener('keydown',kd,true);removeEventListener('keyup',ku,true);removeEventListener('pointerup',pu,true);removeEventListener('contextmenu',cm,true);
    document.body.classList.remove('tl-drag');tlG=null;tlGInfo=null;
    if(dup){tlGhostHide();if(ok&&(last.df||last.dv)&&fits(last.df,last.dv)){const before=[...layers],sb=[...selSet],made=[];
        for(const o of snaps){const N=layerClone(o.L);lyCopyName(o.L,N);N.in=o.in+last.df;N.out=o.out+last.df;N.track=o.tr+last.dv;if(N.keys)for(const gg in N.keys)for(const k of N.keys[gg])k.f+=last.df;
          layers.splice(layers.indexOf(o.L)+1,0,N);made.push(N)}
        tlSort();selList(made);pushStruct(before,sb,[],made.length>1?'duplicate clips':'duplicate clip');afterLayerEdit()}
      dirty=true;tlRender(true);return}
    if(ghost){tlGhostHide();if(ok)apply(last.df,last.dv)}
    if(stay)tlGhostHide();
    if(!ok){for(const o of snaps){o.L.keys=JSON.parse(o.kj);o.L.in=o.in;o.L.out=o.out;o.L.track=o.tr}if(keysMode)tlKsel=new Set(picks.map(p=>kid(p.L,p.g,p.f)));tlSort();evalAll()}
    else save();
    dirty=true;tlRender(true)};
  const pd=ev=>{ev.preventDefault();ev.stopPropagation();done(ev.button===0)};
  const pu=ev=>{if(opt.drag&&ev.button===0){ev.preventDefault();ev.stopPropagation();done(true)}}; // a drag keeps on release
  const cm=ev=>{ev.preventDefault();ev.stopPropagation()};
  const ku=ev=>{if(ev.key==='Shift'||ev.key==='Control'){lastEv={...lastEv,shiftKey:ev.shiftKey,ctrlKey:ev.ctrlKey};recompute()}};
  const kd=ev=>{
    if(ev.code==='KeyX'||ev.code==='KeyY'){ev.preventDefault();ev.stopPropagation();const k=ev.code==='KeyX'?'x':'y';if(keysMode&&k==='y')return;axis=axis===k?null:k;recompute();return}
    if(/^[0-9]$/.test(ev.key)||ev.key==='-'||ev.key==='.'){ev.preventDefault();ev.stopPropagation();typed=ev.key==='-'?(typed.startsWith('-')?typed.slice(1):'-'+typed):typed+ev.key;recompute();return}
    if(ev.key==='Backspace'){ev.preventDefault();ev.stopPropagation();typed=typed.slice(0,-1);recompute();return}
    if(ev.key==='Shift'||ev.key==='Control'){lastEv={...lastEv,clientX:lastEv.clientX,clientY:lastEv.clientY,shiftKey:ev.shiftKey,ctrlKey:ev.ctrlKey};recompute();return}
    if(ev.code==='KeyG'){ev.preventDefault();ev.stopPropagation();return}
    if(ev.key==='Enter'){ev.preventDefault();ev.stopPropagation();done(true)}else if(ev.key==='Escape'){ev.preventDefault();ev.stopPropagation();done(false)}};
  addEventListener('pointermove',mv,true);addEventListener('pointerdown',pd,true);addEventListener('keydown',kd,true);addEventListener('keyup',ku,true);addEventListener('pointerup',pu,true);addEventListener('contextmenu',cm,true);
  tlG={done,move:mv}}
// S with keyframes selected (Magnus 2026-12-20): scale them in time around the playhead, like Blender.
// Factor = pointer distance from the playhead / distance at the start; typed number = exact factor; Ctrl = steps of 0.1;
// Enter/click keep, Esc/right-click cancel. Keys that land on the same frame merge (the moved one wins).
function tlScaleKeys(){
  if(tlG||!tlKsel.size)return;
  const picks=[...tlKsel].map(k=>{const [u,gg,ff]=k.split('~');return {L:kidL(u),g:gg,f:+ff}}).filter(p=>p.L&&p.L.keys);if(!picks.length)return;
  play(false);const piv=T,Ls=[...new Set(picks.map(p=>p.L))],snaps=Ls.map(L=>({L,from:snapT(L),kj:JSON.stringify(L.keys)}));
  const px=()=>tracks.getBoundingClientRect().left+fx2px(piv);const p0=tlPtr||[px()+100,0];let d0=p0[0]-px();if(Math.abs(d0)<8)d0=d0<0?-8:8;
  let typed='',fac=1,lastEv={clientX:p0[0],ctrlKey:false};
  const nf=f=>Math.round(piv+(f-piv)*fac);
  const apply=()=>{for(const o of snaps){o.L.keys=JSON.parse(o.kj);
      for(const gg in o.L.keys){const mine=new Set(picks.filter(p=>p.L===o.L&&(!p.g||p.g===gg)).map(p=>p.f));if(!mine.size)continue;
        const a=o.L.keys[gg],moved=a.filter(k=>mine.has(k.f)).map(k=>({f:nf(k.f),v:k.v})),out=new Map();
        for(const k of a)if(!mine.has(k.f))out.set(k.f,k);for(const k of moved)out.set(k.f,k);o.L.keys[gg]=[...out.values()].sort((x,y)=>x.f-y.f)}}
    tlKsel=new Set(picks.map(p=>kid(p.L,p.g,nf(p.f))));evalAll();dirty=true};
  const recompute=()=>{const n=typed&&typed!=='-'&&typed!=='.'?parseFloat(typed):null;
    if(n!==null&&Number.isFinite(n))fac=n;else{fac=(lastEv.clientX-px())/d0;if(lastEv.ctrlKey)fac=Math.round(fac*10)/10}
    apply();tlGInfo='×'+(Math.round(fac*100)/100)+(typed?' · '+typed:'');tlRender(true)};
  document.body.classList.add('tl-drag');
  const mv=ev=>{if(ev.buttons&2){done(false);return}lastEv={clientX:ev.clientX,ctrlKey:ev.ctrlKey};recompute()};
  const done=ok=>{removeEventListener('pointermove',mv,true);removeEventListener('pointerdown',pd,true);removeEventListener('keydown',kd,true);removeEventListener('keyup',ku,true);removeEventListener('contextmenu',cm,true);
    document.body.classList.remove('tl-drag');tlG=null;tlGInfo=null;
    if(!ok){for(const o of snaps)o.L.keys=JSON.parse(o.kj);tlKsel=new Set(picks.map(p=>kid(p.L,p.g,p.f)));evalAll()}
    else if(fac!==1)pushMulti(snaps.map(o=>({L:o.L,from:o.from,to:snapT(o.L)})),'scale keys');
    dirty=true;tlRender(true)};
  const pd=ev=>{ev.preventDefault();ev.stopPropagation();done(ev.button===0)};
  const cm=ev=>{ev.preventDefault();ev.stopPropagation()};
  const ku=ev=>{if(ev.key==='Control'){lastEv={...lastEv,ctrlKey:false};recompute()}};
  const kd=ev=>{ev.preventDefault();ev.stopPropagation();
    if(/^[0-9]$/.test(ev.key)||ev.key==='.'){typed+=ev.key;recompute()}
    else if(ev.key==='-'){typed=typed.startsWith('-')?typed.slice(1):'-'+typed;recompute()}
    else if(ev.key==='Backspace'){typed=typed.slice(0,-1);recompute()}
    else if(ev.key==='Control'){lastEv={...lastEv,ctrlKey:true};recompute()}
    else if(ev.key==='Enter')done(true);else if(ev.key==='Escape')done(false)};
  addEventListener('pointermove',mv,true);addEventListener('pointerdown',pd,true);addEventListener('keydown',kd,true);addEventListener('keyup',ku,true);addEventListener('contextmenu',cm,true);
  tlG={done,move:mv};recompute()}
// label colour: right-click a clip
function colorMenu(L,x,y){ // acts on every selected clip (Magnus: several picked = the same happens to all)
  const set=c=>{const ts=selSet.has(L)?[...selSet]:[L];pushMulti(ts.map(o=>{const from=snapT(o);o.color=c;return {L:o,from,to:snapT(o)}}),'label colour');tlRender(true)};
  openMenu(x,y,labelItems(L.color,set,()=>colorPick(L,x,y)));
}
// the label colours as menu lines, for a clip, a track, a marker, a node. custom = opens the picker
const labelItems=(cur,set,custom)=>[{label:'None',checked:!cur,action:()=>set(null)},...TL_LABELS.map(c=>({label:c[0].toUpperCase()+c.slice(1),swatch:labelCss(c),checked:cur===c,action:()=>set(c)})),
  ...(custom?['sep',{label:'Custom…',swatch:cur&&cur[0]==='#'?cur:'',checked:!!cur&&cur[0]==='#',action:custom}]:[])]; // any colour: our ONE colour picker (Magnus)
function labelPick(cur,x,y,onChange,onClose){if(!window.CreatePicker)return;
  const a=el('div','tl-pickat');a.style.left=x+'px';a.style.top=y+'px';document.body.append(a);
  const hex=cur&&cur[0]==='#'?cur:(()=>{const p=el('i');p.style.color=cur?labelCss(cur):'var(--accent)';document.body.append(p);const m=getComputedStyle(p).color.match(/[\d.]+/g);p.remove();return '#'+m.slice(0,3).map(v=>(+v).toString(16).padStart(2,'0')).join('')})();
  CreatePicker.open({anchor:a,hex,onChange,onClose:ok=>{a.remove();onClose(ok)}})}
function colorPick(L,x,y){const ts=selSet.has(L)?[...selSet]:[L],snaps=ts.map(o=>({o,from:snapT(o),c:o.color}));
  labelPick(L.color||'violet',x,y,hex=>{for(const s of snaps){s.o.color=hex;s.o.colorAuto=true}tlRender(true)},
    ok=>{if(!ok){for(const s of snaps)s.o.color=s.c}else pushMulti(snaps.map(s=>({L:s.o,from:s.from,to:snapT(s.o)})),'label colour');tlRender(true)})}
// track colour: right-click a track header (Magnus). It tints the track's background, never the clips.
function trackColorMenu(tr,x,y){const st=tlTrk[tr]=tlTrk[tr]||{};
  const set=c=>tlTrkSet(tlTrkAll(tr),'color',c||undefined,'track colour');
  openMenu(x,y,[{label:'Rename…',action:()=>trackRename(tr)},...InlineName.numberItem('track',tr),'sep',...labelItems(st.color,set)])}
const tlTrackColor=tr=>(tlTrk[tr]||{}).color||null;
tlHost.addEventListener('contextmenu',e=>{const b=e.target.closest('.tl-bar');
  {const r=e.target.closest('.tl-name.sub,.tl-row.sub');const L=r&&layers.find(x=>x.uid===r.dataset.uid);if(L&&r.dataset.g&&!r.dataset.g.startsWith('grp:')){e.preventDefault();openMenu(e.clientX,e.clientY,[{label:'Close row',action:()=>tlRowClose(L,r.dataset.g)}]);return}}
  {const nm=e.target.closest('.tl-name[data-track]');if(nm){e.preventDefault();trackColorMenu(+nm.dataset.track,e.clientX,e.clientY);return}}
  if(!b){if(e.target.closest('.tl-tracks')){e.preventDefault();openMenu(e.clientX,e.clientY,[...LY_NEW_ITEMS(),'sep',{cmd:'timeline.frame_all',label:'Frame all'},{cmd:'timeline.frame_selected',label:'Frame selected'}])}return}
  e.preventDefault();const L=layers.find(x=>x.uid===b.dataset.uid);if(L){layerMenu(L,e.clientX,e.clientY,()=>{tlFrameSel();tlRender(true)});tlRender(true)}});
// ---------- the view ----------
const tvM=()=>cssPx('--tl-margin')||24;
const ZMIN=.001,ZMAX=12,zc=z=>Math.min(ZMAX,Math.max(ZMIN,z));
function tlFrame(f0,f1,rows){ // fit frames f0..f1 and the world y range rows() into the tracks view
  const W=tlW(),H=tlH(),m=tvM();
  tl.z=zc((W-2*m)/((f1-f0)*TL_PPF));rowSync(); // time alone decides the zoom, the zoom decides the row height, then the rows are measured
  const [ya,yb]=rows(),h=yb-ya;tl.f0=(f0+f1)/2-W/2/ppf();tl.y0=h<=H-2*m?(ya+yb)/2-H/2:yb-(H-m)} // too tall: keep the bottom (T1 side) in view, scroll up for the rest
function tlFitCalc(){rangeOk();const M=usedMax();let f0=comp.rs,f1=comp.re+1;for(const L of layers){f0=Math.min(f0,L.in);f1=Math.max(f1,L.out)}tlFrame(f0,f1,()=>[M?vTop(M):-RH,0])} // Home / F F: frame ALL, the comp + every clip + every used track (Magnus)
function tlFit(){tl.fit=true;tl.fitWH=tlW()+'x'+tlH();tlFitCalc();tlRender(true)}
// scroll just enough to see frame f and the clip row of track tr (null = leave that way alone), same zoom; right = room kept beside f
function tlReveal(tr,f,right=0){const W=tlW(),H=tlH(),m=tvM();
  if(f!=null){const x=fx2px(f);if(x<0||x>W-right)tl.f0=f-Math.min(m,W/4)/ppf()}
  if(tr!=null){const y=wy2px(vTop(tr+1));if(y<0)tl.y0+=y-m;else if(y+RH>H)tl.y0+=y+RH-H+m}
  tl.fit=false;tlRender(true)}
function tlFrameSel(){ // F: every selected clip with its keyframe rows, plus selected keys; nothing selected = Home
  const list=[...selSet];
  const keys=[...tlKsel].map(k=>{const [u,,ff]=k.split('~');return {L:kidL(u),f:+ff}}).filter(p=>p.L);
  if(!list.length&&!keys.length){tlFit();return}
  let f0=Infinity,f1=-Infinity;
  const ns=[...list,...keys.map(p=>p.L)].map(L=>L.track+1),rows=()=>[Math.min(...ns.map(vTop)),Math.max(...ns.map(n=>vTop(n)+vH(n)))];
  for(const L of list){f0=Math.min(f0,L.in);f1=Math.max(f1,L.out)}
  for(const p of keys){f0=Math.min(f0,p.f-1);f1=Math.max(f1,p.f+1)}
  tl.fit=false;tlFrame(f0,f1,rows);tlRender(true)}
// what lies at world y, found again after the rows changed height: a track and the share of its clip row, or px into its value rows
function rowGrab(wy){const n=vAt(wy);if(!n)return ()=>wy;const d=wy-vTop(n),k=d/RH,over=d-RH;return ()=>vTop(n)+(over<0?k*RH:RH+over)}
function tvZoomAt(cx,cy,k){const r=tracks.getBoundingClientRect(),x=cx-r.left,y=cy-r.top,f=px2f(x),at=rowGrab(px2wy(y));
  tl.z=zc(tl.z*k);tl.f0=f-x/ppf();rowSync();tl.y0=at()-y;tl.fit=false;tlRender(true)}
function tvPan(dx,dy){tl.f0-=dx/ppf();tl.y0-=dy;tl.fit=false;tlRender(true)}
const navEls=[tracks,names,ruler];
tlHost.addEventListener('wheel',e=>{
  if(e.shiftKey||e.altKey)return;e.preventDefault(); // wheel = zoom (Magnus)
  const unit=e.deltaMode===1?40:e.deltaMode===2?800:1,dx=e.deltaX*unit,dy=e.deltaY*unit;
  if(e.ctrlKey&&isPinch(e)){tvZoomAt(e.clientX,e.clientY,Math.exp(-dy*.01));return} // touchpad pinch
  if(e.ctrlKey){tvPan(-(dy||dx),0);return} // Ctrl+wheel = sideways in every panel (Magnus)
  const touch=e.deltaMode===0&&(dx!==0||!Number.isInteger(e.deltaY)||Math.abs(dy)<50);
  if(touch){tvPan(-dx,-dy);return}
  tvZoomAt(e.clientX,e.clientY,Math.pow(1.1,-dy/100))},{passive:false}); // same step as the canvas wheel
tlHost.addEventListener('mousedown',e=>{if(e.button===1)e.preventDefault()}); // no browser autoscroll on MMB
tlHost.addEventListener('pointerdown',e=>{
  const pan=e.button===1||(e.button===0&&spaceDown);if(!pan)return;
  e.preventDefault();e.stopPropagation();if(spaceDown)spaceUsed=true;
  const zoom=e.button===1&&e.ctrlKey,x0=e.clientX,y0=e.clientY;let lx=x0,ly=y0,lk=1;
  tlHost.setPointerCapture(e.pointerId);document.body.classList.add('tl-pan');
  const mvh=ev=>{if(zoom){const K=Math.exp(-(ev.clientY-y0)*.01);tvZoomAt(x0,y0,K/lk);lk=K}else{tvPan(ev.clientX-lx,ev.clientY-ly);lx=ev.clientX;ly=ev.clientY}};
  const up=()=>{tlHost.removeEventListener('pointermove',mvh);tlHost.removeEventListener('pointerup',up);document.body.classList.remove('tl-pan')};
  tlHost.addEventListener('pointermove',mvh);tlHost.addEventListener('pointerup',up)},true);
// Alt+wheel anywhere = step the playhead (Magnus; was Ctrl+wheel), the media browser too
function isPinch(e){return e.deltaMode===0&&(!Number.isInteger(e.deltaY)||Math.abs(e.deltaY)<50)}
let tlAcc=0;
addEventListener('wheel',e=>{
  if(!e.altKey||e.ctrlKey||e.metaKey||e.shiftKey)return;
  e.preventDefault();e.stopPropagation();play(false);
  const unit=e.deltaMode===1?33.3:e.deltaMode===2?800:1;tlAcc+=e.deltaY*unit;
  const n=Math.trunc(tlAcc/100);if(n){tlAcc-=n*100;setT(T+n)}},{capture:true,passive:false});
// solo must be obvious (Magnus): an accent frame round the timeline (and the viewer while solo shows there too)
// + a filled "Solo N" button
function tlSoloFrame(){const want=new Set();if(tlSolo){const a=tlHost.closest('.area');if(a)want.add(a);
    const v=tlSoloView&&document.getElementById('viewerHost');const va=v&&v.closest('.area');if(va)want.add(va)}
  for(const a of document.querySelectorAll('.solo-frame'))if(!want.has(a))a.classList.remove('solo-frame');for(const a of want)a.classList.add('solo-frame');
  const t=tlSoloBox.querySelector('.tl-solo-t'),txt=tlSolo?'Solo '+tlSolo.size:'Solo';if(t.textContent!==txt)t.textContent=txt}

// the frame number in the timecode cell (Magnus): a Blender number field. Drag sideways = scrub the playhead
// (Shift fine, Ctrl every 5th frame), click = type a frame, Enter keeps, Esc cancels.
{const fi=tcEl.querySelector('i');
  fi.addEventListener('pointerdown',e=>{if(e.button||fi.classList.contains('edit'))return;e.preventDefault();e.stopPropagation();play(false);
    const x0=e.clientX,v0=T;let moved=false;fi.setPointerCapture(e.pointerId);
    const mvh=ev=>{const dx=ev.clientX-x0;if(!moved&&Math.abs(dx)<3)return;moved=true;document.body.classList.add('tl-scrub');
      let v=v0+dx/(ev.shiftKey?16:4);if(ev.ctrlKey)v=Math.round(v/5)*5;setT(v)};
    const up=()=>{fi.removeEventListener('pointermove',mvh);fi.removeEventListener('pointerup',up);document.body.classList.remove('tl-scrub');
      if(moved)return;fi.classList.add('edit');fi.contentEditable='true';fi.focus();document.getSelection().selectAllChildren(fi)};
    fi.addEventListener('pointermove',mvh);fi.addEventListener('pointerup',up)});
  const done=ok=>{if(!fi.classList.contains('edit'))return;fi.classList.remove('edit');fi.contentEditable='false';
    const v=tlTimeIn(fi.textContent,T);if(ok&&v!=null)setT(v);fi.textContent=String(T)};
  fi.addEventListener('keydown',e=>{e.stopPropagation();if(e.key==='Enter'){e.preventDefault();done(true)}if(e.key==='Escape'){e.preventDefault();done(false)}});
  fi.addEventListener('blur',()=>done(true))}
// solo button: shows only while solo is on; a click ends it
tlSoloBox.querySelector('.tl-solov').addEventListener('click',tlSoloViewToggle);const soloB=tlSoloBox.querySelector('.tl-solo');soloB.addEventListener('click',()=>{tlSolo=null;if(tlSoloPrev){Object.assign(tl,tlSoloPrev);tlSoloPrev=null}dirty=true;tlRender(true)});
// clip mode button
// auto keying button
akB.addEventListener('click',()=>{autoKeyOn=!autoKeyOn;try{localStorage.setItem('create.proto.autokey',autoKeyOn?'1':'0')}catch(e){}tlRender(true)});
// Start / End / Length fields: drag sideways = scrub (Shift fine, Ctrl every 5), click = type. One undo step each.
// RULE (Magnus 2026-12-22, also for the render): frames start at 0 and End is the LAST frame included, so the comp is
// Start..End and Length = End - Start + 1 frames. A typed time in End is a position (1s at 25 fps = the last frame before 1 s = 24);
// a typed time in Length is a duration (1s = 25 frames, End moves to Start + 24).
for(const f of rangeEls){const k=f.dataset.k,b=f.querySelector('b'),uk=k==='rs'?'start':k==='re'?'end':'length';
  const setV=v=>{rangeOk();v=Math.round(v);if(k==='rs')comp.rs=Math.max(0,Math.min(comp.re,v));else if(k==='len')comp.re=comp.rs+Math.max(1,v)-1;else comp.re=Math.max(comp.rs,v);rangeOk();tlRender(true)};
  f.addEventListener('pointerdown',e=>{if(e.button||f.classList.contains('edit'))return;e.preventDefault();rangeOk();
    const from={rs:comp.rs,re:comp.re},x0=e.clientX,v0=rangeGet(k);let moved=false;f.setPointerCapture(e.pointerId);
    const mvh=ev=>{const dx=ev.clientX-x0;if(!moved&&Math.abs(dx)<3)return;moved=true;let v=v0+dx/(ev.shiftKey?16:4);if(ev.ctrlKey)v=Math.round(v/5)*5;setV(v)};
    const up=()=>{f.removeEventListener('pointermove',mvh);f.removeEventListener('pointerup',up);
      if(moved){pushUndo(comp,from,{rs:comp.rs,re:comp.re},uk);return}
      f.classList.add('edit');b.contentEditable='true';b.focus();document.getSelection().selectAllChildren(b)};
    f.addEventListener('pointermove',mvh);f.addEventListener('pointerup',up)});
  const done=ok=>{if(!f.classList.contains('edit'))return;f.classList.remove('edit');b.contentEditable='false';
    const from={rs:comp.rs,re:comp.re},raw=b.textContent,pv=tlTimeIn(raw,rangeGet(k)),v=pv==null?NaN:(k==='re'&&/[a-z:]/i.test(raw.replace(/f\s*$/i,''))?pv-1:pv);if(ok&&isFinite(v)){setV(v);pushUndo(comp,from,{rs:comp.rs,re:comp.re},uk)}b.textContent=String(rangeGet(k))};
  b.addEventListener('keydown',e=>{e.stopPropagation();if(e.key==='Enter'){e.preventDefault();done(true)}if(e.key==='Escape'){e.preventDefault();done(false)}});
  b.addEventListener('blur',()=>done(true))}

// play range handles on the ruler (Magnus): drag = move Start / End, Ctrl every 5th frame, one undo step
for(const g of tlHost.querySelectorAll('.tl-rg'))g.addEventListener('pointerdown',e=>{if(e.button)return;e.preventDefault();e.stopPropagation();rangeOk();
  const k=g.dataset.k,from={rs:comp.rs,re:comp.re},r=ruler.getBoundingClientRect();let moved=false;g.setPointerCapture(e.pointerId);document.body.classList.add('tl-rgd');
  const mvh=ev=>{moved=true;let f=Math.round(px2f(ev.clientX-r.left));if(ev.ctrlKey)f=Math.round(f/5)*5;
    if(k==='rs')comp.rs=Math.max(0,Math.min(comp.re,f));else comp.re=Math.max(comp.rs,f-1);rangeOk();tlRender(true)};
  const up=()=>{g.removeEventListener('pointermove',mvh);g.removeEventListener('pointerup',up);document.body.classList.remove('tl-rgd');
    if(moved&&(comp.rs!==from.rs||comp.re!==from.re))pushUndo(comp,from,{rs:comp.rs,re:comp.re},k==='rs'?'start':'end')};
  g.addEventListener('pointermove',mvh);g.addEventListener('pointerup',up)});



// the name column is as wide as Magnus drags it (long names): handle on its right edge, remembered
{const KEY='create.proto.tlNameW',h=el('div','tl-nw');tlHost.append(h);
 const setW=w=>{w=Math.round(clamp(w,120,tlHost.clientWidth?Math.max(160,tlHost.clientWidth*.6):1200));tlHost.style.setProperty('--tl-name-w',w+'px');return w};
 try{const v=+localStorage.getItem(KEY);if(v)setW(v)}catch(e){}
 h.addEventListener('pointerdown',e=>{if(e.button)return;e.preventDefault();e.stopPropagation();h.setPointerCapture(e.pointerId);h.classList.add('on');
   const x0=e.clientX,w0=tlNameW();let w=w0;
   const mvh=ev=>{w=setW(w0+ev.clientX-x0);tlRender(true)},up=()=>{h.classList.remove('on');h.removeEventListener('pointermove',mvh);h.removeEventListener('pointerup',up);try{localStorage.setItem(KEY,w)}catch(e){}};
   h.addEventListener('pointermove',mvh);h.addEventListener('pointerup',up)})}

// track names (Magnus): T1, T2 ... until you name them
const tlTrackName=tr=>(tlTrk[tr]&&tlTrk[tr].name)||'T'+(tr+1);
InlineName.kind('track',{picked:()=>{const was=[...selSet],on=sel,held=tlTrkPicked();return {keys:tlTrkOn().map(t=>'track:'+t),back:()=>{selList(was);tlTrkHold(held);if(was.includes(on))sel=on;panelBuild();tlRender(true)}}},
  show:tr=>tlReveal(+tr,null),orig:tr=>'T'+(+tr+1),empty:true,get:tr=>tlTrackName(+tr),set:(tr,v)=>{tlTrkSet([+tr],'name',v&&v!=='T'+(+tr+1)?v:undefined,'rename track')}});
addEventListener('keydown',e=>{if(e.key==='Escape'&&!e.defaultPrevented&&tlTrkPicked().length){tlTrkHold([]);tlRender(true)}});
const trackRename=tr=>InlineName.open('track',tr,{within:'.tl-names'});
let tlKeyTap={t:0,f:null};
// a clip's sound, drawn as a waveform (stand-in shape until real audio decoding)
// SOUND (Magnus 2026-12-22): a clip with sound shows a speaker before its name; clicking it turns the layer's sound off / on
// (L.soundOff), for every selected clip when it is one of them. Separate from M (M takes the whole layer out). The muted
// look (crossed speaker, faded wave) is the same wherever that layer's sound shows. Command: Mute sound (no key).
function tlSoundBtn(L){const b=el('button','tl-ico tl-snd'+(L.soundOff?' off':''));b.innerHTML=cmdIcon(L.soundOff?'layer.sound_off':'layer.sound');
  const tip=L.soundOff?'Audio off (click: on)':'Audio on (click: off)';b.dataset.tip=tip;b.setAttribute('aria-label',tip);
  b.addEventListener('pointerdown',e=>e.stopPropagation());b.addEventListener('dblclick',e=>e.stopPropagation());
  b.addEventListener('click',e=>{e.stopPropagation();tlSoundToggle(selSet.has(L)?null:[L])});return b}
function tlSoundToggle(only){const ls=(only||[...selSet]).filter(L=>(L.audio||L.audioOnly)&&!tlLocked(L));if(!ls.length){if(!only)toast('No audio on the selected clips');return}
  const to=!ls.every(L=>L.soundOff);pushMulti(ls.map(L=>({L,from:{soundOff:!!L.soundOff},to:{soundOff:to}})),to?'audio off':'audio on');for(const L of ls)L.soundOff=to;dirty=true;tlRender(true)}
function tlWave(L){const d=el('div','tl-wave'+(L.soundOff?' off':'')),c=el('canvas');
  // bars at a fixed screen spacing from the clip's start, only across the visible part (long clips stay crisp)
  const W=tracks.clientWidth,x0=fx2px(L.in),x1=fx2px(L.out),a=Math.max(0,-x0),b=Math.min(x1-x0,W-x0),wpx=Math.max(1,Math.ceil(b-a));
  const H=Math.max(8,Math.round(RH)),dpr=devicePixelRatio||1;c.width=Math.ceil(wpx*dpr);c.height=Math.ceil(H*dpr);
  c.style.cssText=`position:absolute;left:${a}px;width:${wpx}px;height:100%`;const x=c.getContext('2d');x.scale(dpr,dpr);
  let h0=0;for(const ch of L.uid)h0=(h0*31+ch.charCodeAt(0))>>>0;
  x.fillStyle=getComputedStyle(tlHost).getPropertyValue('--text-muted')||'grey';
  const step=3,amp=f=>{let h=(h0^Math.imul(f,2654435761))>>>0;h=(h*1664525+1013904223)>>>0;return (0.25+0.75*h/4294967296)*(0.6+0.4*Math.sin(f/9))};
  for(let px=Math.floor(a/step)*step;px<b;px+=step){const hh=Math.max(1,amp(px/step|0)*(H-4));x.fillRect(px-a,(H-hh)/2,1,hh)}
  d.append(c);return d}

// Ctrl+wheel = sideways in every panel but the media browser, where it is the thumbnail size (Magnus): panels without their own handling scroll the nearest wide box; never the browser's page zoom
addEventListener('wheel',e=>{if(!(e.ctrlKey||e.metaKey)||e.altKey||e.defaultPrevented||isPinch(e))return;e.preventDefault();
  for(const n of e.composedPath()){if(n instanceof Element&&n.scrollWidth>n.clientWidth+1&&/(auto|scroll)/.test(getComputedStyle(n).overflowX)){n.scrollLeft+=e.deltaY||e.deltaX;break}}},{passive:false});

// RULE (Magnus 2026-12-20, every panel): a right-click DURING an operation cancels it and never opens a menu.
// An operation that a right press can't reach by itself (a drag with the left button held) sets opCancel while it runs.
let opCancel=null,opCancelAt=0,opEatMenu=false;
const opBusy=e=>(e.buttons&5)||opCancel||(typeof mv!=='undefined'&&mv)||tlG||(typeof tlCarryIds!=='undefined'&&tlCarryIds)||document.body.classList.contains('dragging')||document.body.classList.contains('tl-drag');
const opRightPress=e=>{
  if(!opBusy(e))return;opEatMenu=true;opCancelAt=performance.now(); // the menu stays shut until the right button is released, however long it is held
  if(opCancel){const f=opCancel;opCancel=null;e.preventDefault();e.stopPropagation();f()}};
// pointerdown first: a modal op (G/R/S, timeline G, S on keys, carry) cancels itself on the right press before mousedown fires,
// so it must be seen as busy here, or its menu would open (the 'glitch'). Registered at load = before any op's own listener.
addEventListener('pointerdown',e=>{if(e.button===2)opRightPress(e)},true);
addEventListener('mousedown',e=>{if(e.button===2)opRightPress(e)},true);
addEventListener('pointermove',e=>{if(e.button===2&&(e.buttons&2))opRightPress(e)},true); // a right press while the left is held comes as a pointermove
const opRelease=e=>{if(e.button===2&&opEatMenu)setTimeout(()=>{opEatMenu=false},250)}; // Windows opens the menu on release
addEventListener('mouseup',opRelease,true);addEventListener('pointerup',opRelease,true);
addEventListener('pointermove',e=>{if(!(e.buttons&2))opRelease(e)},true); // the right button let go while the left is still held comes as a pointermove
addEventListener('contextmenu',e=>{if(opEatMenu||performance.now()-opCancelAt<800||(e.buttons&5)){e.preventDefault();e.stopImmediatePropagation()}},true);
// I over a value row in the timeline keys that value, the same as over the value in Properties (Magnus)
{const tlRowKey=e=>{const n=e.target.closest&&e.target.closest('.tl-name.sub[data-g]');if(!n)return null;const g=n.dataset.g;if(!g||g==='blend'||g.startsWith('grp:')||g.startsWith('exp:'))return null;
  const L=layers.find(x=>x.uid===n.dataset.uid);return L?()=>keyGroup(L,g,true):null};
  names.addEventListener('pointerover',e=>{const k=tlRowKey(e);if(k)hoverKey=k});
  names.addEventListener('pointerout',e=>{if(tlRowKey(e)&&!(e.relatedTarget&&e.relatedTarget.closest&&e.relatedTarget.closest('.tl-name.sub[data-g]')))hoverKey=null})}
