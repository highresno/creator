// ---------- What you can set on a node to find your way: name, colour, width, small picture, drawing time ----------
// (Magnus 2026-12-23, thread "Match Effect Nodes to Geometry Nodes".) All of it is stored on the node (name, col, w, pic, time),
// drawn by the shell (nodeshell.js), and none of it changes the result: NG_LOOK is left out of ngKey (effectnodes.js).
var NG_LOOK=['name','col','w','h','label','pic','time'];
var ngLookPick=ok=>{const g=ngTarget()?.g;return g?ngPicked(g).filter(ok):[]};

// ---------- own name: double-click it, like every other name. The type's name comes back when the field is emptied ----------
InlineName.kind('node',{show:()=>ngFrame(),picked:ngNamesPicked,orig:id=>{const {x}=ngNamed(id,'nodes');return x&&ngSpec(x)?.label},get:id=>{const {x}=ngNamed(id,'nodes');return x?ngNodeName(x):null},
  set:(id,v)=>{const {g,x}=ngNamed(id,'nodes');if(!x)return;const name=v.trim(),own=name&&name!==ngSpec(x)?.label;if((x.name||'')===(own?name:''))return;
    ngEdit('rename node',()=>{if(own)x.name=name;else delete x.name})}});
var ngNameIn=(g,n)=>({within:n.type==='frame'?'#nodesHost':`.ng-node[data-id="${n.id}"]`});
var ngHasName=n=>!['in','out','reroute'].includes(n.type),ngCanName=n=>ngHasName(n)&&!n.group&&n.type!=='frame'; // a group's name is the group's own, a frame has a label
function ngRenameNode(n){const g=ngTarget()?.g;if(!g||!n)return;if(n.group)InlineName.open('graph',n.group,ngNameIn(g,n));else InlineName.open(n.type==='frame'?'frame':'node',g.id+'/'+n.id,ngNameIn(g,n))}
ngCmd('nodes.rename','Rename node…',['name','rename','label'],()=>ngRenameNode(ngLookPick(ngHasName)[0]));
// Expressions point at a node by its name, and at a graph by its name: both follow a rename (called with the layers' names in expr.js).
// A name two nodes share means the first of them, so then the id is written instead.
var ngExNames=new Map();
function ngExFollow(){
  const say=JSON.stringify,put=(s,fn,o,to)=>s.split(fn+'("'+o+'")').join(fn+'('+say(to)+')').split(fn+"('"+o+"')").join(fn+'('+say(to)+')');
  const jobs=[];
  for(const g of NG){const was=ngExNames.get(g.id),now=g.nodes.map(n=>[n.id,ngNodeName(n)]);
    if(was){if(was.name!==g.name)jobs.push([null,was.name,g.name]);
      const old=new Map(was.nodes);
      for(const [id,nw] of now){const o=old.get(id);if(o===undefined||o===nw||was.nodes.find(x=>x[1]===o)[0]!==id)continue;
        jobs.push([g,o,now.filter(x=>x[1]===nw).length>1?id:nw])}}
    ngExNames.set(g.id,{name:g.name,nodes:now})}
  if(!jobs.length)return;
  for(const M of [...layers,...exHolders()])if(M.exp)for(const k in M.exp){const s=M.exp[k].src;let n=s;
    for(const [g,o,to] of jobs){if(!g){n=put(n,'nodes',o,to);continue}
      if(M.ng===g.id)n=n.replace(/(\bnodes\((?:"[^"]*"|'[^']*')\)\.)?\bnode\((?:"[^"]*"|'[^']*')\)/g,(m,far)=>far?m:put(m,'node',o,to));
      n=n.replace(/\bnodes\((?:"[^"]*"|'[^']*')\)\.node\((?:"[^"]*"|'[^']*')\)/g,m=>m.startsWith('nodes('+say(g.name)+')')||m.startsWith("nodes('"+g.name+"')")?put(m,'node',o,to):m)}
    if(n!==s)exPut(M,k,{...M.exp[k],src:n})}}

// ---------- colour: the app's label colours and the one colour picker. Also on a frame ----------
function ngColorSet(list,c){ngEdit('label colour',()=>{for(const n of list)if(c)n.col=c;else delete n.col})}
function ngColorMenu(x,y){const g=ngTarget()?.g,list=ngLookPick(n=>n.type!=='reroute');if(!list.length)return;
  const cur=list.every(n=>n.col===list[0].col)?list[0].col:undefined;
  openMenu(x,y,labelItems(cur,c=>ngColorSet(list,c),()=>{const before=JSON.stringify(g);
    labelPick(cur,x,y,hex=>{for(const n of list)n.col=hex;ngDraw(true)},ok=>{if(!ok)Object.assign(g,JSON.parse(before));else ngRecord(g,before,'label colour');ngDraw(true)})}))}
var ngColorOn=(d,n)=>{if(n.col){d.classList.add('col');d.style.setProperty('--nc',labelCss(n.col))}return d};
ngCmd('nodes.label_colour','Node colour…',['color','colour','label','tag'],()=>ngColorMenu(...lastPtr));

// ---------- width: drag the edge. Every picked node gets the same width ----------
var NG_WIDTH=[120,640],ngCanWide=n=>!['in','frame','reroute'].includes(n.type);
// a type with long names starts wider
var NG_WIDE=['corner_pin','displace','lens_distortion','random','set_alpha'],ngOwnW=n=>NG_WIDE.includes(n.type)?ngToken('--node-w-wide'):NG_W;
function ngWidthGrip(d,n){if(!n.w&&NG_WIDE.includes(n.type))d.style.setProperty('--node-w','var(--node-w-wide)');if(n.w)d.style.setProperty('--node-w',n.w+'px');d.append(el('i','ng-wz'))}
function ngWidthDrag(ev,g){const z=ev.target.closest('.ng-wz');if(!z)return false;ev.preventDefault();
  const n=ngNode(g,z.closest('.ng-node').dataset.id);if(!n)return true;
  const list=ngSel.has(n.id)?ngPicked(g).filter(ngCanWide):[n],s0=JSON.stringify(g),w0=ngWOf(n),x0=ev.clientX;let moved=false;
  ngGesture(ev,g,e2=>{const dx=(e2.clientX-x0)/ngCam.z;if(!moved&&Math.abs(dx)<3)return;moved=true;
    const w=clamp(ngGrid(w0+dx),...NG_WIDTH);for(const o of list)if(w===ngOwnW(o))delete o.w;else o.w=w;ngDraw(true)},
    ok=>{if(!ok)Object.assign(g,JSON.parse(s0));else if(moved)ngRecord(g,s0,'node width');ngDraw(true)});
  return true}
ngCmd('nodes.reset_width','Reset node width',['width','size','wide','narrow','default'],()=>{const l=ngLookPick(n=>n.w&&ngCanWide(n));if(l.length)ngEdit('reset node width',()=>{for(const n of l)delete n.w})});

// ---------- small picture and drawing time: off until switched on for a node ----------
var ngCanPic=n=>!['out','frame','reroute'].includes(n.type);
ngCmd('nodes.picture','Picture on node',['preview','thumbnail','image','show','small'],()=>ngToggle('picture on node',ngCanPic,...ngFlag('pic')));
ngCmd('nodes.time','Time on node',['timing','milliseconds','ms','speed','slow','performance'],()=>{for(const n of ngLookPick(ngCanPic))ngTimeDrop(n.id);ngToggle('time on node',ngCanPic,...ngFlag('time'))});
// what the open graph wants: its nodes under the names they have once the groups are unpacked (nodegroups.js)
function ngLookWant(graph,key){
  if(!ngHost.isConnected||!ngView.clientWidth)return [];
  const g=ngTarget()?.g;if(!g||!g.nodes.some(n=>n[key])||ngRootTarget()?.g.id!==graph.id)return [];
  const at=ngPathIds().join('_');return g.nodes.filter(n=>n[key]&&!(key==='pic'&&n.fold)).map(n=>({n,at,id:(at?at+'_':'')+n.id,ref:ngOutRefs(g,n)[0]}))}
var ngIsPanelFx=e=>ngTarget()?.e===e||ngRootTarget()?.e===e;
// pictures: a hidden reroute after the node, so the graph itself draws it (ngExpanded)
var ngPicProbes=graph=>ngLookWant(graph,'pic').filter(x=>x.ref).map(x=>({at:x.at,node:{id:'pic~'+x.n.id,type:'reroute',x:0,y:0,values:{},inp:{in:x.ref},vin:{}}}));
FX_FS.ng_thumb='uniform sampler2D u_t;uniform vec2 u_px;'+NG_DISP+
  'void main(){vec4 a=vec4(0);for(int y=0;y<4;y++)for(int x=0;x<4;x++){vec4 c=texture(u_t,uv+(vec2(x,y)-1.5)*.25*u_px);a+=vec4(disp(c).rgb*c.a,c.a);}a/=16.;o=vec4(a.a>0.?clamp(a.rgb/a.a,0.,1.):vec3(0),clamp(a.a,0.,1.));}';
var NG_THUMB=256,ngThumbs=new Map(); // graph/node -> {cv, busy, again, rev, t}
function ngThumb(gid,id){const k=gid+'/'+id;let p=ngThumbs.get(k);if(!p){p={k,cv:el('canvas','ng-pic')};p.cv.width=NG_THUMB;p.cv.height=NG_THUMB*9/16;ngThumbs.set(k,p)}return p}
// The picture is made small on the graphics card and fetched when it is ready, so nothing waits for it
function ngThumbDraw(p,t,rev){
  if(p.rev===rev)return;p.rev=rev;
  if(!t){p.t=null;p.cv.getContext('2d').clearRect(0,0,p.cv.width,p.cv.height);return}
  const w=NG_THUMB,h=Math.max(16,Math.min(NG_THUMB*2,Math.round(w*t.h/t.w)));
  if(!p.t||p.t.h!==h){freeTarget(p.own);p.own=makeTarget(w,h,true)}p.t=p.own;
  pass('ng_thumb',p.t,{u_t:t.tex,u_px:[1/w,1/h]});ngThumbFetch(p)}
function ngThumbFetch(p){if(p.busy){p.again=true;return}
  const {w,h,fb}=p.t,b=gl.createBuffer();gl.bindFramebuffer(gl.FRAMEBUFFER,fb);gl.bindBuffer(gl.PIXEL_PACK_BUFFER,b);gl.bufferData(gl.PIXEL_PACK_BUFFER,w*h*4,gl.STREAM_READ);
  gl.readPixels(0,0,w,h,gl.RGBA,gl.UNSIGNED_BYTE,0);gl.bindBuffer(gl.PIXEL_PACK_BUFFER,null);
  const f=gl.fenceSync(gl.SYNC_GPU_COMMANDS_COMPLETE,0);gl.flush();p.busy=true;
  const poll=()=>{const s=gl.clientWaitSync(f,0,0);if(s===gl.TIMEOUT_EXPIRED){requestAnimationFrame(poll);return}
    gl.deleteSync(f);p.busy=false;const px=new Uint8ClampedArray(w*h*4);gl.bindBuffer(gl.PIXEL_PACK_BUFFER,b);gl.getBufferSubData(gl.PIXEL_PACK_BUFFER,0,px);gl.bindBuffer(gl.PIXEL_PACK_BUFFER,null);gl.deleteBuffer(b);
    if(p.cv.width!==w||p.cv.height!==h){p.cv.width=w;p.cv.height=h}p.cv.getContext('2d').putImageData(new ImageData(px,w,h),0,0);
    if(p.again){p.again=false;if(p.t)ngThumbFetch(p)}};
  requestAnimationFrame(poll)}
// after a graph is drawn (ngRender): the pictures the panel shows of it
function ngLookDrawn(e,g,ev,rev){
  if(FXR.tag||!ngIsPanelFx(e))return;
  const want=ngLookWant(ngOf(e),'pic'),gid=ngTarget().g.id;
  for(const x of want){const id=(x.at?x.at+'_':'')+'pic~'+x.n.id,t=ngNode(g,id)?ev(id):null;ngThumbDraw(ngThumb(gid,x.n.id),t,t?rev(t)+':'+t.w+'x'+t.h:'none')}
  const keep=new Set(want.map(x=>gid+'/'+x.n.id));for(const [k,p] of ngThumbs)if(!keep.has(k)&&!p.busy&&!p.cv.isConnected){freeTarget(p.own);ngThumbs.delete(k)}}

// Time = how long the graphics card needs for the node itself, without what goes into it, the last time it was drawn. A node
// that did not change is not drawn again, so its time stays. Measuring waits for the card before and after, only for these nodes.
var ngClock=null,ngTimes=new Map(),ngClockT=null; // e.uid|id -> ms
var ngTimeKey=(e,id)=>e.uid+'|'+id,ngTimeDrop=id=>{for(const k of [...ngTimes.keys()])if(k.endsWith('|'+id)||k.endsWith('_'+id))ngTimes.delete(k)};
function ngSync(){ngClockT=ngClockT||makeTarget(1,1,true);gl.bindFramebuffer(gl.FRAMEBUFFER,ngClockT.fb);gl.readPixels(0,0,1,1,gl.RGBA,gl.UNSIGNED_BYTE,new Uint8Array(4));return performance.now()}
function ngClockFor(e){if(FXR.tag||!ngIsPanelFx(e))return null;const ids=ngLookWant(ngOf(e),'time').map(x=>x.id);
  return ids.length?{e,ids,at:null,on:false,sum:new Map(),seen:new Set(),fresh:new Set(ids.filter(id=>!ngTimes.has(ngTimeKey(e,id))))}:null}
var ngClockIds=()=>ngClock&&!ngClock.on&&ngClock.at?ngClock.ids.filter(id=>ngClock.at===id||ngClock.at.startsWith(id+'_')||ngClock.zone?.includes(id)):[]; // a Repeat Output shows the time of all its rounds
var ngClockFresh=()=>!!ngClock&&ngClockIds().some(id=>ngClock.fresh.has(id)); // never measured: drawn once more, though it is kept
function ngClocked(draw){const ids=ngClockIds();if(!ids.length)return draw();
  const c=ngClock,a=ngSync();c.on=true;try{return draw()}finally{const b=ngSync(),d=ngSync();c.on=false;for(const id of ids)c.sum.set(id,(c.sum.get(id)||0)+Math.max(0,2*b-a-d))}}
function ngClockEnd(c){if(!c)return;
  for(const id of c.ids)if(c.sum.has(id))ngTimes.set(ngTimeKey(c.e,id),c.sum.get(id));else if(c.fresh.has(id)&&c.seen.has(id))ngTimes.set(ngTimeKey(c.e,id),0);
  ngTimeShow()}
var ngTimeText=ms=>ms==null?'':ms<.05?'< 0.1 ms':(ms<10?ms.toFixed(1):Math.round(ms))+' ms';
function ngTimeOf(n){const e=ngRootTarget()?.e,at=ngPathIds().join('_');if(!e)return '';const g=ngTarget().g,r=ngOutRefs(g,n)[0];
  return ngTimeText(r&&ngIsVal(ngOutKind(g,r))&&!ngTimes.has(ngTimeKey(e,(at?at+'_':'')+n.id))?0:ngTimes.get(ngTimeKey(e,(at?at+'_':'')+n.id)))}
function ngTimeShow(){const g=ngTarget()?.g;if(g)for(const s of ngWorld.querySelectorAll('.ng-ms')){const n=ngNode(g,s.parentElement.dataset.id);if(n)s.textContent=ngTimeOf(n)}}
// what a wish for a picture or a time adds to the effect's key: switching one on draws the graph once
var ngLookKey=(e,graph)=>ngIsPanelFx(e)?[ngLookWant(graph,'pic').map(x=>x.id),ngLookWant(graph,'time').map(x=>x.id)]:0;
// the shell asks for these (nodeshell.js)
function ngLookEl(d,hd,g,n){
  ngColorOn(d,n);if(ngCanWide(n))ngWidthGrip(d,n);
  if(n.time&&ngCanPic(n)){const s=el('span','ng-ms');s.textContent=ngTimeOf(n);d.append(s)}
  if(n.pic&&!n.fold&&ngCanPic(n))hd.after(ngThumb(g.id,n.id).cv)}
// the lines every node's right-click menu has
var ngLookMenu=n=>[...(ngCanName(n)&&!n.group?[{label:'Rename…',action:()=>ngRenameNode(n)},...InlineName.numberItem('node')]:[]),{cmd:'nodes.label_colour'},
  ...(ngCanPic(n)?[{cmd:'nodes.picture',label:n.pic?'Hide picture':'Show picture'},{cmd:'nodes.time',label:n.time?'Hide time':'Show time'}]:[]),...(n.w&&ngCanWide(n)?[{cmd:'nodes.reset_width'}]:[]),'sep'];

// ---------- Min / Max of an input stop where what it drives stops, also when it is wired after they were set ----------
function ngLimits(g){for(const x of g.inputs||[]){if(x.type!=='number'||!x.p?.own)continue;const [lo,hi]=ngInputLimit(g,x);
  const a=clamp(x.p.min,lo,hi),b=clamp(x.p.hardMax,lo,hi);if(a===x.p.min&&b===x.p.hardMax)continue;
  [x.p.min,x.p.hardMax]=b>a?[a,b]:[lo,hi];if(typeof x.def==='number')x.def=clamp(x.def,x.p.min,x.p.hardMax)}}
