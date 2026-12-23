// Clip a sampled noodle segment against the node body, including the header.
function ngCrossesBox(a,b,left,top,right,bottom){
  let start=0,end=1;
  for(const [axis,low,high] of [[0,left,right],[1,top,bottom]]){
    const d=b[axis]-a[axis];
    if(!d){
      if(a[axis]<low||a[axis]>high)return false;
      continue;
    }
    const u=(low-a[axis])/d,v=(high-a[axis])/d;
    start=Math.max(start,Math.min(u,v));
    end=Math.min(end,Math.max(u,v));
    if(start>end)return false;
  }
  return true;
}
function ngPlacementHit(g,n,p,source){
  const pad=6/ngCam.z,w=ngWOf(n),h=ngHOf(n);
  let best=null,distance=Infinity;
  for(const link of ngLinks){
    if(link.to===n.id||ngRef(link.from)[0]===n.id)continue;
    if(source){
      if(link.from!==source||!ngBranchOutput(g,n,source))continue;
    }else if(!ngFits(g,n,link))continue;
    for(let i=1;i<link.pts.length;i++){
      const a=link.pts[i-1],b=link.pts[i],d=ngSegDist(p,a,b);
      if(d>=distance)continue;
      if(d>28/ngCam.z&&!ngCrossesBox(a,b,n.x-pad,n.y-pad,n.x+w+pad,n.y+h+pad))continue;
      distance=d;best=link;
    }
  }
  return best;
}
function ngBranchOutput(g,n,source){
  const kind=ngOutKind(g,source);
  if(n.group){
    const port=ngOutsOf(ngById(n.group)).find(p=>p.kind===kind);
    return port&&n.id+':'+port.id;
  }
  return ngOutRefs(g,n).find(ref=>ngKindNear(ngOutKind(g,ref),kind))||null;
}
// Shift bypasses only the stream passing through the node. Parameter drivers
// stay with the node. Never guess between two image inputs or two outputs.
function ngSpliceOut(g,n){
  if(['in','out','frame'].includes(n.type)||ngZoneType(n))return false;
  const uses=[];
  ngEachWire(g.nodes,(other,map,key,ref)=>{
    if(ngRef(ref)[0]===n.id)uses.push({map,key,ref});
  });
  if(!uses.length||new Set(uses.map(u=>u.ref)).size!==1)return false;
  const kind=ngOutKind(g,uses[0].ref);
  const candidates=[];
  for(const map of [n.inp,n.vin]){
    for(const [key,ref] of Object.entries(map)){
      if(ngOutKind(g,ref)===kind)candidates.push({map,key,ref});
    }
  }
  if(candidates.length!==1)return false;
  const {map,key,ref}=candidates[0];
  // A secondary number driver must not become the new primary Math input.
  if(n.type==='math'&&map===n.vin&&key!=='math_a')return false;
  for(const use of uses)use.map[use.key]=ref;
  delete map[key];
  return true;
}
function ngClearPreview(){
  ngHot?.path.classList.remove('hot');
  ngHot=null;
  for(const el of ngWorld.querySelectorAll('.ng-place-ghost'))el.remove();
}
// Preview and commit use exactly the same insertion and downstream spacing.
function ngPlacementPreview(g,n,point,source){
  const hit=n&&ngPlacementHit(g,n,point,source);
  if(!hit){ngClearPreview();return}
  const signature=[n.x,n.y,hit.to,hit.kind,hit.k].join('/');
  if(ngHot===hit&&hit.previewKey===signature)return;
  ngClearPreview();
  ngHot=hit;hit.previewKey=signature;hit.path.classList.add('hot');
  // Insertion only writes coordinates and link maps. Keep large effect
  // values shared while previewing, including curves and gradients.
  const draft={...g,nodes:g.nodes.map(o=>({...o,inp:{...o.inp},vin:{...o.vin}}))};
  ngInsert(draft,ngNode(draft,n.id),hit,source);
  for(const [index,moved] of draft.nodes.entries()){
    const old=g.nodes[index];
    if(old.x===moved.x&&old.y===moved.y)continue;
    const ghost=el('div','ng-place-ghost');
    Object.assign(ghost.style,{left:moved.x+'px',top:moved.y+'px',
      width:ngWOf(old)+'px',height:ngHOf(old)+'px'});
    ghost.textContent=ngSpec(moved)?.label||'';
    ngWorld.append(ghost);
  }
}
function ngGrabSelected(){
  const g=ngTarget()?.g;
  if(!g||ngDragging)return;
  const ids=new Set(ngSel);
  for(const f of g.nodes.filter(n=>ids.has(n.id)&&n.type==='frame'))
    for(const kid of ngFrameKids(g,f))ids.add(kid.id);
  if(g.nodes.some(n=>ids.has(n.id)))ngPlace(g,{ids});
}
function ngGrabNew(g,type,num){
  ngPlace(g,{create:(draft,[x,y])=>{
    const n=ngNewNode(draft,type,x-24,y-14);
    const main=EFFECTS[type]?.main,p=main&&nodeParams(n).find(q=>q.id===main);
    if(p&&num!=null)n.values[p.id]=clamp(num,p.min,p.hardMax);
    return n;
  }});
}
// Keep all edits, including auto-exposed inputs and new IDs, off the live
// project until confirmation. Rebuild the draft only when Shift changes mode.
function ngPlace(g,{create,ids,source,label}){
  if(ngDragging)return;
  const graphs=new Set(NG); // a new group joins the project only when it is placed
  const before=JSON.stringify(g),selection=new Set(ngSel),picked=ngPickedInput;
  const [x,y]=lastPtr,origin=ngWorldAt({clientX:x,clientY:y});
  let draft,moving,one,apply,splice=false,canInsert=false;
  let pointer={clientX:x,clientY:y};
  const ctl=new AbortController(),options={capture:true,signal:ctl.signal};
  function prepare(shift){
    ngClearPreview();
    draft=structuredClone(g);
    if(create){
      const made=[create(draft,origin)].flat();
      if(!made.length){finish(false);return}
      ids=new Set(made.map(n=>n.id));ngSel=new Set(ids);
    }
    moving=draft.nodes.filter(n=>ids.has(n.id));
    one=moving.length===1?moving[0]:null;
    splice=shift;
    canInsert=!!one&&(!!source||ngCanInsert(draft,one));
    if(shift&&one&&!canInsert){
      canInsert=ngSpliceOut(draft,one);
      if(!canInsert)toast('Keep links: moving requires one clear input and output');
    }
    ngDraw(true,draft);
    apply=ngMovePlan(moving[0],moving);
  }
  function move(e){
    pointer=e;
    const shift=!!(!create&&e.shiftKey&&!e.altKey);
    if(shift!==splice)prepare(shift);
    apply((e.clientX-x)/ngCam.z,(e.clientY-y)/ngCam.z);
    ngPlacementPreview(draft,canInsert&&!e.altKey?one:null,ngWorldAt(e),source);
  }
  function finish(ok){
    if(ctl.signal.aborted)return;
    ctl.abort();opCancel=null;ngDragging=false;
    const hit=ngHot;
    ngClearPreview();
    if(ok&&ngTarget()?.g===g&&JSON.stringify(g)===before){
      if(hit)ngInsert(draft,one,hit,source);
      Object.assign(g,draft);
      const name=label||(hit?'insert node':create?'add node':'move nodes'),made=NG.filter(x=>create&&!graphs.has(x));
      AppHistory.group(name,()=>{
        for(const child of made){NG.splice(NG.indexOf(child),1);ngLib(name,child)} // a new group = part of the same step
        ngRecord(g,before,name);
      });
      dirty=true;panelBuild();
    }else{
      for(const child of NG.filter(x=>create&&!graphs.has(x)))NG.splice(NG.indexOf(child),1);
      ngSel=selection;ngPickedInput=picked;
    }
    ngDraw(true);
  }
  ngDragging=true;opCancel=()=>finish(false);
  try{prepare(false);if(ctl.signal.aborted)return;move(pointer)}
  catch(error){finish(false);throw error}
  addEventListener('pointermove',move,options);
  addEventListener('pointerdown',e=>{
    e.preventDefault();e.stopImmediatePropagation();
    if(e.button===2){ngEatMenu=true;setTimeout(()=>{ngEatMenu=false},400)}
    if(e.button===0)move(e);
    finish(e.button===0);
  },options);
  function key(e){
    if(e.key==='Alt'||e.key==='Shift'){
      move({clientX:pointer.clientX,clientY:pointer.clientY,shiftKey:e.shiftKey,altKey:e.altKey});
    }
    if(e.type!=='keydown')return;
    e.preventDefault();e.stopImmediatePropagation();
    if(e.key==='Escape'||e.key==='Enter')finish(e.key==='Enter');
  }
  addEventListener('keydown',key,options);
  addEventListener('keyup',key,options);
  addEventListener('pointercancel',opCancel,options);
  addEventListener('blur',opCancel,options);
}
