// ---------- the path of comps, right under the viewer's ruler (Magnus 2026-12-22) ----------
// [Main]-[Scene]-[Logo]-  outermost comp far left, the open one filled. A click goes to that comp's tab, or opens one, at the same
// moment. The row shows the way IN, and it stands still: moving along it only moves the mark (npRoute stays, also the part
// deeper than where you are). A line opens the comps at that level; the arrow on the outermost pill the other ways in.
// Hidden when the comp has no comps round it or in it. It lies over the canvas, so nothing moves when it shows.
var npRoute=[],npSeen=new Map(),npSig=''; // [{id, uid}]: uid = the layer in the comp before that shows this one. npSeen: the last route each comp stood in
var npEl=el('div','ncpath');npEl.setAttribute('role','navigation');npEl.setAttribute('aria-label','Comp path');document.getElementById('viewerHost').append(npEl);
var npLayer=(a,b)=>{const p=ncById(a.id);return p&&ncLayers(p).find(L=>L.uid===b.uid&&ncIs(L)&&L.comp===b.id)||null};
// the comps lying in comp c, each once, top layer first (one that is seen at frame t goes before one that is not)
function npKids(c,t=ncT(c)){const out=new Map();for(const L of [...ncLayers(c)].sort((a,b)=>b.track-a.track)){if(!ncOf(L))continue;const o=out.get(L.comp),on=t>=L.in&&t<L.out;if(!o||on&&!o.on)out.set(L.comp,{L,on})}
  return [...out].map(([id,{L}])=>({id,uid:L.uid}))}
var npParents=id=>COMPS.flatMap(c=>npKids(c).filter(k=>k.id===id).map(k=>({c,uid:k.uid})));
// as much of a route as still holds, from the outside in
function npHolds(r){let n=0;while(n<r.length&&ncById(r[n].id)&&(!n||npLayer(r[n-1],r[n])))n++;return r.slice(0,n)}
// up to a comp that lies in no other
function npUp(r){while(r.length<32){const p=npParents(r[0].id)[0];if(!p)break;r=[{id:p.c.id,uid:null},{...r[0],uid:p.uid},...r.slice(1)]}return r}
function npPath(){const cur=COMPS[compCur];if(!cur)return [];
  const has=r=>r&&(r=npHolds(r)).some(x=>x.id===cur.id)?r:null;
  npRoute=npUp(has(npRoute)||has(npSeen.get(cur.id))||[{id:cur.id,uid:null}]);npSeen.set(cur.id,npRoute);return npRoute}
// every way into a comp
function npWays(id,out=[],tail=[]){if(out.length>=30||tail.length>32)return out;const ps=npParents(id);
  if(!ps.length)out.push([{id,uid:null},...tail]);for(const p of ps)npWays(p.c.id,out,[{id,uid:p.uid},...tail]);return out}
var npKey=r=>r.map(x=>x.id+':'+x.uid).join(),npName=id=>compNameOf(COMPS.findIndex(c=>c.id===id));

// to place i of route r. Time goes out to where the two ways meet, then in
function npGo(r,i){const from=npPath(),at=from.findIndex(x=>x.id===COMPS[compCur]?.id);let t=T,k=at;const same=n=>r[n]&&r[n].id===from[n].id&&r[n].uid===from[n].uid;
  const fps=x=>ncFields(ncById(x.id)).fps,meets=from[0].id===r[0].id;
  if(meets){let m=0;while(m<Math.min(k,i)&&same(m+1))m++;
    for(;k>m;k--)t=ncOut(npLayer(from[k-1],from[k]),t,fps(from[k-1]));
    for(;k<i;k++)t=ncIn(npLayer(r[k],r[k+1]),t,fps(r[k]))}
  const c=ncById(r[i].id),F=ncFields(c);npRoute=r;
  if(c===COMPS[compCur]){vhCompSync();return}
  if(meets)c.data.T=k>at||i>at?clamp(t,F.rs||0,ncEnd(F)):t;play(false);compShow(c.id)}
// into a layer of the open comp; a route that already goes this way keeps what is deeper
function npInto(L){const r=npPath(),i=r.findIndex(x=>x.id===COMPS[compCur].id),n=r[i+1];
  npGo(n&&n.id===L.comp&&n.uid===L.uid?r:[...r.slice(0,i+1),{id:L.comp,uid:L.uid}],i+1)}

function npMenu(btn,items){const r=btn.getBoundingClientRect();openMenu(r.left,r.bottom+4,items)}
// the comps in the one before place i
function npBranches(btn,i){const r=npPath(),p=ncById(r[i-1].id);
  npMenu(btn,npKids(p).map(k=>({label:npName(k.id),checked:!!r[i]&&r[i].id===k.id,action:()=>{const on=r[i]&&r[i].id===k.id;npGo(on?r:[...r.slice(0,i),k],i)}})))}
function npOthers(btn){const r=npPath(),key=npKey(r),cur=COMPS[compCur].id;
  npMenu(btn,npWays(r[r.length-1].id).map(w=>({label:w.map(x=>npName(x.id)).join(' / '),checked:npKey(w)===key,action:()=>{const i=w.findIndex(x=>x.id===cur);npGo(w,i<0?w.length-1:i)}})))}
// drawn again only when something in it changed (vhCompSync asks every frame)
function npSync(){if(!ncReady)return;const r=npPath(),cur=COMPS[compCur],last=r.length&&ncById(r[r.length-1].id),more=!!last&&npKids(last).length>0,show=r.length>1||more;
  npEl.hidden=!show;if(!show){npSig='';return}
  const ways=npWays(last.id).length>1,sig=JSON.stringify([r.map(x=>[x.id,npName(x.id)]),cur.id,more,ways,S.rulers]);if(sig===npSig)return;npSig=sig;
  const left=npEl.scrollLeft;npEl.textContent='';npEl.classList.toggle('ruled',!!S.rulers);const box=el('div','ncp-in');npEl.append(box);
  const line=i=>{const b=el('button','ncp-line');b.setAttribute('aria-label','Comps at this level');b.dataset.tip='Comps at this level';b.addEventListener('click',()=>npBranches(b,i));box.append(b)};
  let on=null;r.forEach((x,i)=>{if(i)line(i);const p=el('div','ncp'+(x.id===cur.id?' cur':'')),b=el('button','ncp-n');b.textContent=npName(x.id);InlineName.mark(b,'comp',x.id);if(x.id===cur.id){b.setAttribute('aria-current','page');on=p}
    b.addEventListener('click',()=>npGo(npPath(),i));p.append(b);
    p.addEventListener('contextmenu',e=>{e.preventDefault();e.stopPropagation();compTabMenu(e.clientX,e.clientY,x.id,'.ncpath')});
    if(!i&&ways){const w=el('button','ncp-w',ICON.chev);w.setAttribute('aria-label','Other ways in');w.dataset.tip='Other ways in';w.addEventListener('click',()=>npOthers(w));p.append(w)}
    box.append(p)});
  if(more)line(r.length);
  npEl.scrollLeft=left;if(on){const a=on.offsetLeft,z=a+on.offsetWidth;if(a<npEl.scrollLeft)npEl.scrollLeft=a;else if(z>npEl.scrollLeft+npEl.clientWidth)npEl.scrollLeft=z-npEl.clientWidth}}
for(const ev of ['pointerdown','dblclick','contextmenu'])npEl.addEventListener(ev,e=>{e.stopPropagation();if(ev==='contextmenu')e.preventDefault()});
// Ctrl+wheel = sideways here too when the path is longer than the viewer; every other wheel belongs to the canvas under it
npEl.addEventListener('wheel',e=>{e.stopPropagation();e.preventDefault();
  if(e.ctrlKey&&!e.altKey&&npEl.scrollWidth>npEl.clientWidth){npEl.scrollLeft+=(e.deltaY||e.deltaX)*(e.deltaMode===1?40:1);return}
  cv.dispatchEvent(new WheelEvent('wheel',e))},{passive:false});
ncReady=true;
