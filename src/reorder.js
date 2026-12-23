
// ---------- drag to reorder: the ONE way a list is sorted in Create (Magnus 2026-12-21) ----------
// Press anywhere on a row and move: the row lifts and follows the pointer, the others slide out of the way at once, and a dashed
// ghost shows where it lands. Release = it glides into the ghost. Right-click or Esc = everything glides back, nothing changed.
// Near the top/bottom of a scrolling list it scrolls. Several picked rows travel together.
//
// sortDrag(ev, o) goes in a row's pointerdown. Rows are looked up when the drag really starts, so a press may redraw the list.
//   o.key     the pressed row
//   o.axis    'x' = a row of tabs, sorted sideways; 'xy' = a grid of equal tiles that wraps, one at a time (default: a list, top to bottom)
//   o.items() the rows that can be sorted, top to bottom: [{key, els:[elements that move together]}]. A fixed row is simply not
//             in here: it can't be dragged and nothing lands above it.
//   o.moved() keys that travel together (default: only o.key)
//   o.box()   the element that scrolls, or anything with scrollTop + getBoundingClientRect (+ done() at the end) (optional)
//   o.drop(keys, moved)  the new order; only called when it changed. Make it one undo step and redraw.
//   o.end()   after a drag that changed nothing (cancelled, or dropped where it was) (optional)
//   o.tap()   released without dragging (optional)
//   o.out     {over(ev), label, drop(ev)}: a second place to drop, outside the list (optional)
var srOn=null; // the running drag; no other key or redraw may interfere while it is set
var SR_SLOP=4,SR_EDGE=28,SR_SPEED=.9; // px before a press is a drag, px from the edge where it scrolls (a low list: a quarter of it), px per ms at the very edge
// put `order` (a new order of some of the list's keys) back into the whole list; what isn't in it keeps its place
function sortApply(list,keyOf,order){const by=new Map(list.map(x=>[keyOf(x),x])),next=order.filter(k=>by.has(k)),set=new Set(next);let i=0;
  return list.map(x=>set.has(keyOf(x))?by.get(next[i++]):x)}
// where a lifted block with its top at `top` lands among the resting rows: past a row once the block covers half of it
function sortIndex(heights,start,top){let y=start,i=0;for(const h of heights){if(y+h/2>=top)break;y+=h;i++}return i}
function sortDrag(ev,o){if(ev.button!==0||srOn)return;
  const X=o.axis==='x',G=o.axis==='xy',lo=r=>X?r.left:r.top,hi=r=>X?r.right:r.bottom,pos=m=>X?m.clientX:m.clientY,move2=v=>`translate${X?'X':'Y'}(${v}px)`;
  const x0=ev.clientX,y0=ev.clientY;let e=ev,d=null,raf=0,last=0;
  const listen=on=>{const f=on?addEventListener:removeEventListener;f('pointermove',move,true);f('pointerup',up,true);f('pointercancel',stop,true);f('blur',stop)};
  const move=m=>{if(m.buttons&2)return;e=m;if(!d&&Math.hypot(m.clientX-x0,m.clientY-y0)>=SR_SLOP)lift();if(d)m.stopPropagation()};
  const up=u=>{if(u.button!==0)return;e=u;listen(false);if(!d){if(o.tap)o.tap();return}
    u.stopPropagation();const eat=c=>{c.stopPropagation();c.preventDefault()};addEventListener('click',eat,true);setTimeout(()=>removeEventListener('click',eat,true),0);
    d.out?settle(false,()=>o.out.drop(u)):settle(true)};
  const stop=()=>{listen(false);if(d)settle(false)};
  const scrollY=()=>d.box?d.box.scrollTop:0;
  function lift(){const items=o.items(),me=items.findIndex(x=>x.key===o.key);if(me<0||items.some(x=>!x.els.length)){listen(false);return}
    const box=o.box?o.box():null,sy=box?box.scrollTop:0;
    for(const x of items){const r=x.els.map(n=>n.getBoundingClientRect());x.y=Math.min(...r.map(lo))+sy;x.b=Math.max(...r.map(hi))+sy}
    items.forEach((x,i)=>{x.h=i<items.length-1?items[i+1].y-x.y:x.b-x.y}); // a row's height includes the gap below it
    const gap=X&&items.length>1?items[1].y-items[0].b:0;items[items.length-1].h+=gap; // tabs have air between them, also after the last one
    const mv=new Set(o.moved?o.moved():[o.key]);mv.add(o.key);
    const moved=items.filter(x=>mv.has(x.key)),rest=items.filter(x=>!mv.has(x.key));
    d={items,moved,rest,box,start:items[0].y,H:moved.reduce((a,x)=>a+x.h,0),i:-1,out:false,slots:[]};
    let y=0;for(const x of moved){x.o=y;y+=x.h} // place inside the lifted block
    const mine=items[me];d.grab=pos(ev)+sy-mine.y+mine.o;d.top=mine.y-mine.o;
    for(const x of moved)x.join=x.y-(d.top+x.o); // rows picked elsewhere in the list glide in to the pressed one
    if(G){for(const x of items){const r=x.els[0].getBoundingClientRect();x.c=[r.left,r.top+sy];x.wh=[r.width,r.height]}d.c=mine.c;d.grab=[ev.clientX-mine.c[0],ev.clientY+sy-mine.c[1]]}
    d.first=G?me:rest.length?sortIndex(rest.map(x=>x.h),d.start,moved[0].y):0;
    for(const x of rest)for(const n of x.els)n.classList.add('sr-item');
    for(const x of moved)for(const n of x.els){n.classList.add('sr-lift');if(getComputedStyle(n).position==='static')n.style.position='relative'}
    for(const h of new Set(items.flatMap(x=>x.els.map(n=>n.parentNode)))){const s=el('div','sr-slot');h.classList.add('sr-host');h.append(s);
      s.classList.toggle('x',X);s.classList.toggle('xy',G);if(G){s.style.width=mine.wh[0]+'px';s.style.height=mine.wh[1]+'px'}else s.style[X?'width':'height']=d.H-gap+'px';const r=h.getBoundingClientRect();d.slots.push({s,c0:[r.left+h.clientLeft-h.scrollLeft,r.top+h.clientTop-h.scrollTop+sy],y0:(X?r.left+h.clientLeft-h.scrollLeft:r.top+h.clientTop-h.scrollTop)+sy})}
    if(o.out){d.chip=el('div','sr-chip');d.chip.textContent=o.out.label;d.chip.hidden=true;document.body.append(d.chip)}
    document.body.classList.add('sorting');srOn={cancel:stop};opCancel=stop;tipHide();last=performance.now();frame(last)}
  function shift(x,y){for(const n of x.els)n.style.transform=y?move2(y):''}
  const shiftG=(x,c)=>{for(const n of x.els)n.style.transform=c===x.c?'':`translate(${c[0]-x.c[0]}px,${c[1]-x.c[1]}px)`}; // a tile to the place c
  // rest rows and the ghost for landing place i (they slide: CSS transition)
  function arrange(i){if(i===d.i)return;const fresh=d.i<0;d.i=i;let y=d.start,at=null;
    if(G){d.at=d.items[i].c;d.rest.forEach((x,k)=>shiftG(x,d.items[k<i?k:k+1].c));
      for(const q of d.slots){q.s.style.transform=`translate(${d.at[0]-q.c0[0]}px,${d.at[1]-q.c0[1]}px)`;if(fresh){q.s.offsetHeight;q.s.classList.add('on')}}return}
    d.rest.forEach((x,k)=>{if(k===i){at=y;y+=d.H}shift(x,y-x.y);y+=x.h});if(at==null)at=y;d.at=at;
    for(const q of d.slots){q.s.style.transform=move2(at-q.y0);if(fresh){q.s.offsetHeight;q.s.classList.add('on')}}}
  function frame(now){raf=requestAnimationFrame(frame);if(!d.items.every(x=>x.els[0].isConnected)){stop();return} // the list was redrawn under us
    const dt=Math.min(50,now-last);last=now;
    d.out=!!(o.out&&o.out.over(e));
    if(d.chip){d.chip.hidden=!d.out;d.chip.style.transform=`translate(${e.clientX}px,${e.clientY}px)`}
    if(d.box&&!d.out){const r=d.box.getBoundingClientRect(),z=Math.min(SR_EDGE,r.height/4),a=r.top+z-e.clientY,b=e.clientY-r.bottom+z,p=Math.min(1,Math.max(a,b,0)/z);if(p)d.box.scrollTop+=(a>b?-1:1)*p*p*SR_SPEED*dt}
    if(G){const cs=d.items.map(x=>x.c),lim=(v,j)=>Math.max(Math.min(...cs.map(c=>c[j])),Math.min(Math.max(...cs.map(c=>c[j])),v)); // the tile follows inside the grid and lands on the place it is nearest to
      const c=[lim(e.clientX-d.grab[0],0),lim(e.clientY+scrollY()-d.grab[1],1)],far=cs.map(q=>Math.hypot(q[0]-c[0],q[1]-c[1]));shiftG(d.moved[0],c);arrange(far.indexOf(Math.min(...far)));return}
    const room=d.rest.reduce((a,x)=>a+x.h,0),home=d.moved.find(x=>x.key===o.key);
    // outside, over the other drop place: the row waits at home and only the ghost chip follows
    d.top=d.out?home.y-home.o:Math.max(d.start,Math.min(d.start+room,pos(e)+scrollY()-d.grab));
    const k=Math.pow(.5,dt/30);for(const x of d.moved){x.join*=k;if(Math.abs(x.join)<.5)x.join=0;shift(x,d.top+x.o+x.join-x.y)}
    arrange(d.out?d.first:sortIndex(d.rest.map(x=>x.h),d.start,d.top))}
  // glide to the final place, then hand over
  function settle(ok,then){cancelAnimationFrame(raf);const q=d;d=null;opCancel=null;
    const order=q.rest.map(x=>x.key);order.splice(q.i,0,...q.moved.map(x=>x.key));const changed=ok&&order.some((k,i)=>k!==q.items[i].key);
    if(q.chip)q.chip.remove();
    for(const x of q.items)for(const n of x.els)n.classList.add('sr-glide');q.moved[0].els[0].offsetHeight;
    if(ok&&G)shiftG(q.moved[0],q.at);else if(ok)for(const x of q.moved)shift(x,q.at+x.o-x.y);else{for(const x of q.items)shift(x,0);for(const w of q.slots)w.s.classList.remove('on')}
    let done=false;const fin=()=>{if(done)return;done=true;clearTimeout(tm);removeEventListener('pointerdown',fin,true);
      for(const x of q.items)for(const n of x.els){n.classList.remove('sr-item','sr-lift','sr-glide');n.style.transform='';if(n.style.position==='relative')n.style.position=''}
      for(const w of q.slots){w.s.parentNode&&w.s.parentNode.classList.remove('sr-host');w.s.remove()}
      document.body.classList.remove('sorting');srOn=null;if(q.box&&q.box.done)q.box.done();
      if(changed)o.drop(order,q.moved.map(x=>x.key));else if(o.end)o.end();if(then)then()};
    const ms=1.1*parseFloat(getComputedStyle(document.documentElement).getPropertyValue('--sort-ms'))||0,tm=setTimeout(fin,ms);
    srOn={cancel(){}};addEventListener('pointerdown',fin,true)} // a new press doesn't wait for the glide
  listen(true)}
// every key while a row is lifted: Esc puts it back, the rest do nothing (called first in line by keymap.js)
function sortKey(e){if(!srOn)return false;e.preventDefault();e.stopImmediatePropagation();if(e.key==='Escape')srOn.cancel();return true}

// the effects of a layer, sorted the same way from Properties and the timeline (one undo step); Text always stays first
function fxReorder(L,order){tlActive(L);
  pChange('reorder effects',()=>{sel.effects=sortApply(sel.effects,e=>e.uid,order)},true);dirty=true;tlRender(true)}
window.sortDrag=sortDrag;window.sortApply=sortApply; // the layout manager, the colour picker and Media (their own scripts) sort with it too
