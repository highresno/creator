// ---------- Repeat: everything between two nodes is done over and over, like Blender's repeat zone (Magnus 2026-12-23) ----------
// Repeat Input (repeat_in) and Repeat Output (repeat_out) are a pair. What reaches the end of a round is what the next round
// starts with. Iterations is an ordinary value: it takes keyframes, a link, a driver. Iteration = the number of the round, from 0.
//   n.items = [{id, name, kind}]   what goes round: 'image', 'value:number', 'value:bool', 'value:color'. The same list on both.
//   end.inp.zone = the start       the pair is a wire that is not drawn, so copying, grouping and "what comes before" just work.
// The body is what lies between: it comes after the start and before the end. A link from outside into the body is allowed and
// is the same in every round.
// HOW IT IS DRAWN: a round is the same walk through the graph (ngWalk) with its own memory. Two rounds share two sets of
// pictures, turn by turn, so 100 rounds take no more graphics memory than 2. The result is kept until something in it changes.
var ngZoneType=n=>n?.type==='repeat_in'||n?.type==='repeat_out',ZONE_ITEM=[{id:'s1',name:'Image',kind:'image'}];
var ngZoneItems=n=>n?.items||ZONE_ITEM;
var ngZoneStart=(g,end)=>end?.inp?.zone?ngRefNode(g,end.inp.zone):null;
var ngZoneEnd=(g,start)=>g.nodes.find(n=>n.type==='repeat_out'&&n.inp.zone&&ngRef(n.inp.zone)[0]===start.id);
var ngZoneMate=(g,n)=>n.type==='repeat_in'?ngZoneEnd(g,n):n.type==='repeat_out'?ngZoneStart(g,n):null;
var ngZoneParam=x=>({...(x.kind==='value:color'?ngColor(x.id,'#FFFFFF'):x.kind==='value:bool'?ngBool(x.id,false):ngMNum(x.id,0)),ngName:x.name}); // tokens-ok: content colour
var ngZoneBody=(g,end,start)=>{const down=ngDownstream(g,start);return new Set([...ngUp(g,end)].filter(n=>n!==start&&down.has(n)).map(n=>n.id))};
// every zone of a graph, the widest first: {end, start, body}
var ngZonesOf=g=>g.nodes.filter(n=>n.type==='repeat_out').map(end=>({end,start:ngZoneStart(g,end)})).filter(z=>z.start).map(z=>({...z,body:ngZoneBody(g,z.end,z.start)})).sort((a,b)=>b.body.size-a.body.size);

// ---------- what is in the list ----------
function ngZoneEditItems(g,n,fn){const list=structuredClone(ngZoneItems(n)),next=fn(list)||list;for(const x of [n,ngZoneMate(g,n)])if(x)x.items=structuredClone(next)}
function ngZoneAdd(g,n,kind,name){
  if(!['image','value:bool','value:color'].includes(kind))kind=kind==='any'?'image':'value:number';
  const list=ngZoneItems(n),base=name||(kind==='image'?'Image':'Value');let i=1,label=base,k=1;
  while(list.some(x=>x.id==='s'+i))i++;while(list.some(x=>x.name===label))label=base+' '+(++k);
  const item={id:'s'+i,name:label,kind};ngZoneEditItems(g,n,l=>{l.push(item)});
  if(kind!=='image')for(const x of [n,ngZoneMate(g,n)])if(x)x.values[item.id]=ngZoneParam(item).default;
  return item}
function ngZoneDrop(n,id){ngEdit('delete from Repeat',g=>{const both=[n,ngZoneMate(g,n)].filter(Boolean);ngZoneEditItems(g,n,l=>l.filter(x=>x.id!==id));
  for(const x of both)for(const o of [x.values,x.vin,x.inp,x.keys||{}])delete o[id];
  ngEachWire(g.nodes,(o,map,key,ref)=>{if(both.some(x=>ref===x.id+':'+id))delete map[key]})})}
function ngZoneMove(n,id,by){ngEdit('move in Repeat',g=>ngZoneEditItems(g,n,l=>{const i=l.findIndex(x=>x.id===id);l.splice(i+by,0,...l.splice(i,1))}))}
var ngZoneAt=id=>{const [gid,nid,x]=id.split('/'),g=ngById(gid),n=ngNode(g,nid);return {g,n,x:n&&ngZoneItems(n).find(o=>o.id===x)}};
InlineName.kind('zoneitem',{get:id=>ngZoneAt(id).x?.name??null,set:(id,v)=>{const {n,x}=ngZoneAt(id);if(x)ngEdit('rename in Repeat',g=>ngZoneEditItems(g,n,l=>{l.find(o=>o.id===x.id).name=v}))}});
var ngZoneMark=(n,x)=>{const g=ngGraphOfNode(n);return g&&['zoneitem',g.id+'/'+n.id+'/'+x.id]};
var ngZoneLines=(n,id)=>{const list=ngZoneItems(n),i=list.findIndex(x=>x.id===id),m=i>=0&&ngZoneMark(n,list[i]);if(!m)return [];
  return [{label:'Rename…',action:()=>InlineName.open(...m,{within:`.ng-node[data-id="${n.id}"]`,at:lastPtr,spot:true})},{label:'Move up',disabled:!i,action:()=>ngZoneMove(n,id,-1)},{label:'Move down',disabled:i===list.length-1,action:()=>ngZoneMove(n,id,1)},
    {label:'Delete '+list[i].name,disabled:list.length<2,action:()=>ngZoneDrop(n,id)}]};
{const ins=n=>ngZoneItems(n).filter(x=>x.kind==='image'),vals=n=>ngZoneItems(n).filter(x=>x.kind!=='image').map(x=>({...ngZoneParam(x),mark:ngZoneMark(n,x)||undefined,menu:()=>ngZoneLines(n,x.id)}));
  const spec=(label,icon,params,outs)=>{const T={label,icon,ins:[],out:false,zone:true,params,outs:n=>[...ngZoneItems(n).map(({id,name})=>({id,name})),...outs],
    kind:(g,n,s)=>s==='out'?'zone':s==='index'?'value:number':ngZoneItems(n).find(x=>x.id===s)?.kind||'any'};
    T.spec=n=>({...T,ins:ins(n).map(x=>x.id),inLabel:Object.fromEntries(ins(n).map(x=>[x.id,x.name])),grow:true,mark:id=>{const x=ngZoneItems(n).find(x=>x.id===id);return x&&ngZoneMark(n,x)}});return T};
  NODE_TYPES.repeat_in=spec('Repeat Input','nodes.add_repeat',n=>[fxcNum('rep_count',3,{min:0,hardMax:1000,step:1,snap:1,drag:.05,decimals:0}),...vals(n)],[{id:'index',name:'Iteration'}]);
  NODE_TYPES.repeat_out=spec('Repeat Output','nodes.add_repeat',vals,[])}
LABELS['param.rep_count']='Iterations';
function ngZoneNew(g,x,y,kind='image'){const s=ngNewNode(g,'repeat_in',x,y),e=ngNewNode(g,'repeat_out',x+NG_W+160,y),name=kind==='image'?'Image':'Value';
  s.items=[{id:'s1',name,kind}];e.items=structuredClone(s.items);e.inp.zone=s.id;(kind==='image'?e.inp:e.vin).s1=s.id+':s1';
  if(kind!=='image')for(const n of [s,e])n.values.s1=ngZoneParam(s.items[0]).default;return [s,e]}
var ngZoneKind=k=>['image','any'].includes(k)?'image':['value:bool','value:color'].includes(k)?k:'value:number';
NG_ALIASES.repeat=['loop','iterate','iterations','for','zone','again','copies','echo'];
ngCmd('nodes.add_repeat','Add Repeat',NG_ALIASES.repeat,()=>{const t=ngTarget();if(!t)return toast('No Nodes');const r=ngView.getBoundingClientRect(),[x,y]=lastPtr;
  if(ngView.isConnected&&r.width&&x>=r.left&&x<=r.right&&y>=r.top&&y<=r.bottom){ngPlace(t.g,{label:'add Repeat',create:(d,[x,y])=>ngZoneNew(d,x-24,y-14)});return}
  const [px,py]=ngWorldAt({clientX:r.left+r.width/2-ngToken('--node-w')*ngCam.z,clientY:r.top+r.height/3});ngEdit('add Repeat',g=>{ngSel=new Set(ngZoneNew(g,ngGrid(px),ngGrid(py)).map(n=>n.id))})});
// the pair goes together: copied, grouped and deleted as one
function ngZonePairs(g,list){const out=new Set(list);for(const n of list){const m=ngZoneMate(g,n);if(m)out.add(m)}return [...out]}
// taken away: what was between stays, once
function ngZoneDissolve(g,end){const start=ngZoneStart(g,end);if(!start)return;
  for(const n of [start,end]){for(const x of ngZoneItems(n)){const img=x.kind==='image',from=(img?n.inp:n.vin)[x.id];
    ngEachWire(g.nodes,(o,map,key,ref)=>{if(ref!==n.id+':'+x.id)return;if(from)map[key]=from;else{delete map[key];if(!img&&map===o.vin){const p=nodeParams(o).find(p=>p.id===key);if(p)o.values[key]=ngConv(n.values[x.id],p)}}})}}}

// ---------- numbers ----------
var ngRounds=new Map(); // start id -> {i, vals, last}: the round being worked out now
var ngMidRound=()=>{for(const r of ngRounds.values())if(!r.last)return true;return false};
var ngZoneCount=(e,g,start)=>Math.max(0,Math.min(1000,Math.round(+ngVal(e,start,'rep_count',g)||0)));
var ngZoneOff=(g,z)=>kmNgBypass(g,z.start)||kmNgBypass(g,z.end);
function ngRoundDo(id,r,fn){const was=ngRounds.get(id);ngRounds.set(id,r);try{return fn()}finally{if(was)ngRounds.set(id,was);else ngRounds.delete(id)}}
var ngZoneVals=(e,g,n)=>Object.fromEntries(ngZoneItems(n).filter(x=>x.kind!=='image').map(x=>[x.id,ngVal(e,n,x.id,g)]));
function ngZoneValOf(e,g,n,sock){
  if(n.type==='repeat_in'){const r=ngRounds.get(n.id);return sock==='index'?r?r.i:0:r?r.vals[sock]:ngVal(e,n,sock,g)}
  if(ngNow?.g===g&&ngNow.zone){const z=ngNow.zone(n);if(z)return z.vals[sock]}
  const start=ngZoneStart(g,n);if(!start)return ngVal(e,n,sock,g);
  let vals=ngZoneVals(e,g,start);const N=ngZoneOff(g,{start,end:n})?0:ngZoneCount(e,g,start);
  for(let i=0;i<N;i++)vals=ngRoundDo(start.id,{i,vals,last:i===N-1},()=>ngZoneVals(e,g,n));
  return vals[sock]}

// ---------- pictures ----------
var ngZoneKeep=new Map(); // name -> {key, states:[[item, picture, version]], vals, prev, round}
// o = the walk it runs in (ngWalk): {e, g, end, sfx, ev, rev, name, sub(zone, states, sfx)}. Returns {states: Map item -> picture, vals, at(ref) = a picture in the last round}
function ngZoneRun(o){
  const {e,g,end,ev,rev}=o,start=ngZoneStart(g,end),imgs=ngZoneItems(end).filter(x=>x.kind==='image'),first=n=>new Map(imgs.map(x=>[x.id,n.inp[x.id]?ev(n.inp[x.id]):null]));
  if(!start)return {states:first(end),vals:ngZoneVals(e,g,end)};
  let states=first(start),vals=ngZoneVals(e,g,start);const N=ngZoneOff(g,{start,end})?0:ngZoneCount(e,g,start);
  if(!N)return {states,vals};
  const zone={end,start,body:ngZoneBody(g,end,start)},part=g.nodes.filter(n=>zone.body.has(n.id)),mine=id=>zone.body.has(id)||id===start.id;
  // the result stays as long as nothing in the body and nothing that goes into it changed
  const outer=[...new Set([...part,end].flatMap(ngRefs).filter(r=>!mine(ngRef(r)[0])))].map(r=>[r,ngOutKind(g,r)==='image'?(t=>t&&rev(t))(ev(r)):ngValOf(e,g,r)]);
  const plain=n=>[n.id,n.type,n.values,n.inp,n.vin,n.items,n.muted,kmNgBypass(g,n),n.exp&&Object.keys(n.exp).map(p=>ngVal(e,n,p,g))];
  const key=JSON.stringify([N,vals,[...states].map(([k,t])=>[k,t&&rev(t)]),outer,[...part,end].map(plain),FXR.rect,FXR.layer,g.pre,
    part.some(n=>n.type==='scene_time'||ngTimedNode(n)||fxTimed(n.type,Object.keys(n.vin).length?null:n.values))?[T,ngMedVer,!!playing]:0]);
  const name=o.name(end.id),old=ngZoneKeep.get(name),alive=l=>l.every(([,t,r])=>!t||rev(t)===r);
  const round=(i,states,vals)=>{const W=o.sub(zone,states,o.sfx+'.'+end.id+'.'+i%2),run=fn=>ngRoundDo(start.id,{i,vals,last:i===N-1},()=>{const was=ngNow;ngNow=was&&{...was,ev:W.ev,rev:W.rev,zone:W.zone};try{return fn(W)}finally{ngNow=was}});return run};
  const done=(states,vals,prev)=>({states,vals,at:r=>alive(prev.states)?unclocked(()=>round(N-1,new Map(prev.states),prev.vals)(W=>W.ev(r))):null}),unclocked=fn=>{const c=ngClock;ngClock=null;try{return fn()}finally{ngClock=c}}; // a look at it is not part of its time
  if(old&&old.key===key&&alive(old.states)&&!ngClock?.fresh.size){for(const [,t] of [...old.states,...old.prev.states])if(t)t.used=ngTick;return done(new Map(old.states),old.vals,old.prev)}
  const ver=m=>[...m].map(([k,t])=>[k,t,t&&rev(t)]);let prev=null;
  for(let i=0;i<N;i++){prev={states:ver(states),vals};
    round(i,states,vals)(W=>{const next=new Map(),had=new Set(states.values());
      for(const x of imgs){let t=end.inp[x.id]?W.ev(end.inp[x.id]):null;
        if(t&&i&&had.has(t)){const d=target(o.name(end.id+'_'+x.id+'.'+i%2),t.w,t.h);if(d!==t)pass('shell',d,{u_in:t.tex,u_b:t.tex,u_amount:1,u_blend:{i:0}});d.key=null;d.rev=++ngRev;d.used=ngTick;t=d} // passed on as it is: its own copy, the next round draws over it
        next.set(x.id,t)}
      vals=ngZoneVals(e,g,end);states=next})}
  if(ngZoneKeep.size>200)ngZoneKeep.delete(ngZoneKeep.keys().next().value);
  ngZoneKeep.set(name,{key,states:ver(states),vals,prev});
  return done(states,vals,prev)}

// ---------- the frame around a zone, behind its nodes ----------
var ngDrawn=null;
function ngZoneBoxes(g=ngDrawn){ngDrawn=g;for(const x of [...ngWorld.querySelectorAll('.ng-zone')])x.remove();if(!g||!g.nodes.some(n=>n.type==='repeat_out'))return;
  for(const z of ngZonesOf(g)){const ns=[z.start,z.end,...g.nodes.filter(n=>z.body.has(n.id))],pad=14,deep=ngZonesOf(g).filter(o=>z.body.has(o.end.id)).length,m=pad*(deep+1);
    const x0=Math.min(...ns.map(n=>n.x))-m,y0=Math.min(...ns.map(n=>n.y))-m,x1=Math.max(...ns.map(n=>n.x+ngWOf(n)))+m,y1=Math.max(...ns.map(n=>n.y+ngHOf(n)))+m;
    const d=el('div','ng-zone');Object.assign(d.style,{left:x0+'px',top:y0+'px',width:x1-x0+'px',height:y1-y0+'px'});ngWorld.insertBefore(d,ngSvg)}}
