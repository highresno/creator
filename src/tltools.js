// ---------- Q = the TOOL LIST of the panel under the pointer (Magnus 2026-12-20: "like my Q in Imagine",
// photocraft crates/ui-egui/src/tools/hr_tool_list.rs). A popover centred on the panel: a search field on top
// (focused), the panel's tools in their groups (section heading, a line between groups), each row = icon, name,
// key. Click a tool, or type to find it and pick with the arrows + Enter. Hold Q, point at a tool and let go =
// pick; a quick tap leaves it open. Esc, Q again or a click outside closes it. One generic toolList() so the
// viewer can get its own tools later.
let tlistEl=null,ptrXY=[innerWidth/2,innerHeight/2];
addEventListener('pointermove',e=>{ptrXY=[e.clientX,e.clientY]},true);
const TAP_MS=250;
function toolList(host,sections,current,onPick,holdCode,at){if(tlistEl){closeToolList();return}closeMenu&&closeMenu();
  const t0=performance.now();let held=true,sel=-1,hover=-1;
  const box=el('div','tlist c-menu');box.setAttribute('role','dialog');box.setAttribute('aria-label','Tool list');
  const q=el('input','field tlist-q');q.setAttribute('aria-label','Find a tool');q.spellcheck=false;box.append(q);
  const cols=el('div','tlist-cols');box.append(cols);
  const rows=[];
  for(const sec of sections){const col=el('div','tlist-col');const h=el('div','tlist-head');h.textContent=sec.head;col.append(h);
    sec.groups.forEach((g,gi)=>{if(gi)col.append(el('div','tlist-line'));
      for(const it of g){const b=el('button','tlist-row'+(it.id===current?' on':''));b.setAttribute('role','menuitemradio');b.setAttribute('aria-checked',String(it.id===current));
        b.innerHTML=it.icon+'<span></span>'+(it.kbd?'<kbd class="c-key"></kbd>':'');b.querySelector('span').textContent=it.label;if(it.kbd)b.querySelector('kbd').textContent=it.kbd;
        const n=rows.length;rows.push({it,b});b.addEventListener('pointerenter',()=>{hover=n});b.addEventListener('pointerleave',()=>{if(hover===n)hover=-1});
        b.addEventListener('click',ev=>{ev.stopPropagation();pick(n)});col.append(b)}});
    cols.append(col)}
  const hits=()=>{const v=q.value.trim().toLowerCase();return rows.map(r=>!v||r.it.label.toLowerCase().includes(v)||(r.it.kbd||'').toLowerCase()===v)};
  const paint=()=>{const h=hits();rows.forEach((r,i)=>{r.b.classList.toggle('miss',!h[i]);r.b.classList.toggle('sel',i===sel)})};
  q.addEventListener('input',()=>{const h=hits();sel=q.value.trim()?h.indexOf(true):-1;paint()});
  const step=(dx,dy)=>{const h=hits(),from=sel>=0?sel:Math.max(0,rows.findIndex(r=>r.it.id===current));const me=rows[from].b.getBoundingClientRect();
    let best=-1,bc=Infinity;rows.forEach((r,i)=>{if(i===from||!h[i])return;const c=r.b.getBoundingClientRect(),x=c.left+c.width/2-(me.left+me.width/2),y=c.top+c.height/2-(me.top+me.height/2);
      const ahead=dx?x*dx>20:y*dy>4,cost=dx?Math.abs(x)+Math.abs(y)*3:Math.abs(y)+Math.abs(x)*3;if(ahead&&cost<bc){bc=cost;best=i}});sel=best>=0?best:from;paint()};
  const pick=n=>{const r=rows[n];closeToolList();if(r)onPick(r.it)};
  const kd=e=>{if(e.code===holdCode&&!e.ctrlKey&&!e.altKey&&!(q.value&&!held)){e.preventDefault();e.stopPropagation();if(!e.repeat&&!held)closeToolList();return}
    if(e.key==='Escape'){e.preventDefault();e.stopPropagation();closeToolList();return}
    const a={ArrowLeft:[-1,0],ArrowRight:[1,0],ArrowUp:[0,-1],ArrowDown:[0,1]}[e.key];if(a){e.preventDefault();e.stopPropagation();step(...a);return}
    if(e.key==='Enter'){e.preventDefault();e.stopPropagation();const h=hits();pick(sel>=0&&h[sel]?sel:h.indexOf(true));return}
    e.stopPropagation()}; // everything else types into the field
  const ku=e=>{if(e.code!==holdCode||!held)return;held=false;e.preventDefault();e.stopPropagation();if(performance.now()-t0>=TAP_MS&&hover>=0)pick(hover)};
  const pd=e=>{if(box.contains(e.target))return;e.preventDefault();e.stopPropagation();closeToolList()};
  addEventListener('keydown',kd,true);addEventListener('keyup',ku,true);addEventListener('pointerdown',pd,true);
  box._off=()=>{removeEventListener('keydown',kd,true);removeEventListener('keyup',ku,true);removeEventListener('pointerdown',pd,true)};
  document.body.append(box);tlistEl=box;paint();
  // Magnus: from the button it hangs right under it; from Q it opens at the cursor; kept on screen
  const hr=host.getBoundingClientRect(),r=box.getBoundingClientRect(),pad=8,ar=at&&at.el&&at.el.getBoundingClientRect();
  let x=hr.left+hr.width/2-r.width/2,y=hr.top+hr.height/2-r.height/2;
  if(ar){x=ar.left;y=ar.bottom+4}else if(at&&at.x!=null){x=at.x-r.width/2;y=at.y-r.height/2}
  box.style.left=Math.max(pad,Math.min(innerWidth-r.width-pad,x))+'px';box.style.top=Math.max(pad,Math.min(innerHeight-r.height-pad,y))+'px';
  q.focus({preventScroll:true})}
function closeToolList(){if(!tlistEl)return;tlistEl._off();tlistEl.remove();tlistEl=null}

// ---------- timeline tools (Premiere): Selection, Razor, Ripple edit, Rolling edit, Slide, Track select forward
const TL_TOOLS=[
  {id:'select',label:'Selection',icon:'<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M5.10772 14.3857L5.58594 7.91256C5.61875 7.46854 5.64642 7.05187 5.67232 6.66186C5.85017 3.98379 5.94481 2.55876 7.04807 2.10979C8.15132 1.66082 9.2022 2.61969 11.1771 4.42168C11.4647 4.68413 11.772 4.96446 12.1018 5.26093L16.9102 9.58273C18.2626 10.7983 18.9389 11.4062 18.9934 11.9885C19.0309 12.3882 18.9067 12.7862 18.6489 13.0924C18.2733 13.5385 17.3734 13.6473 15.5737 13.8647C14.8156 13.9563 14.4365 14.0021 14.2073 14.2038C14.0479 14.344 13.9376 14.5321 13.8925 14.7404C13.8277 15.0399 13.9707 15.3964 14.2567 16.1095L15.7394 19.8058C15.9107 20.2328 15.9963 20.4464 15.995 20.6429C15.9932 20.9078 15.8865 21.1609 15.6986 21.3462C15.5591 21.4837 15.3471 21.57 14.9232 21.7425C14.4993 21.915 14.2873 22.0013 14.0921 22C13.8292 21.9982 13.5778 21.8907 13.3939 21.7015C13.2574 21.561 13.1717 21.3475 13.0004 20.9204L11.5177 17.2241C11.2317 16.5111 11.0887 16.1545 10.8355 15.9844C10.6595 15.8662 10.4503 15.8081 10.239 15.8187C9.935 15.834 9.63074 16.0663 9.02224 16.5308C7.57763 17.6337 6.85532 18.1851 6.27746 18.1269C5.88085 18.0871 5.51701 17.8877 5.26831 17.574C4.90595 17.1169 4.9732 16.2065 5.10772 14.3857Z"/></svg>'},
  {id:'razor',label:'Razor',icon:'<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M21 6C21 7.65685 19.6569 9 18 9C16.3431 9 15 7.65685 15 6C15 4.34315 16.3431 3 18 3C19.6569 3 21 4.34315 21 6Z"/><path d="M21 18C21 19.6569 19.6569 21 18 21C16.3431 21 15 19.6569 15 18C15 16.3431 16.3431 15 18 15C19.6569 15 21 16.3431 21 18Z"/><path d="M15 8L3 19"/><path d="M15.0003 16L11 12"/><path d="M3 5.00011L8.5 10"/></svg>'},
  {id:'ripple',label:'Ripple edit',icon:'<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M12 2C6.47716 2 2 6.47715 2 12C2 17.5228 6.47715 22 12 22C17.5228 22 22 17.5228 22 12C22 6.47715 17.5228 2 12 2Z"/><path d="M6.5 13.5C6.5 15.1569 7.84315 16.5 9.5 16.5C10.5435 16.5 11.4625 15.9672 12 15.1589C12.5375 15.9672 13.4565 16.5 14.5 16.5C16.1569 16.5 17.5 15.1569 17.5 13.5C17.5 11.9523 16.328 10.6784 14.8232 10.5172C14.9376 10.1996 15 9.85707 15 9.5C15 7.84314 13.6569 6.5 12 6.5C10.3431 6.5 9 7.84314 9 9.5C9 9.85707 9.06238 10.1996 9.17684 10.5172C7.67196 10.6784 6.5 11.9523 6.5 13.5Z"/></svg>'},
  {id:'roll',label:'Rolling edit',icon:'<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M5 9C4.39316 9.58984 2 11.1597 2 12C2 12.8403 4.39316 14.4102 5 15"/><path d="M19 9C19.6068 9.58984 22 11.1597 22 12C22 12.8403 19.6068 14.4102 19 15"/><path d="M2.42285 11.9795H21.868"/></svg>'},
  {id:'slide',label:'Slide',icon:'<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M2.99982 12.0002H10.9998"/><path d="M13.9998 5.00015L20.9998 5.00015"/><path d="M11.9998 19.0002L20.9998 19.0002"/><path d="M2.99982 5.00015H9.99982M9.99982 5.00015V3.00015M9.99982 5.00015V7.00015"/><path d="M2.99982 19.0002H7.99982M7.99982 19.0002V17.0002M7.99982 19.0002V21.0002"/><path d="M14.9998 12.0002L20.9998 12.0002M14.9998 12.0002V10.0002M14.9998 12.0002V14.0002"/></svg>'},
  {id:'track',label:'Track select forward',icon:'<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M12.5 18C12.5 18 18.5 13.5811 18.5 12C18.5 10.4188 12.5 6 12.5 6"/><path d="M5.50005 18C5.50005 18 11.5 13.5811 11.5 12C11.5 10.4188 5.5 6 5.5 6"/></svg>'}];
let tlTool='select';
function setTlTool(id){if(txReady)txTool(false);tlTool=id;tracks.dataset.tool=id;const t=TL_TOOLS.find(x=>x.id===id);tlToolBtn.innerHTML=t.icon;tlToolBtn.dataset.tip='Tool: '+t.label+' (Q)';tlToolBtn.setAttribute('aria-label','Tool: '+t.label);tlCutHide()}
const TL_TOOL_SECTIONS=[{head:'Select',groups:[['select','track']]},{head:'Edit',groups:[['razor'],['ripple','roll','slide']]}];
function tlPie(at){toolList(tlHost,TL_TOOL_SECTIONS.map(s=>({head:s.head,groups:s.groups.map(g=>g.map(id=>TL_TOOLS.find(t=>t.id===id)))})),tlTool,t=>setTlTool(t.id),at&&at.el?null:'KeyQ',at||(tlPtr?{x:tlPtr[0],y:tlPtr[1]}:null))}
const tlToolBtn=el('button','tl-pb tl-toolbtn');tlSearch.append(tlToolBtn); // right of the search field (Magnus)
tlToolBtn.addEventListener('click',e=>{e.stopPropagation();tlPie({el:tlToolBtn})});

const tlFAt=cx=>Math.round(px2f(cx-tracks.getBoundingClientRect().left));
const tlSnapF=(f,ev,skip=[])=>{if(!ev.ctrlKey){tlSnapShow(null);return f}const b=tlBestSnap([f],[...tlEdgeTargets(skip),...tlKeyTargets(new Set())]);tlSnapShow(b&&b.at);return b?f+b.d:f};
const tlShift=(L,d)=>{L.in+=d;L.out+=d;if(L.keys)for(const g in L.keys)for(const k of L.keys[g])k.f+=d};
const barL=t=>{const b=t.closest&&t.closest('.tl-bar');return b?layers.find(x=>x.uid===b.dataset.uid):null};
// a drag that restores every touched layer from its snapshot each move, then applies the tool; one undo step on release
function tlToolDrag(e,touched,apply,label){
  const snaps=touched.map(L=>({L,from:clipState(L)})),x0=e.clientX;tl.fit=false;tracks.setPointerCapture(e.pointerId);document.body.classList.add('tl-drag');
  const mvh=ev=>{for(const o of snaps)applyState(o.L,o.from);apply(Math.round((ev.clientX-x0)/ppf()),ev);evalAll();dirty=true;tlRender(true)};
  const finish=ok=>{
    opCancel=null;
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
  return false}
// Razor: a cut line shows where the click will cut (Shift = through every track)
const tlCut=el('div','tl-cut');document.body.append(tlCut);
function tlCutHide(){tlCut.style.display='none'}
tracks.addEventListener('pointermove',e=>{if(tlTool!=='razor'||e.buttons){tlCutHide();return}const L=barL(e.target);if(!L&&!e.shiftKey){tlCutHide();return}
  const f=tlSnapF(tlFAt(e.clientX),e),tr=tracks.getBoundingClientRect(),r=e.shiftKey?tr:e.target.closest('.tl-bar').getBoundingClientRect();
  if(!e.shiftKey&&!(L.in<f&&f<L.out)){tlCutHide();return}
  tlCut.style.display='block';tlCut.style.left=(tr.left+fx2px(f))+'px';tlCut.style.top=r.top+'px';tlCut.style.height=r.height+'px'});
tracks.addEventListener('pointerleave',()=>{tlCutHide();if(!document.body.classList.contains('tl-drag'))tlSnapShow(null)});
COMMANDS.push(...TL_TOOLS.map(t=>({id:'tool.'+t.id,name:'Tool: '+t.label,...(t.id==='select'?{kbd:'A'}:{}),aliases:['tool','timeline',t.id,t.label.toLowerCase(),...(t.id==='razor'?['cut','blade','split']:[])],checked:()=>tlTool===t.id,run:()=>setTlTool(t.id)})));
setTlTool('select');
