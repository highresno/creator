// Geometry is in graph coordinates. Pick tolerances stay in screen pixels.
const NG_GRID=16;
const ngGrid=value=>Math.round(value/NG_GRID)*NG_GRID;
const ngGridUp=value=>Math.ceil(value/NG_GRID)*NG_GRID;
const ngOrigin=(type,value)=>type==='reroute'?ngGrid(value+7)-7:ngGrid(value);

function ngGridPaint(){
  const pitch=NG_GRID*ngCam.z*(ngCam.z<0.5?4:ngCam.z<0.85?2:1);
  ngView.style.backgroundSize=pitch+'px '+pitch+'px';
  ngView.style.backgroundPosition=(ngCam.x-pitch/2)+'px '+(ngCam.y-pitch/2)+'px';
}

// SVG and knife/hover sampling use the same control points.
function ngRoute(a,b){
  const dx=b[0]-a[0],dy=b[1]-a[1];
  if(dx>=0 && Math.abs(dy)<0.25){
    return {path:'M'+a+' L'+b,points:[a,b]};
  }
  const reach=dx>=0?Math.min(dx*0.48,160):Math.min(200,48-dx*0.35);
  const points=[a];
  let path='M'+a;
  function bend(end,startHandle,endHandle){
    const start=points.at(-1);
    const p=[start[0]+startHandle,start[1]],q=[end[0]-endHandle,end[1]];
    path+=' C'+p+' '+q+' '+end;
    for(let i=1;i<=24;i++){
      const t=i/24,u=1-t;
      points.push([0,1].map(k=>u*u*u*start[k]+3*u*u*t*p[k]+3*u*t*t*q[k]+t*t*t*end[k]));
    }
  }
  if(dx<0 && Math.abs(dy)<48){
    // A cable returning to the left must not fold over itself.
    const middle=[(a[0]+b[0])/2,Math.max(a[1],b[1])+64];
    bend(middle,reach,-reach);
    bend(b,-reach,reach);
  }else bend(b,reach,reach);
  return {path,points};
}

function ngPortOffset(node,kind,name){
  const element=ngEl(node);
  if(!element)return 0;
  const socket=element.querySelector('.ng-sock[data-k="'+kind+'"][data-n="'+name+'"]');
  if(!socket)return 0;
  const rect=socket.getBoundingClientRect();
  return (rect.top+rect.height/2-element.getBoundingClientRect().top)/ngCam.z;
}
function ngFeedY(graph,ref,target,kind,key){
  const source=ngRefNode(graph,ref);
  const socket=ngRef(ref)[1];
  return source.y+ngPortOffset(source,'out',socket)-ngPortOffset(target,kind,key);
}

// Cache the current socket positions once at pickup. Move the selection as
// one rigid group, prioritising a straight connected cable over the dot grid.
function ngMovePlan(anchor,nodes){
  const selected=new Set(nodes.map(node=>node.id));
  const origin=nodes.map(node=>[node.x,node.y]);
  const index=nodes.indexOf(anchor);
  // Magnus: the main image stream is straight. A link between two header sockets (image out -> first image in)
  // pulls harder (18 screen px) than a value or side link (10 px), and wins when both are in reach.
  const align=[];
  const onHead=(id,kind,name)=>!!ngEl({id})?.querySelector?.('.ng-hd>.ng-sock[data-k="'+kind+'"][data-n="'+name+'"]');
  for(const link of ngLinks){
    const left=selected.has(ngRef(link.from)[0]),right=selected.has(link.to);
    link.moveFrom=left;
    link.moveTo=right;
    if(left!==right){
      const a=link.points[0],b=link.points.at(-1);
      const [from,port]=ngRef(link.from);
      const main=!link.path?.classList?.contains('val')&&onHead(from,'out',port)&&onHead(link.to,link.kind,link.k);
      align.push({d:left?b[1]-a[1]:a[1]-b[1],main});
    }
  }
  return (dx,dy)=>{
    const [x,y]=origin[index];
    const shiftX=ngOrigin(anchor.type,x+dx)-x;
    let shiftY=ngOrigin(anchor.type,y+dy)-y;
    let snapped=false;
    for(const main of [true,false]){
      let distance=main?18/ngCam.z:Math.min(NG_GRID,10/ngCam.z);
      for(const candidate of align){
        if(candidate.main!==main||Math.abs(candidate.d-dy)>=distance)continue;
        shiftY=candidate.d;distance=Math.abs(candidate.d-dy);snapped=true;
      }
      if(snapped)break;
    }
    nodes.forEach((node,i)=>{
      node.x=origin[i][0]+shiftX;
      node.y=origin[i][1]+shiftY;
      const element=ngEl(node);
      element.style.left=node.x+'px';
      element.style.top=node.y+'px';
    });
    for(const link of ngLinks){
      if(!link.moveFrom&&!link.moveTo)continue;
      const shift=point=>[point[0]+shiftX,point[1]+shiftY];
      const a=link.points[0],b=link.points.at(-1);
      const route=ngRoute(link.moveFrom?shift(a):a,link.moveTo?shift(b):b);
      link.path.setAttribute('d',route.path);
      link.pts=route.points;
    }
    ngZoneBoxes();
  };
}

let ngDragging=false;
function ngGesture(event,graph,move,finish){
  const controller=new AbortController();
  const options={capture:true,signal:controller.signal};
  const stop=(ok,ev)=>{
    controller.abort();
    opCancel=null;
    ngDragging=false;
    finish(ok&&ngTarget()?.g===graph,ev);
  };
  ngDragging=true;
  opCancel=()=>stop(false);
  addEventListener('pointermove',ev=>{
    if(ev.pointerId===event.pointerId)move(ev);
  },options);
  addEventListener('pointerup',ev=>{
    if(ev.pointerId===event.pointerId)stop(true,ev);
  },options);
  addEventListener('pointercancel',()=>stop(false),options);
  addEventListener('blur',()=>stop(false),options);
  addEventListener('keydown',ev=>{
    if(ev.key==='Escape'){
      ev.preventDefault();
      ev.stopImmediatePropagation();
      stop(false);
    }
  },options);
}

function ngSnapSocket(event,graph,accept){
  const bounds=ngView.getBoundingClientRect();
  if(event.clientX<bounds.left||event.clientX>bounds.right||
     event.clientY<bounds.top||event.clientY>bounds.bottom)return null;
  let best=null,distance=15;
  for(const socket of ngWorld.querySelectorAll('.ng-sock')){
    const rect=socket.getBoundingClientRect();
    if(!rect.width)continue;
    const d=Math.hypot(event.clientX-rect.left-rect.width/2,event.clientY-rect.top-rect.height/2);
    if(d>=distance)continue;
    const node=ngNode(graph,socket.closest('[data-id]').dataset.id);
    if(!node||!accept(node,socket.dataset))continue;
    distance=d;
    best={socket,node,point:ngSockPos(node,socket.dataset.k,socket.dataset.n)};
  }
  return best;
}

function ngRerouteAt(graph,link,point){
  const target=ngNode(graph,link.to);
  const map=link.kind==='v'?target.vin:target.inp;
  if(map[link.k]!==link.from)return;
  const node=ngNewNode(graph,'reroute',point[0]-7,point[1]-7);
  node.inp.in=link.from;
  const start=link.pts[0],end=link.pts.at(-1);
  const nearest=Math.abs(start[1]-point[1])<Math.abs(end[1]-point[1])?start:end;
  if(Math.abs(nearest[1]-point[1])*ngCam.z<=10)node.y=nearest[1]-7;
  map[link.k]=node.id;
  ngSel.add(node.id);
}

// There is ONE Inputs node, placed as often as you like (Magnus): the layer's picture and every input. What a copy hides is
// its own: compact = only what is linked, onlyInput = also that input ('src' = the picture). A connected outlet stays visible even after undo or relinking.
function ngVisibleInputs(graph,node){
  const connected=new Set();
  for(const target of graph.nodes){
    for(const ref of ngRefs(target)){
      const [id,socket]=ngRef(ref);
      if(id===node.id)connected.add(socket);
    }
  }
  return graph.inputs.filter(input=>connected.has(input.id)||
    (!node.compact && (!node.onlyInput||input.id===node.onlyInput)));
}
// the picture on the header. A group has none: its pictures are inputs
function ngPicShown(graph,node){
  return !graph.outputs&&(!ngTidyInputs(node)||node.onlyInput==='src'||graph.nodes.some(n=>ngRefs(n).includes(node.id)));
}
function ngInputView(graph,input,x,y){
  const node=ngNewNode(graph,'in',x,y);
  if(input)node.onlyInput=input.id;
  ngSel=new Set([node.id]);
  return node;
}
var ngTidyInputs=node=>!!(node.compact||node.onlyInput); // an Inputs node that does not show every input
function ngTidyInputsSet(node,on){if(on)node.compact=true;else{delete node.compact;delete node.onlyInput}}
function ngInputMenu(node){
  return [
    {label:'Duplicate Inputs',action:()=>ngEdit('duplicate inputs',graph=>{
      const copy=ngInputView(graph,null,node.x+ngWOf(node)+48,node.y);
      for(const key of ['onlyInput','compact'])if(node[key])copy[key]=node[key];
    })},
    {label:ngTidyInputs(node)?'Show all inputs':'Hide unused inputs',
      action:()=>ngEdit('change visible inputs',()=>ngTidyInputsSet(node,!ngTidyInputs(node)))}
  ];
}

function ngBoxSelect(event,graph){
  event.preventDefault();
  const start=ngWorldAt(event);
  const previous=new Set(ngSel);
  const keep=event.ctrlKey||event.shiftKey;
  const box=el('div','ng-selection');
  const candidates=graph.nodes.filter(n=>n.type!=='frame').map(node=>({
    node,element:ngEl(node),width:ngWOf(node),height:ngHOf(node)
  }));
  ngSel=keep?new Set(previous):new Set();
  ngGesture(event,graph,current=>{
    const point=ngWorldAt(current);
    const left=Math.min(start[0],point[0]),right=Math.max(start[0],point[0]);
    const top=Math.min(start[1],point[1]),bottom=Math.max(start[1],point[1]);
    if(!box.isConnected)ngWorld.append(box);
    Object.assign(box.style,{left:left+'px',top:top+'px',width:(right-left)+'px',height:(bottom-top)+'px'});
    ngSel=keep?new Set(previous):new Set();
    for(const {node,element,width,height} of candidates){
      if(node.x<=right&&node.x+width>=left&&node.y<=bottom&&node.y+height>=top)ngSel.add(node.id);
      element?.classList.toggle('sel',ngSel.has(node.id));
    }
  },ok=>{
    box.remove();
    if(!ok)ngSel=previous;
    ngDraw(true);
  });
}
