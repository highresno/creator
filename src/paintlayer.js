// ---------- Paint 2/4: the PAINT LAYER and its drawings in time (Magnus 2026-12-23) ----------
// L.kind 'Paint'. L.effects[0] = {effect:'paint'}: fixed, no renderer, like Text. Its values:
//   start, end          0..100 %: how much of the drawing is painted, strokes in painted order. Keyed as every value
//   drawings            {'@1':[stroke ids], '@2':…}   the strokes themselves: paintstroke.js
//   drawing             the one that shows. Keyed as fx.<uid>.drawing and HELD until the next key (keyValue: '@…' never blends),
//                       so moving, deleting, snapping, splitting and undo are the timeline's own key code. On the clip these keys
//                       are the drawing marks (.tl-key.drw), the only keys that can be grabbed there.
// No key = one drawing for the whole clip. Before the first key nothing shows.
var pdReady=false,pdLive=null; // pdLive: the stroke being painted (brushtool.js)
EFFECTS.paint={version:1,category:'paint',kind:'paint',main:null,noShell:true,hidden:true,fixed:true,aliases:[],body:pdBody,params:[
  txaNum('start','%',0,TXA_PCT),txaNum('end','%',100,TXA_PCT),{id:'drawing',type:'drawing',default:'@1'},{id:'drawings',type:'drawings',default:{'@1':[]}}]};
Object.assign(LABELS,{'effect.paint':'Paint','param.start':LABELS['param.start']||'Start','param.end':LABELS['param.end']||'End','param.drawing':'Drawing'});
LY_KINDS.Paint={id:'paint',name:'Paint'};
const pdIs=L=>!!L&&L.kind==='Paint',pdOf=L=>L.effects.find(e=>e.effect==='paint');
const pdKey=L=>{const g='fx.'+pdOf(L).uid+'.drawing';fxKReg(g,'Drawing');return g};
const pdMarks=L=>L.keys?.[pdKey(L)]||[];
const pdIsMark=g=>typeof g==='string'&&g.startsWith('fx.')&&g.endsWith('.drawing');
function pdAt(L,f=T){const ks=pdMarks(L);if(!ks.length)return pdOf(L).values.drawing;const k=ks.findLast(k=>k.f<=f);return k?k.v.v:null} // null: before the first
const pdIds=(L,id)=>id&&pdOf(L).values.drawings[id]||[];
function pdBody(e,box){for(const id of ['start','end'])box.append(paramRow(e,EFFECTS.paint.params.find(p=>p.id===id)))}
const pdEach=fn=>{for(const c of COMPS)for(const L of c===COMPS[compCur]?layers:c.data.layers)if(pdIs(L))fn(L)};
// strokes of a project that was just opened (projRestore): fetched once for all layers, then the ones nobody uses are cleared away
let pdWant=0;function pdFetch(){clearTimeout(pdWant);pdWant=setTimeout(()=>{const ids=mskPaintIds();pdEach(L=>{for(const a of Object.values(pdOf(L).values.drawings))ids.push(...a)});Strokes.load(ids).then(()=>Strokes.tidy(new Set(ids)))},0)}

// ---------- the picture: drawn at the size it has on screen, in steps of two, with room for paint outside the layer ----------
const PD_MAX=Math.min(4096,TX_MAX),pdState=new WeakMap();
const pdSt=L=>{let s=pdState.get(L);if(!s)pdState.set(L,s={pic:Strokes.pic(),sig:''});return s};
const pdScale=L=>{if(c3On(L))return c3Mag(L);const m=lyMul(lyPM(L),lyLocal(exView(L)));return Math.sqrt(Math.abs(m[0]*m[3]-m[1]*m[2]))||1}; // layer px -> comp px
function pdRoom(w,h,ids,live){let [x0,y0,x1,y1]=Strokes.bounds(ids);if(live&&live.w.d.length){const b=Strokes.box(live.w.d);x0=Math.min(x0,b[0]);y0=Math.min(y0,b[1]);x1=Math.max(x1,b[2]);y1=Math.max(y1,b[3])}
  const step=v=>v>0?Math.ceil(v/256)*256:0;return [Math.min(w,step(Math.max(-x0,x1-w))),Math.min(h,step(Math.max(-y0,y1-h)))]}
function pdDraw(st,w,h,ids,need,o={}){const [rx,ry]=pdRoom(w,h,ids,o.live),W2=w+2*rx,H2=h+2*ry,k=Math.min(2**Math.ceil(Math.log2(Math.max(1/32,need))-1e-6),PD_MAX/W2,PD_MAX/H2);
  const pw=Math.max(1,Math.ceil(W2*k)),ph=Math.max(1,Math.ceil(H2*k)),gx=(pw/k-w)/2,gy=(ph/k-h)/2; // whole pixels: the canvas covers exactly this
  return {k,gx,gy,sig:[pw,ph,k,ids.join('.'),o.start,o.end,Strokes.rev,o.live?o.live.w.d.length:-1].join('|'),run:()=>st.pic.draw({ids,w:pw,h:ph,k,gx,gy,...o})}}
function pdUpdate(zoom,moving){for(const L of layers){if(!pdIs(L))continue;if(!ncOn)pdThumb(L);if(!inTime(L)&&!mskFeeds(L))continue;
    const s=pdSt(L),v=pdOf(L).values,live=!ncOn&&pdLive&&pdLive.L===L?pdLive:null,ids=live?live.where.ids:pdIds(L,pdAt(L)),m=lyMul(lyPM(L),lyLocal(L));
    let need=zoom*(c3On(L)?c3Mag(L):Math.max(Math.hypot(m[0],m[1]),Math.hypot(m[2],m[3])));if(moving&&s.need&&need/s.need<4&&need/s.need>.25)need=s.need;s.need=need; // the view is zooming: sharp again when it lands
    const [a,b]=live?[0,100]:[Math.min(v.start,v.end),Math.max(v.start,v.end)]; // while you paint you see all of it
    const p=pdDraw(s,L.w,L.h,ids,need,{start:a,end:b,live});if(p.sig===s.sig)continue;s.sig=p.sig;
    L.txg=[p.gx,p.gy];gl.activeTexture(gl.TEXTURE0);gl.bindTexture(gl.TEXTURE_2D,L.tex);gl.pixelStorei(gl.UNPACK_PREMULTIPLY_ALPHA_WEBGL,true);gl.texImage2D(gl.TEXTURE_2D,0,gl.RGBA,gl.RGBA,gl.UNSIGNED_BYTE,p.run());gl.pixelStorei(gl.UNPACK_PREMULTIPLY_ALPHA_WEBGL,false);
    gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_MIN_FILTER,gl.LINEAR);L.txPre=1;L.srcVer=(L.srcVer||0)+1}}
// the small picture in the timeline and Properties: the whole drawing that shows
function pdThumb(L){const s=pdSt(L),id=pdAt(L)||pdMarks(L)[0]?.v.v,ids=pdIds(L,id),sig=ids.join()+'|'+Strokes.rev;if(s.thumb===sig||s.thumbT||pdLive)return;
  s.thumbT=setTimeout(()=>{s.thumbT=0;s.thumb=sig;const k=Math.min(1,256/Math.max(L.w,L.h));L.src=Strokes.pic().draw({ids,w:Math.max(1,Math.round(L.w*k)),h:Math.max(1,Math.round(L.h*k)),k,gx:0,gy:0});
    const t=tracks.querySelector(`.tl-bar[data-uid="${L.uid}"] .tl-th`);if(t)tlThumb(t,L);if(sel===L)drawThumb(L)},playing?500:120)}
// a click in the viewer takes a paint layer only on its paint: the layer covers the whole comp
const pdOn=(L,u,v)=>Strokes.hit(pdIds(L,pdAt(L)),u,v,3/(cam.zoom||1));
function lyHit(L,x,y){return pdIs(L)?!!pdReady&&pdOn(L,...worldToLocal(L,x,y)):inside(L,x,y)}

// ---------- which drawing a stroke goes on ----------
// auto key on = a frame without a drawing gets a new, empty one (the eraser takes a copy of what shows, so it has something to
// erase and earlier frames stay as they are). Off = the drawing that shows.
function pdWhere(L,erase){const ks=pdMarks(L),cur=pdAt(L),ids=pdIds(L,cur);
  if(ks.some(k=>k.f===T)||cur&&!autoKeyOn)return {id:cur,ids};
  if(cur&&!ks.length&&(!ids.length||T===L.in))return {id:cur,ids,mark:autoKeyOn};
  return {id:null,ids:erase||!autoKeyOn&&!ks.length?ids:[]}}
// puts it there; without an id a new drawing starts at the playhead
function pdPlace(L,w,ids){const v=pdOf(L).values,g=pdKey(L);if(w.id){v.drawings={...v.drawings,[w.id]:ids};if(w.mark){v.drawing=w.id;setKey(L,g,T)}return}
  if(!pdMarks(L).length&&L.in<T)setKey(L,g,L.in); // what was there so far starts with the clip
  let n=1;while(v.drawings['@'+n])n++;v.drawings={...v.drawings,['@'+n]:ids};v.drawing='@'+n;setKey(L,g,T)}
function pdStep(L,label,fn){const from=stateOf(L);fn();stepPush({L,from,to:stateOf(L),label,one:'a drawing'});evalAll();if(typeof tlRender==='function')tlRender(true)}

// ---------- drawings from search and from the right-click menu on a mark ----------
// the drawing Duplicate copies: a selected mark, else the one that shows
function pdPicked(L){for(const k of tlKsel){const [u,g,f]=k.split('~');if(u===L.uid&&g===pdKey(L)){const m=pdMarks(L).find(q=>q.f===+f);if(m)return m.v.v}}return pdAt(L)}
const pdCanAdd=()=>pdIs(sel)&&!tlLocked(sel)&&NEEDS.drawingHere()===true;
// a drawing at the playhead on every selected paint layer; ids(L) = the strokes it starts with
const pdDrawEach=(label,ids)=>fwEach(sel,label,L=>{if(!pdCanAdd())return;const from=ids(L);pdStep(L,label,()=>pdPlace(L,{id:null},from))});
let pdOnion=(()=>{try{return localStorage.getItem('create.proto.onion')==='1'}catch(e){return false}})();
COMMANDS.push(
  {id:'paint.new_drawing',name:'New drawing',aliases:['paint','frame','cel','blank','empty','brush'],run:()=>pdDrawEach('new drawing',()=>[])},
  {id:'paint.duplicate_drawing',name:'Duplicate drawing to playhead',aliases:['copy','paint','frame','cel','brush'],run:()=>pdDrawEach('duplicate drawing',L=>[...pdIds(L,pdPicked(L))])},
  {id:'paint.onion',name:'Onion skin',aliases:['paint','ghost','previous','next','drawing','frames','light table'],checked:()=>pdOnion,run:()=>{if(!COMPS[compCur])return;pdOnion=!pdOnion;try{localStorage.setItem('create.proto.onion',pdOnion?'1':'0')}catch(e){}dirty=true}});
tlHost.addEventListener('contextmenu',e=>{const m=e.target.closest('.tl-key.drw'),L=m&&lyByUid(m.closest('.tl-bar').dataset.uid);if(!L)return;e.preventDefault();e.stopPropagation();if(tlLocked(L))return;
  if(sel!==L)selOnly(L);const id=kid(L,pdKey(L),+m.dataset.f);if(!tlKsel.has(id))tlKsel=new Set([id]);tlRender(true);
  openMenu(e.clientX,e.clientY,[{cmd:'paint.duplicate_drawing'},{cmd:'paint.new_drawing'},'sep',{cmd:'key.delete_selected',label:tlKsel.size>1?'Delete drawings':'Delete drawing',danger:true}])},true);

// ---------- onion skin: the drawing before and after, faint, only on the viewer's overlay so never in the result ----------
const pdOver=[{pic:Strokes.pic()},{pic:Strokes.pic()},{pic:Strokes.pic()}];
function pdLayOver(st,m,w,h,ids,c,ox,oy,op,o){if(m.h){const p=pdDraw(st,w,h,ids,c.zoom*c3Mag(sel),o);c3Warp(p.run(),m.h,p,c,ox,oy,op);return}
  const p=pdDraw(st,w,h,ids,c.zoom*Math.max(Math.hypot(m[0],m[1]),Math.hypot(m[2],m[3])),o),z=c.zoom;
  oc.save();oc.setTransform(z,0,0,z,ox,oy);oc.beginPath();oc.rect(0,0,comp.w,comp.h);oc.clip();oc.transform(...m);oc.scale(1/p.k,1/p.k);oc.globalAlpha=op;oc.drawImage(p.run(),-p.gx*p.k,-p.gy*p.k);oc.restore()}
function pdOverlay(c,ox,oy){
  if(pdLive&&!pdLive.L&&!pdLive.M)pdLayOver(pdOver[2],LY_I,comp.w,comp.h,[],c,ox,oy,1,{live:pdLive}); // the first stroke: its layer is made when you let go
  if(!pdOnion||clean||playing||!pdIs(sel)||!layers.includes(sel)||!inTime(sel)||tlHidden(sel))return;
  const ks=pdMarks(sel);let i=ks.findLastIndex(k=>k.f<=T),m=vcW(sel);const fresh=pdLive&&pdLive.L===sel&&!pdLive.where.id&&!pdLive.s.erase;
  [ks[fresh?i:i-1],ks[i+1]].forEach((k,n)=>{if(k)pdLayOver(pdOver[n],m,sel.w,sel.h,pdIds(sel,k.v.v),c,ox,oy,.25)})}
pdReady=true;
