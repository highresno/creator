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
// a drag with an edit tool or on a clip's end: each move works out what the clips become, shows it (tlBecomes) and puts them back;
// they change on release, as one undo step
var tlToolOp=null; // the drag that runs: the clip held, every clip it may change, and what each becomes
function tlToolDrag(e,touched,apply,label,L=barL(e.target)||touched[0]){
  const snaps=touched.map(L=>({L,from:clipState(L)})),x0=e.clientX;let to=null;
  tl.fit=false;tracks.setPointerCapture(e.pointerId);document.body.classList.add('tl-drag');tlToolOp={L,snaps,plan:[]};
  const put=list=>list.forEach((s,i)=>applyState(snaps[i].L,s)),was=snaps.map(o=>o.from);
  const mvh=ev=>{apply(Math.round((ev.clientX-x0)/ppf()),ev);to=snaps.map(o=>clipState(o.L));
    tlToolOp.plan=snaps.map(({L,from},i)=>({L,from,to:to[i],in:L.in,out:L.out,t:L.track,cut:from.sourceStart!==to[i].sourceStart||L.out-L.in!==from.out-from.in,moved:L.in!==from.in||L.out!==from.out})).filter(p=>p.cut||p.moved);
    put(was);tlBecomes();tlRender(true)};
  const finish=ok=>{
    opCancel=null;tlToolOp=null;
    tracks.removeEventListener('pointermove',mvh);
    tracks.removeEventListener('pointerup',up);
    tracks.removeEventListener('pointercancel',cancel);
    document.body.classList.remove('tl-drag');
    tlSnapShow(null);tlBecomes();
    if(ok&&to){put(to);pushMulti(snaps.map((o,i)=>({L:o.L,from:o.from,to:to[i]})),label)}
    evalAll();vidSync();panelBuild();dirty=true;tlRender(true)
  };
  const up=()=>finish(true),cancel=()=>finish(false);
  opCancel=cancel;
  tracks.addEventListener('pointermove',mvh);
  tracks.addEventListener('pointercancel',cancel);
  tracks.addEventListener('pointerup',up)}
// How a clip is drawn while an end of it is dragged (Magnus 2026-12-23): the part that goes away or is added is dark, and one
// dashed line stands where the clip ended or started. The clip itself shows what it had before and keeps. Ripple: what comes
// after is drawn where it will be. Slide: the clip is drawn where it will be, with a line at each of its old ends.
const tlLost=[],tlWas=[];
function tlBecomes(){const op=tlToolOp,dark=[],lines=new Map(),line=(t,f)=>lines.set(t+'|'+f,{in:f,out:f+1/ppf(),t}),moved=[];
  for(const p of op?op.plan:[]){const by=tlTool==='ripple'||tlTool==='slide'&&!p.cut?p.in-p.from.in:0,a0=p.from.in+by,b0=p.from.out+by; // by = the whole clip moves
    const a=Math.max(a0,p.in),b=Math.max(a,Math.min(b0,p.out));p.show=tlShowState(p,a,b);
    if(by)moved.push({in:a,out:b,t:p.t});
    dark.push({in:Math.min(a0,p.in),out:a,t:p.t},{in:b,out:Math.max(b0,p.out),t:p.t});
    if(p.cut){if(p.out!==p.from.out)line(p.t,p.from.out);if(!by&&p.in!==p.from.in)line(p.t,p.from.in)}
    else if(tlTool==='slide'){line(p.t,p.from.in);line(p.t,p.from.out)}}
  tlBoxes(tlLost,'tl-lost',tlSpans(dark,moved));
  tlBoxes(tlWas,'tl-was',[...lines.values()])}
// what is left of list where nothing in cover lies, with parts that meet or overlap on a track made one
function tlSpans(list,cover){const out=[];
  for(const s of [...list].sort((x,y)=>x.t-y.t||x.in-y.in)){let parts=[s];
    for(const c of cover)if(c.t===s.t)parts=parts.flatMap(p=>[{...p,out:Math.min(p.out,c.in)},{...p,in:Math.max(p.in,c.out)}]);
    for(const p of parts.filter(p=>p.out>p.in)){const l=out[out.length-1];if(l&&l.t===p.t&&p.in<=l.out&&p.in>=l.in)l.out=Math.max(l.out,p.out);else out.push({...p})}}
  return out}
// the clip as it is drawn: what it becomes, cut to a..b
function tlShowState(p,a,b){const {kj,...to}=p.to,L={...p.L,...to};if(a!==p.in)trimStart(L,a,to);
  return {in:a,out:b,sourceStart:L.sourceStart,markers:L.markers,keys:kj?JSON.parse(kj):null}}
// draws the timeline with the clips as they are shown in the drag; the layers themselves do not change before the release
function tlAsShown(draw){const plan=tlToolOp?tlToolOp.plan:[],real=plan.map(({L})=>({in:L.in,out:L.out,sourceStart:L.sourceStart,markers:L.markers,keys:L.keys}));
  for(const p of plan)Object.assign(p.L,p.show);
  try{return draw()}finally{plan.forEach((p,i)=>Object.assign(p.L,real[i]))}}
const nearEdge=(L,cx)=>{const f=px2f(cx-tracks.getBoundingClientRect().left);return f-L.in<L.out-f?'in':'out'};
// returns true when the tool used the press
function tlToolDown(e){const L=barL(e.target),f=tlFAt(e.clientX);
  if(tlTool==='razor'){const at=tlSnapF(f,e);const list=e.shiftKey?layers.filter(o=>!tlLocked(o)&&o.in<at&&at<o.out):L?fwAll(L).filter(o=>o.in<at&&at<o.out):[];
    if(list.length)splitLayersAt(list,at,false);return true}
  if(tlTool==='track'){const tr=L?L.track:Math.round(vAt(cy2wy(e.clientY))-1);
    const got=layers.filter(o=>!tlLocked(o)&&o.out>f&&(e.shiftKey||o.track===tr));selList(got,e.ctrlKey||e.metaKey);tlKsel.clear();tlRender(true);
    if(!got.length)return true;const x0=e.clientX,y0=e.clientY;
    const mv0=ev=>{if(Math.hypot(ev.clientX-x0,ev.clientY-y0)<4)return;off();tlGrab({p0:[x0,y0],drag:true});tlG&&tlG.move(ev)},off=()=>{tracks.removeEventListener('pointermove',mv0);tracks.removeEventListener('pointerup',off)};
    tracks.setPointerCapture(e.pointerId);tracks.addEventListener('pointermove',mv0);tracks.addEventListener('pointerup',off);return true}
  if(!L)return tlTool!=='select'; // the edit tools only work on clips
  if(!isSel(L))selOnly(L);
  const ls=fwAll(L),byTrack=[...new Set(ls.map(o=>o.track))].map(t=>layers.filter(o=>o.track===t).sort((a,b)=>a.in-b.in)); // every selected clip, and the clips on their tracks
  if(tlTool==='ripple'){const edge=nearEdge(L,e.clientX),f=edge==='out'?L.out:L.in,rows=byTrack.map(row=>row.slice(row.findIndex(o=>ls.includes(o)))),own=rows.flat(),len=new Map(ls.map(o=>[o,o.out-o.in]));
    tlToolDrag(e,own,(d,ev)=>{d=tlSnapF(f+d,ev,own)-f;
      for(const row of rows){let by=0;for(const o of row){tlShift(o,by);if(!ls.includes(o))continue; // what comes after closes up or makes room
        if(edge==='out'){const n=Math.max(1-len.get(o),d);o.out+=n;by+=n}else{const n=Math.min(len.get(o)-1,d);trimStart(o,o.in+n);tlShift(o,-n);by-=n}}}},'ripple edit',L);return true}
  if(tlTool==='roll'){const edge=nearEdge(L,e.clientX),cuts=new Map(); // no neighbour on that side: a plain trim
    for(const o of ls){const on=layers.filter(x=>x!==o&&x.track===o.track),A=edge==='out'?o:on.find(x=>x.out===o.in),B=edge==='out'?on.find(x=>x.in===o.out):o;cuts.set((A?.uid||'')+'|'+(B?.uid||''),{A,B})}
    tlEndsDrag(e,L,[...cuts.values()],'rolling edit');return true}
  if(tlTool==='slide'){const runs=[],f=L.in; // selected clips that touch move as one piece
    for(const row of byTrack)for(const o of row){if(!ls.includes(o))continue;const r=runs[runs.length-1];if(r&&r[0].track===o.track&&r[r.length-1].out===o.in)r.push(o);else runs.push([o])}
    const ps=runs.map(r=>{const on=layers.filter(o=>!r.includes(o)&&o.track===r[0].track),a=r[0].in,b=r[r.length-1].out;return {r,a,b,A:on.find(o=>o.out===a),B:on.find(o=>o.in===b),before:on.filter(o=>o.out<=a),after:on.filter(o=>o.in>=b)}}),own=[...new Set(ps.flatMap(p=>[...p.r,p.A,p.B]).filter(Boolean))];
    tlToolDrag(e,own,(d,ev)=>{d=tlSnapF(f+d,ev,own)-f;for(const p of [...ps].sort((x,y)=>(y.a-x.a)*(d>0?1:-1))){ // the one in front first, so it makes room
        const lo=p.A?p.A.in+1-p.a:Math.max(0,...p.before.map(o=>o.out))-p.a,hi=p.B?p.B.out-1-p.b:Math.min(Infinity,...p.after.map(o=>o.in))-p.b,n=clamp(d,Math.min(0,lo),Math.max(0,hi));
        for(const o of p.r)tlShift(o,n);if(p.A)p.A.out=p.a+n;if(p.B)trimStart(p.B,p.b+n)}},'slide',L);return true}
  // Slip: the clip stays where it is, another part of its source shows. Its markers sit on the picture, so they follow
  if(tlTool==='slip'){const fps=comp.fps,own=ls.filter(o=>tlSrcLen(o)!=null);if(!own.length)return true; // a still, a solid, text: nothing to slip
    const each=own.map(o=>{const s0=o.sourceStart??0;return {o,s0,marks:mkList(o),lo:Math.min(0,s0),hi:Math.max(s0,tlSrcLen(o)-(o.out-o.in)/fps)}}); // every selected clip, each as far as its source goes
    tlToolDrag(e,own,d=>{for(const {o,s0,marks,lo,hi} of each){o.sourceStart=clamp(s0-d/fps,lo,hi);const by=Math.round((s0-o.sourceStart)*fps);o.markers=marks.map(m=>({...m,f:m.f+by}))}},'slip',L);return true}
  return false}
// ---------- a clip's own source time ----------
// how long the source is in seconds; Infinity = unknown, null = it has no time of its own (stills, solids, text ...)
function tlSrcLen(L){if(ncIs(L)){const c=ncOf(L),F=c&&ncFields(c);return F?(ncEnd(F)-(F.rs||0)+1)/F.fps:null}
  if(L.video)return isFinite(L.video.duration)?L.video.duration:Infinity;
  if(L.audioOnly){const m=L.mid&&window.CreateMedia?CreateMedia.item(L.mid):null;return m&&m.dur||Infinity}return null}
// the clip's first frame in its source, in comp frames; a still counts from its own start
function tlSrcIn(L){if(tlSrcLen(L)==null)return 0;const F=ncIs(L)&&ncFields(ncOf(L));return ((L.sourceStart??0)+(F?(F.rs||0)/F.fps:0))*comp.fps}
// With an edit tool a clip shows a ruler with its SOURCE time instead of its name (Magnus 2026-12-23): the clip under the pointer,
// and while dragging every clip that is cut. Same ticks as the timeline's ruler (tlTicks)
const TL_CLIP_TOOLS=new Set(['razor','ripple','roll','slip','slide']);
function tlRulerCanvas(f0,f1,src){const x0=fx2px(f0),a=Math.max(0,-x0),w=Math.min((f1-f0)*ppf(),tlW()-x0)-a,h=RH-6,d=devicePixelRatio||1;if(w<1)return null;
  const c=el('canvas','tl-cr');c.width=Math.ceil(w*d);c.height=Math.ceil(h*d);c.style.left=a+'px';c.style.width=w+'px';
  const x=c.getContext('2d');x.scale(d,d);tlTicks(x,w,h,src+a/ppf(),col.text,(h-10)/2);return c}
function tlClipRuler(bar,L){const on=TL_CLIP_TOOLS.has(tlTool)&&(tlToolOp?tlToolOp.plan.some(p=>p.cut&&p.L===L):L.uid===tlOver),old=bar.querySelector('.tl-cr');
  if(on===!!old)return;bar.classList.toggle('ruled',on);if(!on){old.remove();return}const c=tlRulerCanvas(L.in,L.out,tlSrcIn(L));if(c)bar.append(c)}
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
