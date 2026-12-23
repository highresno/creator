// ---------- A comp inside a comp (Magnus 2026-12-22, thread "Show the path of nested comps") ----------
// A comp layer is an ordinary layer: {kind:'Comp', comp:<id of the comp it shows>, mid:<that comp's media item>}. Its picture is
// drawn live from the other comp's own layers, so one edit there shows everywhere it is used. A comp never holds itself, also
// not through others (ncFits). The picture is cropped at the inner comp's frame. Time follows SECONDS: another fps is fine.
//
// Drawing: the paint code works on the open comp's globals (layers, comp, T, tlTrk ...). ncSwap puts another comp in their place
// for a moment, and drawStack (patch_nest.py), the same code that draws the viewer, draws into the layer's own texture.
// The inner comp's layers are never touched by this: each comp layer keeps STAND-INS of them (ncStand), with their own values
// for this moment, effect pictures and video players, so the same comp can stand in two places at different times.
var ncReady=false,ncOn=0,ncFB=null,ncFlip=1,ncTick=0; // ncFB: where a nested picture is drawn (null = the screen)
var ncInst=new WeakMap(); // comp layer (or stand-in) -> {stand, out, sig, ver, scr}
var ncVids=new Set(); // stand-ins with a video of their own
var ncIs=L=>!!L&&L.kind==='Comp';
var ncById=id=>COMPS.find(c=>c.id===id)||null;
var ncOf=L=>ncIs(L)?ncById(L.comp):null;
// a comp's settings and layers, open or not
var ncFields=c=>c===COMPS[compCur]?comp:c.data.fields,ncLayers=c=>c===COMPS[compCur]?layers:c.data.layers;
var ncT=c=>c===COMPS[compCur]?T:c.data.T;
var ncEnd=F=>F.re??F.dur-1;
// is comp b somewhere inside comp a?
function ncHolds(a,b,seen=new Set()){if(!a||seen.has(a))return false;seen.add(a);
  return ncLayers(a).some(L=>{const c=ncOf(L);return !!c&&(c===b||ncHolds(c,b,seen))})}
// may this media item go into the open comp? Everything may, but a comp that is it or holds it
function ncFits(m){if(!m||m.kind!=='comp')return true;const c=m.comp&&ncById(m.comp),o=COMPS[compCur];return !c||!o||c!==o&&!ncHolds(c,o)}
var NC_SELF='A comp cannot contain itself';
function ncDropItems(ids){const items=tlMediaItems(ids);if(items.some(m=>!ncFits(m)))toast(NC_SELF);return items}

// ---------- a comp as a media item (mediadrop.js) ----------
function ncItem(m){const i=compLinked(m),f=i<0?null:compField(i),secs=f?(ncEnd(f)-(f.rs||0)+1)/f.fps:mediaComps().find(x=>x.id===m.id)?.secs||10;
  return {...m,kind:'comp',url:null,comp:i<0?null:COMPS[i].id,w:f?f.w:m.w||comp.w,h:f?f.h:m.h||comp.h,fps:f?f.fps:m.fps||comp.fps,dur:secs}}
function ncSource(m){let i=compLinked(m);if(i<0)i=compFromItem({...mediaComps().find(x=>x.id===m.id),...m});const c=COMPS[i],f=ncFields(c);c.mid??=m.id;
  return {src:lyCanvas(1,1,null),w:f.w,h:f.h,comp:c.id}}
// the parts of a layer that make it show comp `id`
function ncMark(L,id){const c=ncById(id);Object.assign(L,{kind:'Comp',comp:id,srcRef:{comp:true}});if(c.mid)L.mid=c.mid}
// the inner comp got another size: its layers follow, the anchor stays at the same spot of the picture
function ncSize(L){const c=ncOf(L);if(!c)return;const {w,h}=ncFields(c);if(L.w===w&&L.h===h)return;L.ax*=w/L.w;L.ay*=h/L.h;L.w=w;L.h=h}

// ---------- time ----------
// the inner comp's frame at the outer frame t, and back (the first outer frame that shows it)
function ncIn(L,t,fps){const F=ncFields(ncOf(L));return (F.rs||0)+Math.floor(sourceTime(L,t,fps)*F.fps+1e-6)}
function ncOut(L,t,fps){const F=ncFields(ncOf(L));return Math.max(0,Math.ceil(L.in+((t-(F.rs||0))/F.fps-(L.sourceStart??0))*fps-1e-6))}

// ---------- another comp in place of the open one, while fn runs ----------
function ncSwap(d,list,t,o,fn){
  const put=f=>{for(const k of Object.keys(comp))if(!(k in f))delete comp[k];Object.assign(comp,f)},trk=x=>{for(const k of Object.keys(tlTrk))delete tlTrk[k];Object.assign(tlTrk,x)};
  const was={layers:[...layers],comp:{...comp},trk:{...tlTrk},T,tlSolo,W,H,lyScr,cycleWarning,exMemo,exSaved,exIn,ncFB,ncFlip},vals=[];
  for(const g of NG)for(const n of g.nodes)for(const pid in n.keys)vals.push([n.values,pid,n.values[pid]]); // keys in a graph write into the graph (nodekeys.js)
  ncOn++;
  try{layers.length=0;layers.push(...list);put(d.fields);trk(d.trk);T=t;tlSolo=null;cycleWarning=true;exMemo=new Map();exSaved=[];exIn=false;
    if(o){W=o.w;H=o.h;ncFB=o.fb;ncFlip=-1;lyScr=o.scr}
    return fn()}
  finally{if(exIn)exSwapOut();if(o)o.scr=lyScr;
    ncOn--;layers.length=0;layers.push(...was.layers);put(was.comp);trk(was.trk);
    ({T,tlSolo,W,H,lyScr,cycleWarning,exMemo,exSaved,exIn,ncFB,ncFlip}=was);for(const [v,k,x] of vals)v[k]=x}}

// ---------- stand-ins ----------
// the layer b of the inner comp as the comp layer sees it: b's own values, copied again for every picture
function ncStand(inst,b,still){let S=inst.stand.get(b);if(!S){S={nc:true,fxs:new WeakMap(),fxKey:''};inst.stand.set(b,S)}
  for(const k of LAYER_FIELDS)if(Object.hasOwn(b,k))S[k]=b[k];else delete S[k];
  S.effects=(b.effects||[]).map(e=>{let c=S.fxs.get(e);if(!c)S.fxs.set(e,c={});for(const k in c)if(!(k in e))delete c[k];return Object.assign(c,e,{values:{...e.values}})});
  if(b.kind==='Solid'&&b.solidUp!==b.solid)lySolidPaint(b);
  S.solidUp=b.solidUp;
  if(b.kind==='Text'||b.kind==='Paint'||b.kind==='Vector'){S.tex??=makeTex();return S}
  if(ncIs(b)){S.src=b.src;return S} // ncDraw gives it its picture
  if(b.video&&!still){ncVids.add(S);S.tick=ncTick;
    if(S.of!==b.video){S.of=b.video;S.video?.pause();S.video=null;const v=b.video.cloneNode(false);v.muted=true;v.autoplay=false;
      v.addEventListener('loadeddata',()=>{if(S.of!==b.video)return;S.tex=makeTex();S.video=v;upload(S,v);dirty=true},{once:true});v.load()}
    if(S.video)return S}
  S.tex=b.tex;S.src=b.src;S.srcVer=b.srcVer;return S}
function ncPrune(inst,list){if(inst.stand.size<=list.length)return;for(const [b,S] of inst.stand)if(!list.includes(b)){S.video?.pause();ncVids.delete(S);inst.stand.delete(b)}}

// ---------- drawing ----------
// L's texture = its comp at `frame`. need = screen px per comp px. Never drawn sharper than the comp itself, and only when something changed
function ncDraw(L,frame,need,still){
  let inst=ncInst.get(L);if(!inst)ncInst.set(L,inst={stand:new Map(),out:null,sig:'',scr:null});
  const c=ncOf(L),d=c&&c.data,F=d&&d.fields,none=!c||ncOn>16||frame<(F.rs||0)||frame>ncEnd(F);
  const size=Math.max(need,1/64),res=none?1:Math.min(1,anim||playing||still?2**Math.ceil(Math.log2(size)):size, // at rest exactly the size on screen, so it is as sharp as without the comp; steps while it moves
    FX_MAX/Math.max(F.w,F.h)),w=none?1:Math.max(1,Math.round(F.w*res)),h=none?1:Math.max(1,Math.round(F.h*res));
  const begin=()=>{if(!inst.out||inst.out.w!==w||inst.out.h!==h){freeTarget(inst.out);inst.out=makeTarget(w,h,false,true)} // linear, light above white kept (color.js)
    gl.bindFramebuffer(gl.FRAMEBUFFER,inst.out.fb);gl.viewport(0,0,w,h);gl.clearColor(0,0,0,0);gl.clear(gl.COLOR_BUFFER_BIT)};
  const end=sig=>{inst.sig=sig;gl.bindTexture(gl.TEXTURE_2D,inst.out.tex);gl.generateMipmap(gl.TEXTURE_2D);L.srcVer=(L.srcVer||0)+1};
  if(none){if(inst.sig!=='none'){begin();end('none')}}
  else{const list=d.layers.map(b=>ncStand(inst,b,still)),o={w,h,fb:null,scr:inst.scr};ncPrune(inst,d.layers);
    ncSwap(d,list,frame,o,()=>{
      for(const S of layers)evalAnim(S,T);ngKeysEval(T);if(!still)vidSync();
      for(const S of layers)if(S.kind==='Text')txFitLayer(S);
      drvApply();exSwapIn();ncPaint(res,still);txUpdate(res,false);renderLayerEffects(res);
      const sig=JSON.stringify([w,h,F.w,F.h,S.nearest,layers.filter(inTime).map(S=>S.kind==='Empty'||c3IsCam(S)?0:[S.uid,S.kind,S.srcVer,cpKey(S),S.fxOut?S.fxKey:0,S.op,S.blend,S.w,S.h,S.txg,...c3Sig(S),
        S.kind==='Adjustment'?S.effects.map(e=>[e.effect,e.enabled,kmFxOn(S,e),e.values,e.effect==='effect_nodes'?ngKey(e):0,mskSig(S,e)]):0])]);
      if(sig===inst.sig)return;
      begin();const was=SCENE;SCENE=inst.out;ncFB=inst.out.fb;try{drawStack({zoom:res},0,0)}finally{SCENE=was}end(sig)});
    inst.scr=o.scr}
  L.tex=inst.out.tex;L.linTex=res===1&&!none?2:1} // linear and premultiplied; 2 = one texture pixel per comp pixel, so it stays crisp zoomed in
// every comp layer of the comp that is drawn now
function ncPaint(zoom,still){const inputs=layers.some(L=>L.effects?.some(e=>e.effect==='effect_nodes')); // a hidden layer can still be an input in Nodes
  for(const L of layers){if(!ncIs(L))continue;ncSize(L);if(!inTime(L)&&!mskFeeds(L)&&!(inputs&&T>=L.in&&T<L.out))continue;
    const m=lyMul(lyPM(L),lyLocal(L));ncDraw(L,ncOf(L)?ncIn(L,T,comp.fps):0,zoom*(c3On(L)?c3Mag(L):Math.max(Math.hypot(m[0],m[1]),Math.hypot(m[2],m[3]))),still)}}
// before a paint: videos inside comps that play. After it: the ones no picture needed stop
function ncBefore(){for(const S of ncVids)if(S.video&&!S.video.paused&&S.video.readyState>=2&&vidFresh(S.video)){upload(S,S.video);dirty=true}}
function ncPaintAll(zoom){cpHdrOpen=cpHdr();ncTick++;ncPaint(zoom,false);for(const S of ncVids)if(S.tick!==ncTick){S.video?.pause();ncVids.delete(S)}ncThumbs()}
{const p=play;play=function(on){p(on);dirty=true}} // stopped: the videos inside stop too

// ---------- the small picture (timeline, Properties): the comp as it stood when you were last in it ----------
var ncThumbL=new Map(),ncThumbT=0,ncThumbStamp='',ncThumbWant=new Set(); // comp id -> a comp layer that is never on a timeline
function ncThumbs(){if(playing)return;const ids=layers.filter(ncIs).map(L=>L.comp);if(!ids.length)return;
  const stamp=[AppHistory.rev,compCur,ids,COMPS.reduce((n,c)=>n+c.data.layers.reduce((m,L)=>m+(L.srcVer||0),0),0)].join('|');
  if(stamp===ncThumbStamp)return;ncThumbStamp=stamp;clearTimeout(ncThumbT);ncThumbT=setTimeout(()=>{for(const id of new Set(layers.filter(ncIs).map(L=>L.comp)))ncThumb(id)},250)}
function ncThumb(id){const c=ncById(id);if(!c)return;const F=ncFields(c);if(c===COMPS[compCur])return;
  let L=ncThumbL.get(id);if(!L)ncThumbL.set(id,L={kind:'Comp',comp:id});const ver=L.srcVer;ncDraw(L,clamp(ncT(c),F.rs||0,ncEnd(F)),160/Math.max(F.w,F.h),true);
  if(L.srcVer!==ver||!L.src){const {w,h,fb}=ncInst.get(L).out,f=new Float32Array(w*h*4),px=new Uint8ClampedArray(w*h*4);gl.bindFramebuffer(gl.FRAMEBUFFER,fb);gl.readPixels(0,0,w,h,gl.RGBA,gl.FLOAT,f);gl.bindFramebuffer(gl.FRAMEBUFFER,null);
    for(let i=0;i<px.length;i+=4){const a=f[i+3];px[i+3]=a*255;if(a>0)for(let j=0;j<3;j++)px[i+j]=255*CP.enc(f[i+j]/a)}
    L.src=lyCanvas(w,h,null);L.src.getContext('2d').putImageData(new ImageData(px,w,h),0,0)}
  for(const o of layers)if(o.comp===id&&ncIs(o)&&o.src!==L.src){o.src=L.src;const t=tracks.querySelector(`.tl-bar[data-uid="${o.uid}"] .tl-th`);if(t)tlThumb(t,o);if(sel===o)drawThumb(o)}}

// ---------- into a comp ----------
function ncEnter(L){const c=ncOf(L);if(!c||c===COMPS[compCur])return false;npInto(L);return true}
var ncTap={uid:null,t:0}; // a clip pressed twice in the timeline
function ncClipTap(L){const now=performance.now(),two=L&&ncTap.uid===L.uid&&now-ncTap.t<400;ncTap={uid:two||!L?null:L.uid,t:now};return two&&ncEnter(L)}

// ---------- a comp removed in the media browser is gone from every comp it lies in ----------
function ncSet(c,list){if(c===COMPS[compCur]){layers.length=0;layers.push(...list)}else c.data.layers=list}
function ncDrop(ids){const jobs=[];
  for(const c of COMPS){const from=[...ncLayers(c)],gone=from.filter(L=>ncIs(L)&&ids.includes(L.comp));if(!gone.length)continue;
    const mods=[],free=()=>{for(const o of layers)if(o.parent&&!gone.includes(o)&&gone.some(L=>L.uid===o.parent)){const a=lyParState(o);lySetParent(o,null);o.parent=null;mods.push({L:o,from:a,to:lyParState(o)})}}; // children stay where they are
    if(c===COMPS[compCur])free();else ncSwap(c.data,from,c.data.T,null,free);
    jobs.push({c,mods,from,to:from.filter(L=>!gone.includes(L))})}
  if(!jobs.length)return;
  const run=k=>{for(const {c,mods,from,to} of jobs){for(const m of mods)applyState(m.L,m[k]);ncSet(c,k==='from'?from:to)}selSync();evalAll();panelBuild();dirty=true;tlRender(true)};
  run('to');AppHistory.push({label:'remove comp',run})}

// ---------- pre-compose: the selected layers become a comp of their own, in their place ----------
// Effects, keys and tracks go along, and the picture stays the same. The new comp is as long as the layers.
var ncPick=()=>layerTargets().filter(L=>!tlLocked(L));
// code and keys inside Nodes count in the comp's own time: with them the new comp keeps the old frame numbers
var ncTimed=L=>!!L.exp||(L.effects||[]).some(e=>e.effect==='effect_nodes');
function ncPrecompose(){const ts=ncPick();if(!ts.length)return;AppHistory.group('pre-compose',()=>{
  const cams=c3Bring(ts);
  const cur=COMPS[compCur],before=[...layers],sb=[...selSet],trk0=JSON.stringify(tlTrk),st=L=>({...stateOf(L),...lyParState(L)});
  const a=Math.min(...ts.map(L=>L.in)),b=Math.max(...ts.map(L=>L.out)),keep=ts.some(ncTimed),shift=keep?0:a,mods=[],note=L=>{const m={L,from:st(L)};mods.push(m);return m};
  const moved=ts.map(note),out=layers.filter(L=>!ts.includes(L)&&L.parent&&ts.some(o=>o.uid===L.parent)).map(note);
  for(const L of [...ts.filter(L=>L.parent&&!ts.some(o=>o.uid===L.parent)),...out.map(m=>m.L)]){lySetParent(L,null);L.parent=null} // no link across the border; it stays where it is
  const seen=ts.filter(L=>!tlHidden(L)),top=Math.max(...(seen.length?seen:ts).map(L=>L.track)),rows=[...new Set(ts.map(L=>L.track))].sort((x,y)=>x-y),trk={};
  rows.forEach((r,i)=>{if(tlTrk[r])trk[i]=JSON.parse(JSON.stringify(tlTrk[r]))});
  const blend=ts.length===1?ts[0].blend:'normal';if(ts.length===1)ts[0].blend='normal'; // alone, it mixes with what is below the comp now
  cams.forEach((L,i)=>{L.track=rows.length+i}); // copies of the cameras, on top
  for(const L of [...ts,...cams]){if(ts.includes(L))L.track=rows.indexOf(L.track);L.in-=shift;L.out-=shift;if(shift&&L.keys)for(const g in L.keys)for(const k of L.keys[g])k.f-=shift}
  // the comp, not opened
  const f={...compDefaults(),name:compFreeName(),rs:a-shift,re:b-shift-1},c={id:'c'+(compN=Math.max(compN,COMPS.length)+1),data:{fields:f,layers:[...before.filter(L=>ts.includes(L)),...cams],T:clamp(T-shift,a-shift,b-shift-1),trk}};
  c.mid=window.CreateMedia&&CreateMedia.addComp?CreateMedia.addComp({name:f.name,w:f.w,h:f.h,fps:f.fps,secs:(b-a)/f.fps}):undefined;
  COMPS.push(c);compListStep('new comp',[{c,i:COMPS.length-1}],[],cur,cur);
  mskMove(ts,f,shift);mskOrphan(ts); // masks (maskui.js)
  // the layer that shows it
  for(const L of ts){L.video?.pause();layers.splice(layers.indexOf(L),1)}
  let tr=top;if(!trackFree(tr,a,b,null)){tr++;for(const L of layers)if(L.track>=tr&&!out.some(m=>m.L===L))note(L);tlLift(tr,a,b)}
  const N=addLayer(f.name,lyCanvas(1,1,null),comp.w,comp.h,0,0);ncMark(N,c.id);Object.assign(N,{in:a,out:b,track:tr,blend});
  for(const m of mods)m.to=st(m.L);
  tlSort();selList([N]);pushStruct(before,sb,mods,'pre-compose',trk0);afterLayerEdit();vhCompSync()})}

COMMANDS.push({id:'layer.open_comp',name:'Open comp',aliases:['comp','composition','enter','nested','go into','precomp'],panels:['timeline','viewer','properties'],run:()=>ncEnter(sel)});
