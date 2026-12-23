// ---------- timeline tools (as in Premiere). The order is the pie's, clockwise from the top; the icons are in gen_cmdicons.js ----------
const TL_TOOLS=[['select','Selection','V'],['track','Track select forward','A'],['ripple','Ripple edit','B'],['roll','Rolling edit','Shift+B'],['razor','Razor','C'],['slip','Slip','Y'],['slide','Slide','Shift+Y']]
  .map(([id,label,key])=>({id,label,key,icon:cmdIcon('tool.'+id)}));
let tlTool='select';
function setTlTool(id){if(txReady)txTool(false);tlTool=id;tracks.dataset.tool=id;tlToolBtn.show(TL_TOOLS.find(t=>t.id===id));tlHover();updToolBox()}
function tlPie(at,code){ToolPie.open({slots:TL_TOOLS.map(t=>[t]),cur:tlTool,pick:setTlTool,...at,code})}
const tlToolBtn=toolBtn(at=>tlPie(at));tlLead.append(tlToolBtn);

const tlFAt=cx=>Math.round(px2f(cx-tracks.getBoundingClientRect().left));
const tlSnapF=(f,ev,skip=[])=>{if(!ev.ctrlKey){tlSnapShow(null);return f}const b=tlBestSnap([f],[...tlEdgeTargets(skip),...tlKeyTargets(new Set())]);tlSnapShow(b&&b.at);return b?f+b.d:f};
const tlShift=(L,d)=>{L.in+=d;L.out+=d;if(L.keys)for(const g in L.keys)for(const k of L.keys[g])k.f+=d};
const barL=t=>{const b=t.closest&&t.closest('.tl-bar');return b?layers.find(x=>x.uid===b.dataset.uid):null};
// a drag that restores every touched layer from its snapshot each move, then applies the tool; one undo step on release
let tlToolOp=null; // the drag that runs: the clip held and every clip it may change
function tlToolDrag(e,touched,apply,label){
  const snaps=touched.map(L=>({L,from:clipState(L)})),x0=e.clientX;tl.fit=false;tracks.setPointerCapture(e.pointerId);document.body.classList.add('tl-drag');tlToolOp={L:barL(e.target)||touched[0],snaps};
  const mvh=ev=>{for(const o of snaps)applyState(o.L,o.from);apply(Math.round((ev.clientX-x0)/ppf()),ev);evalAll();dirty=true;tlRender(true)};
  const finish=ok=>{
    opCancel=null;tlToolOp=null;
    tracks.removeEventListener('pointermove',mvh);
    tracks.removeEventListener('pointerup',up);
    tracks.removeEventListener('pointercancel',cancel);
    document.body.classList.remove('tl-drag');
    tlSnapShow(null);
    if(ok)pushMulti(snaps.map(o=>({L:o.L,from:o.from,to:clipState(o.L)})),label);
    else for(const o of snaps)applyState(o.L,o.from);
    evalAll();dirty=true;tlRender(true)
  };
  const up=()=>finish(true),cancel=()=>finish(false);
  opCancel=cancel;
  tracks.addEventListener('pointermove',mvh);
  tracks.addEventListener('pointercancel',cancel);
  tracks.addEventListener('pointerup',up)}
const nearEdge=(L,cx)=>{const f=px2f(cx-tracks.getBoundingClientRect().left);return f-L.in<L.out-f?'in':'out'};
// returns true when the tool used the press
function tlToolDown(e){const L=barL(e.target),f=tlFAt(e.clientX);
  if(tlTool==='razor'){const at=tlSnapF(f,e);const list=e.shiftKey?layers.filter(o=>!tlLocked(o)&&o.in<at&&at<o.out):(L&&L.in<at&&at<L.out?[L]:[]);
    if(list.length)splitLayersAt(list,at,false);return true}
  if(tlTool==='track'){const tr=L?L.track:Math.round(vAt(cy2wy(e.clientY))-1);
    const got=layers.filter(o=>!tlLocked(o)&&o.out>f&&(e.shiftKey||o.track===tr));selList(got,e.ctrlKey||e.metaKey);tlKsel.clear();tlRender(true);
    if(!got.length)return true;const x0=e.clientX,y0=e.clientY;
    const mv0=ev=>{if(Math.hypot(ev.clientX-x0,ev.clientY-y0)<4)return;off();tlGrab({p0:[x0,y0],drag:true});tlG&&tlG.move(ev)},off=()=>{tracks.removeEventListener('pointermove',mv0);tracks.removeEventListener('pointerup',off)};
    tracks.setPointerCapture(e.pointerId);tracks.addEventListener('pointermove',mv0);tracks.addEventListener('pointerup',off);return true}
  if(!L)return tlTool!=='select'; // the edit tools only work on clips
  if(!isSel(L))selOnly(L);
  const on=layers.filter(o=>o!==L&&o.track===L.track);
  if(tlTool==='ripple'){const edge=nearEdge(L,e.clientX),i0=L.in,o0=L.out,later=on.filter(o=>o.in>=o0);
    tlToolDrag(e,[L,...later],(d,ev)=>{if(edge==='out'){const n=Math.max(i0+1,tlSnapF(o0+d,ev,[L,...later])),dd=n-o0;L.out=n;for(const o of later)tlShift(o,dd)}
      else{const n=Math.min(o0-1,tlSnapF(i0+d,ev,[L])),dd=n-i0;trimStart(L,n);tlShift(L,-dd);for(const o of later)tlShift(o,-dd)}},'ripple edit');return true}
  if(tlTool==='roll'){const edge=nearEdge(L,e.clientX),A=edge==='out'?L:on.find(o=>o.out===L.in),B=edge==='out'?on.find(o=>o.in===L.out):L;
    if(!A||!B){tlTrim(e,L,edge);return true} // no neighbour on that side: a plain trim
    const e0=A.out;tlToolDrag(e,[A,B],(d,ev)=>{const n=Math.min(B.out-1,Math.max(A.in+1,tlSnapF(e0+d,ev,[A,B])));A.out=n;trimStart(B,n)},'rolling edit');return true}
  if(tlTool==='slide'){const A=on.find(o=>o.out===L.in),B=on.find(o=>o.in===L.out),i0=L.in,o0=L.out;
    const lo=A?A.in+1-i0:Math.max(0,...on.filter(o=>o.out<=i0).map(o=>o.out))-i0,hi=B?B.out-1-o0:Math.min(Infinity,...on.filter(o=>o.in>=o0).map(o=>o.in))-o0;
    tlToolDrag(e,[L,A,B].filter(Boolean),(d,ev)=>{d=Math.max(lo,Math.min(hi,tlSnapF(i0+d,ev,[L,A,B].filter(Boolean))-i0));tlShift(L,d);if(A)A.out=L.in;if(B)trimStart(B,L.out)},'slide');return true}
  // Slip: the clip stays where it is, another part of its source shows. Its markers sit on the picture, so they follow
  if(tlTool==='slip'){const fps=comp.fps,ls=layers.filter(o=>isSel(o)&&!tlLocked(o)&&tlSrcLen(o)!=null);if(!ls.length)return true; // a still, a solid, text: nothing to slip
    const each=ls.map(o=>{const s0=o.sourceStart??0;return {o,s0,marks:mkList(o),lo:Math.min(0,s0),hi:Math.max(s0,tlSrcLen(o)-(o.out-o.in)/fps)}}); // every selected clip, each as far as its source goes
    tlToolDrag(e,ls,d=>{for(const {o,s0,marks,lo,hi} of each){o.sourceStart=clamp(s0-d/fps,lo,hi);const by=Math.round((s0-o.sourceStart)*fps);o.markers=marks.map(m=>({...m,f:m.f+by}))}},'slip');return true}
  return false}
// ---------- a clip's own source time ----------
// how long the source is in seconds; Infinity = unknown, null = it has no time of its own (stills, solids, text ...)
function tlSrcLen(L){if(ncIs(L)){const c=ncOf(L),F=c&&ncFields(c);return F?(ncEnd(F)-(F.rs||0)+1)/F.fps:null}
  if(L.video)return isFinite(L.video.duration)?L.video.duration:Infinity;
  if(L.audioOnly){const m=L.mid&&window.CreateMedia?CreateMedia.item(L.mid):null;return m&&m.dur||Infinity}return null}
// the clip's first frame in its source, in comp frames; a still counts from its own start
function tlSrcIn(L){if(tlSrcLen(L)==null)return 0;const F=ncIs(L)&&ncFields(ncOf(L));return ((L.sourceStart??0)+(F?(F.rs||0)/F.fps:0))*comp.fps}
// With an edit tool a clip shows a ruler with its SOURCE time instead of its name (Magnus 2026-12-23): the clip under the pointer,
// and while dragging every clip whose source changes. Same ticks as the timeline's ruler (tlTicks)
const TL_CLIP_TOOLS=new Set(['razor','ripple','roll','slip','slide']);
function tlRulerOn(L){if(!TL_CLIP_TOOLS.has(tlTool))return false;if(!tlToolOp)return L.uid===tlOver;if(L===tlToolOp.L)return true;
  const o=tlToolOp.snaps.find(o=>o.L===L);return !!o&&(o.from.sourceStart!==(L.sourceStart??0)||o.from.out-o.from.in!==L.out-L.in)}
function tlClipRuler(bar,L){const on=tlRulerOn(L),old=bar.querySelector('.tl-cr');if(on===!!old)return;bar.classList.toggle('ruled',on);if(!on){old.remove();return}
  const x0=fx2px(L.in),a=Math.max(0,-x0),w=Math.min((L.out-L.in)*ppf(),tlW()-x0)-a,h=RH-6,d=devicePixelRatio||1;if(w<1)return;
  const c=el('canvas','tl-cr');c.width=Math.ceil(w*d);c.height=Math.ceil(h*d);c.style.left=a+'px';c.style.width=w+'px';
  const x=c.getContext('2d');x.scale(d,d);tlTicks(x,w,h,tlSrcIn(L)+a/ppf(),col.text,(h-10)/2);bar.append(c)}
// ---------- what the pointer is over: the clip, and the edge a press would take (it lights up, the pointer never changes) ----------
let tlOver=null,tlHot=null;
const tlHotOn=(L,end)=>!!tlHot&&tlHot.uid===L.uid&&tlHot.end===end;
function tlHover(e){const at=e?e.target:document.elementFromPoint(lastPtr[0],lastPtr[1]),cx=e?e.clientX:lastPtr[0],b=at&&at.closest&&at.closest('.tl-tracks .tl-bar'),L=b?barL(b):null,ok=L&&!tlLocked(L);
  tlCutHide();if(tlTool==='razor'&&at&&at.closest&&at.closest('.tl-tracks'))tlCutShow(e||{clientX:cx,target:at},ok?L:null);
  const over=ok?L.uid:null,hot=ok&&(tlTool==='ripple'||tlTool==='roll')?{uid:over,end:nearEdge(L,cx)}:null;
  if(over===tlOver&&(hot&&hot.end)===(tlHot&&tlHot.end)&&(e||!over))return;tlOver=over;tlHot=hot;
  for(const bar of tracks.querySelectorAll('.tl-bar')){const o=barL(bar);if(!o)continue;tlClipRuler(bar,o);for(const [c,end] of [['l','in'],['r','out']])bar.querySelector('.tl-trim.'+c).classList.toggle('hot',tlHotOn(o,end))}}
// Razor: a cut line shows where the click will cut (Shift = through every track)
const tlCut=el('div','tl-cut');document.body.append(tlCut);
function tlCutHide(){tlCut.style.display='none'}
function tlCutShow(e,L){if(!L&&!e.shiftKey)return;
  const f=tlSnapF(tlFAt(e.clientX),e),tr=tracks.getBoundingClientRect(),r=e.shiftKey?tr:e.target.closest('.tl-bar').getBoundingClientRect();if(!e.shiftKey&&!(L.in<f&&f<L.out))return;
  tlCut.style.display='block';tlCut.style.left=(tr.left+fx2px(f))+'px';tlCut.style.top=r.top+'px';tlCut.style.height=r.height+'px'}
tracks.addEventListener('pointermove',e=>{if(e.buttons)tlCutHide();else tlHover(e)});
tracks.addEventListener('pointerleave',()=>{if(document.body.classList.contains('tl-drag'))return;tlSnapShow(null);tlHover({target:null})});
COMMANDS.push(...TL_TOOLS.map(t=>({id:'tool.'+t.id,name:'Tool: '+t.label,kbd:t.key,aliases:['tool','timeline',t.id,t.label.toLowerCase(),...(t.id==='razor'?['cut','blade','split']:[])],checked:()=>tlTool===t.id,run:t.id==='select'?toolSelect:()=>setTlTool(t.id)})));
// V, everywhere: back to Selection in the timeline and the viewer
function toolSelect(){setTlTool('select');ViewTools.set('select')}
setTlTool('select');
