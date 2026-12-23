// ---------- Nodes: media and other moments in time (Magnus 2026-12-22): Image, Time Offset ----------
// A PLAYER is a file open for one purpose: its texture, and for a video its own <video>, so one file can stand at several
// moments at once. Players follow the comp clock like the clips do (vidSync): stopped = on the exact frame, playing = in step.
var ngPlayers=new Map(),ngMedVer=0; // key -> {tex, srcVer, video, w, h, at, used}; ngMedVer goes up when any of them has a new picture
const NG_PLAYERS=24; // open at most, the longest unused close first
function ngPlayer(key,m){
  let p=ngPlayers.get(key);if(p&&p.url!==m.url){ngPlayerClose(key);p=null}
  if(!p){p={url:m.url,tex:null,srcVer:0,video:null,w:0,h:0};ngPlayers.set(key,p);
    mediaSource(m).then(s=>{if(ngPlayers.get(key)!==p)return releaseMedia(s);if(!s){p.failed=true;return}
      const put=()=>{if(!ngPlayers.has(key))return;p.tex??=makeTex();upload(p,s.video||s.src);ngMedVer++;dirty=true};
      Object.assign(p,{w:s.w,h:s.h,video:s.video||null});if(!s.video)return put();
      for(const t of ['loadeddata','seeked'])s.video.addEventListener(t,()=>{if(s.video.readyState>=2)put();ngPlayerSeek(p)});
      if(s.video.readyState>=2)put();ngPlayerSeek(p)});
    if(ngPlayers.size>NG_PLAYERS){const old=[...ngPlayers].filter(x=>x[1]!==p).sort((a,b)=>(a[1].used||0)-(b[1].used||0))[0];ngPlayerClose(old[0])}}
  p.used=performance.now();return p}
function ngPlayerClose(key){const p=ngPlayers.get(key);ngPlayers.delete(key);if(!p)return;if(p.video)releaseMedia({video:p.video});if(p.tex)gl.deleteTexture(p.tex)}
// put a video at t seconds. rate 1 = plays along while the comp plays
function ngPlayerAt(p,t,rate=1){const v=p.video,end=v&&isFinite(v.duration)?v.duration-.02:Infinity;p.at=Math.max(0,Math.min(end,t));if(!v)return;
  if(playing&&rate>.06&&rate<=16&&t>=0&&t<end){v.playbackRate=rate;if(v.paused)v.play().catch(()=>{});if(Math.abs(v.currentTime-p.at)>.25*Math.max(1,rate))v.currentTime=p.at}
  else{if(!v.paused)v.pause();ngPlayerSeek(p)}}
function ngPlayerSeek(p){const v=p.video;if(!v||p.at==null||!v.paused||v.seeking||v.readyState<1)return;if(Math.abs(v.currentTime-p.at)>.4/(comp.fps||25))v.currentTime=p.at} // one seek at a time; 'seeked' asks again
// before every paint: new video frames, and players nobody has asked for stop
{const f=ncBefore;ncBefore=function(){f();const now=performance.now();
  for(const p of ngPlayers.values()){const v=p.video;if(!v||v.paused)continue;if(!playing||now-p.used>500)v.pause();else if(v.readyState>=2&&vidFresh(v)){upload(p,v);ngMedVer++;dirty=true}}}}
// part of a graph's render key when it holds media or another moment in time
var ngTimedNode=n=>['image','time_offset'].includes(n.type);

// ---------- the media field: a searchable list, or drop a file from the Media Browser on it ----------
Object.assign(LABELS,{'param.im_src':'Media','param.im_fit':'Size','enum.im_fit.fit':'Fit','enum.im_fit.fill':'Fill','enum.im_fit.stretch':'Stretch','enum.im_fit.original':'Original','param.im_start':'Start','param.im_speed':'Speed','param.im_loop':'Loop','param.to_frames':'Offset'});
var ngMediaVal=m=>m&&{id:m.id,name:m.name,url:m.url,fid:m.fid,kind:m.kind,cp:m.cp},ngMediaOk=m=>m&&m.url&&['image','video'].includes(m.kind);
var ngMediaDropped=ev=>(ev.dataTransfer?.getData('text/x-create-media')||'').split(',').map(id=>window.CreateMedia?.item(id)).filter(ngMediaOk);
CONTROLS.media=function(ctx){const b=el('button','dd ng-lf');b.innerHTML=`<span></span>${ICON.chev}`;b.setAttribute('aria-label',ctx.label||'Media');
  const update=()=>{const v=ctx.get(),now=v&&window.CreateMedia?.item(v.id);b.firstChild.textContent=v?now?.name||v.name:'None'};
  b.addEventListener('click',()=>{const r=b.getBoundingClientRect();ngSearchMenu(r.left,r.bottom+4,r.width,'Search media',()=>[{label:'None',cur:!ctx.get(),act:()=>ctx.change(null)},
    ...(window.CreateMedia?.list()||[]).map(x=>CreateMedia.item(x.id)).filter(ngMediaOk).map(m=>({label:m.name,cur:ctx.get()?.id===m.id,act:()=>ctx.change(ngMediaVal(m))}))])});
  b.addEventListener('dragover',ev=>{if(!tlMediaDrag(ev))return;ev.preventDefault();ev.stopPropagation();b.classList.add('drop')});
  b.addEventListener('dragleave',()=>b.classList.remove('drop'));
  b.addEventListener('drop',ev=>{if(!tlMediaDrag(ev))return;ev.preventDefault();ev.stopPropagation();b.classList.remove('drop');const m=ngMediaDropped(ev)[0];if(m)ctx.change(ngMediaVal(m))});
  return {el:b,update}};

// ---------- Image: a picture or a video from Media, placed on the layer ----------
// A video starts at the start of the clip the graph sits on, from Start, and holds its last frame unless Loop is on.
FX_FS.ng_media='uniform sampler2D u_t;uniform vec4 u_m;void main(){vec2 q=(uv-.5)*u_m.xy+.5;vec2 e=clamp(min(q,1.-q)/max(fwidth(q),vec2(1e-6))+.5,0.,1.);vec4 c=texture(u_t,clamp(q,0.,1.));o=vec4(cpLin(c.rgb)*c.a,c.a)*e.x*e.y;}';
NODE_TYPES.image={label:'Image',ins:[],out:true,icon:'nodes.add_image',kind:()=>'image',
  params:n=>[{id:'im_src',type:'media',default:null},fxEnum('im_fit',['fit','fill','stretch','original']),
    ...(n?.values?.im_src?.kind==='video'?[{...fxNum('im_start',0,0,1e5,{step:.01,drag:.02,snap:.5,decimals:2}),unit:'s',one:true},{...fxPct('im_speed',100,0,1600),one:true},fxBool('im_loop',true)]:[])],
  draw:c=>{const v=c.val('im_src'),m=v&&{...v,url:MediaFiles.url(v)},L=FXR.host;if(!m?.url)return c.solid('none',[0,0,0,0]);
    const p=ngPlayer([ngHostKey(L),FXR.tag||'',c.n.id].join('|'),m);
    if(p.video){const rate=(+(c.val('im_speed')??100))/100,d=p.video.duration;let t=(+c.val('im_start')||0)+(T+.5-(L.in||0))/(comp.fps||25)*rate;if((c.val('im_loop')??true)&&isFinite(d)&&d>0)t=((t%d)+d)%d;ngPlayerAt(p,t,rate)}
    if(!p.tex)return c.solid('none',[0,0,0,0]);
    const fit=c.val('im_fit'),r=FXR.rect,W=L.w/(r[2]-r[0]),H=L.h/(r[3]-r[1]),k=fit==='original'?1:(fit==='fill'?Math.max:Math.min)(L.w/p.w,L.h/p.h),w=fit==='stretch'?L.w:p.w*k,h=fit==='stretch'?L.h:p.h*k;
    const as={cp:window.CreateMedia?.item(m.id)?.cp??m.cp,video:p.video}; // its colour profile, as on a layer
    return c.keep([m.url,p.srcVer,cpKey(as),w,h,W,H],d=>pass('ng_media',d,{u_t:p.tex,...cpUni(as),u_m:[W/w,H/h,0,0]}))}};
ngAddCmd('image',['media','video','file','picture','photo','footage','texture','logo']);
// media dropped on the board = Image nodes there
ngView.addEventListener('dragover',ev=>{if(!tlMediaDrag(ev)||!ngTarget())return;ev.preventDefault();ev.dataTransfer.dropEffect='move'});
ngView.addEventListener('drop',ev=>{if(!tlMediaDrag(ev)||!ngTarget())return;ev.preventDefault();ev.stopPropagation();const list=ngMediaDropped(ev);if(!list.length)return;const [x,y]=ngWorldAt(ev);
  ngEdit('add media',g=>{ngSel=new Set(list.map((m,i)=>{const n=ngNewNode(g,'image',Math.round(x)-24,Math.round(y)-14+i*160);n.values.im_src=ngMediaVal(m);for(const p of nodeParams(n))n.values[p.id]??=p.default;return n.id}))})});

// ---------- Time Offset: what comes in, as it is some frames earlier (-) or later (+) ----------
// Everything before the node is worked out again at that moment: keyframes in the graph and on the layer's effects, Scene
// Time, Grain, videos, the layer's own video or comp, and the effects above this one. Other layers (layer inputs) stay at now.
NODE_TYPES.time_offset={label:'Time Offset',ins:['in'],out:true,icon:'nodes.add_time_offset',params:()=>[{...ngMNum('to_frames',-5),step:1,snap:5,drag:.1,decimals:0,one:true}]};
ngAddCmd('time_offset',['delay','echo','frame','previous','earlier','later','shift time','frame hold']);
// run fn with the playhead at frame f: the keys of layer L and of the graphs are read there, and put back after
function ngAtFrame(L,f,fn){const was=T,back=[];
  for(const g in L.keys||{})for(const k of KGROUPS[g]||[])if(k in L)back.push([L,k,L[k]]);
  for(const e of L.effects||[])for(const k in e.values)back.push([e.values,k,e.values[k]]);
  for(const g of NG)for(const n of g.nodes)for(const k in n.keys)back.push([n.values,k,n.values[k]]);
  try{T=f;evalAnim(L,f);ngKeysEval(f);return fn()}finally{T=was;for(const [o,k,v] of back)o[k]=v}}
var ngShadows=new Map(); // comp layers at another moment: drawn before the next paint (a comp can not be drawn in the middle of an effect)
function ngShadow(key,L){let s=ngShadows.get(key);if(!s)ngShadows.set(key,s={L:{kind:'Comp',comp:null}});
  const f=ncIn(L,T,comp.fps);s.used=performance.now();if(s.frame!==f||s.L.comp!==L.comp){s.frame=f;s.L.comp=L.comp;s.L.w=L.w;s.L.h=L.h;s.stale=true;dirty=true}return s.L}
{const f=ncPaint;ncPaint=function(zoom,still){f(zoom,still);if(ncOn||still)return;const now=performance.now();
  for(const [k,s] of ngShadows){if(now-s.used>3e3&&!s.stale){ngShadows.delete(k);continue}
    const v=s.L.srcVer;if(ncOf(s.L))ncDraw(s.L,s.frame,Math.min(1,zoom),false);s.stale=false;if(s.L.srcVer!==v){ngMedVer++;dirty=true}}}}
// the picture that comes into effect e of the layer now rendering, at the present T: the source at that moment, through the effects above e
function ngInputAt(e,w,h,res,tag){const L=FXR.host,at=`ng_${ngHostKey(L)}_${e.uid}_${tag}`;let S=L;
  if(ncIs(L))S=ngShadow(at,L);
  else if(L.video){S=ngPlayer(at,{kind:'video',url:L.video.currentSrc||L.video.src});ngPlayerAt(S,sourceTime(L,T+.5,comp.fps||25))}
  if(!S.tex)S=L; // not ready yet: the picture now
  let cur=ngKept(at+'src',[S===L?0:1,S.srcVer,cpKey(L),w,h,FXR.layer],k=>{const d=target(k,w,h);pass('decode',d,{u_t:S.tex,...cpUni(ncIs(L)?S:L),u_rect:FXR.layer});return d});
  const list=FXR.list||[],was=[FXR.tag,FXR.root,FXR.rect,FXR.past];
  try{FXR.rect=FXR.layer;FXR.past=false;for(const [i,x] of list.slice(0,Math.max(0,list.indexOf(e))).entries()){FXR.tag=tag;FXR.root='@'+cur.rev;
    const from=cur;cur=ngKept(at+'fx'+i,[x.effect,x.values,from.rev,x.effect==='effect_nodes'?ngKey(x):fxTimed(x.effect,x.values)?T:0],k=>RENDERERS[x.effect](from,x,w,h,k,res))}}
  finally{[FXR.tag,FXR.root,FXR.rect,FXR.past]=was}
  return cur}
function ngOffset(e,n,off,w,h,res,tag){return ngAtFrame(FXR.host,T+off,()=>{const t=tag+n.id+'~',wasTag=FXR.tag,wasNow=ngNow;
  const g=ngExpanded(ngOf(e),true),inT=ngInputAt(e,w,h,res,t),W=ngWalk(e,g,inT,w,h,res,t,'@'+inT.rev),ref=ngNode(g,n.id)?.inp.in;
  try{FXR.tag=t;ngNow={e,g,ev:W.ev,rev:W.rev,zone:W.zone,tag:t};return ref?W.ev(ref):null}finally{FXR.tag=wasTag;ngNow=wasNow}})}
