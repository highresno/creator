// The same palette, keyboard handling and fuzzy scoring as Ctrl+Space.
// A connection is committed only after the user chooses a compatible port.
function ngAddSearch(event,context){
  const g=ngTarget()?.g;if(!g)return;
  const {node,kind,key,from,point}=context||{point:ngWorldAt(event)};
  const source=from&&ngOutKind(g,from);
  const wanted=node&&!from&&ngInKind(node,kind,key);
  const menus=[];
  function item(name,caption,action,aliases=[],icon='nodes.add_inputs'){
    menus.push({kind:'command',id:'nodes.palette.'+name+'.'+caption,name,caption,
      aliases,icon:cmdIcon(icon)||'',run:()=>{
        if(ngTarget()?.g!==g)return;
        if(action===ngAddFrame)action();else ngEdit('add '+name,()=>action());
      }});
  }
  if(wanted&&node.type!=='reroute'){
    const p=kind==='v'&&nodeParams(node).find(p=>p.id===key);
    if(p||wanted==='image')item('Group Input','Expose a new input',()=>{
      if(p)ngExpose(g,node,p,point);
      else ngPlaceOutlet(g,node,kind,key,ngNewInput(g,{name:'Layer',type:'layer',p:{id:'layer',type:'layer'},def:null,mode:'comp'}),point);
    },['expose','new input','layer']);
    for(const input of g.inputs){
      if((input.type==='layer'?'image':'value:'+input.type)!==wanted)continue;
      if(input.type==='enum'&&JSON.stringify(input.p.options)!==JSON.stringify(p?.options))continue;
      item(input.name,'Group Input · reuse',()=>ngPlaceOutlet(g,node,kind,key,input,point),['group input','reuse']);
    }
  }
  const match=(a,b)=>a===b||a==='any'||b==='any';
  // A drag off a connected output creates a branch unless released on
  // one of that socket's own wires. A different branch is never rewired.
  const wire=from&&!event.altKey&&ngLinkAt(g,point,{type:'reroute'},from);
  function option(type,child){
    const sample={type,group:child?.id,inp:{},vin:{},values:{}};
    const spec=ngSpec(sample),name=type==='inputs'?'Group Input':spec.label;
    const icon=spec.icon||'effect.'+type;
    const ports=child?.outputs||[{id:'out'}];
    if(!child)ports[0].kind=type==='reroute'?'any':type==='math'&&source!=='image'?'value:number':'image';
    const inputs=[...spec.ins.map(id=>({id,kind:'image',label:spec.inLabel?.[id]||NODE_IN_LABEL[id]})),
      ...nodeParams(sample).filter(p=>!['curves','ramp'].includes(p.type)).map(p=>({id:p.id,kind:'value:'+p.type,label:lbl('param.'+p.id)}))];
    if(type==='reroute')inputs[0].kind='any';
    const sinks=from?inputs.filter(i=>match(source,i.kind)&&
      !(wire&&type==='math'&&source==='image'&&i.id!=='in')):[null];
    const outs=wanted?ports.filter(p=>match(wanted,p.kind)):wire?ports.filter(p=>match(source,p.kind)).slice(0,1):[null];
    for(const sink of sinks)for(const output of outs){
      const desc=[wire?'Insert':child?'Group':'Node',sink?.label||output?.name].filter(Boolean).join(' · ');
      item(name,desc,()=>{
        const x=point[0]-(wanted?190:24),y=point[1]-12;
        const n=child?ngGroupNode(g,child,x,y):ngNewNode(g,type,x,y);
        ngSel=new Set([n.id]);
        if(sink){
          const field=sink.kind.startsWith('value')?'vin':'inp';
          n[field][sink.id]=from;
          if(wire){
            const to=ngNode(g,wire.to);
            (wire.kind==='v'?to.vin:to.inp)[wire.k]=n.id+(child?':'+output.id:'');
          }
          ngDraw(true);
          if(wire&&n.type!=='reroute')n.x=ngGridUp(Math.max(n.x,node.x+ngWOf(node)+48));
          n.y=ngFeedY(g,from,n,field==='vin'?'v':'in',sink.id);
          if(wire)ngMakeRoom(g,n);
        }else if(wanted){
          const ref=n.id+(child?':'+output.id:'');
          (kind==='v'?node.vin:node.inp)[key]=ref;
          ngDraw(true);
          n.y=node.y+ngPortOffset(node,kind,key)-ngPortOffset(n,'out',output.id);
        }else{
          ngDraw(true);
          const hot=!event.altKey&&ngCanInsert(g,n)&&ngLinkAt(g,point,n);
          if(hot)ngInsert(g,n,hot);
        }
      },[...(EFFECTS[type]?.aliases||[]),type,desc.toLowerCase()],icon);
    }
  }
  for(const type of Object.keys(NODE_TYPES)){
    if(['out','group'].includes(type)||type==='in'&&(g.outputs||!wanted))continue;
    if(context&&['inputs','frame'].includes(type))continue;
    if(type==='frame'){item('Frame','Frame selected nodes',ngAddFrame);continue}
    option(type);
  }
  for(const child of NG)if(child.outputs&&!ngContains(child,g.id))option('group',child);
  openSearch(q=>menus.map(it=>({...it,score:scoreText(q.trim().toLowerCase(),it.name,it.aliases).s}))
    .filter(it=>it.score).sort((a,b)=>b.score-a.score),event.clientX-36,event.clientY-28);
  srch.box.querySelector('input').placeholder=wire?'Insert on connection':context?'Connect compatible node':'Add node';
  srch.box.querySelector('.sfoot span').lastChild.textContent='Select';
}
function ngToggleSockets(){
  if(ngDragging)return;
  ngEdit('toggle sockets',g=>{
    for(const n of g.nodes.filter(n=>ngSel.has(n.id)&&n.type==='inputs')){
      if(n.onlyInput||n.compact){delete n.onlyInput;delete n.compact}
      else n.compact=true;
    }
  });
}
function ngTab(){
  if(ngDragging)return;
  const g=ngTarget()?.g,n=ngSel.size===1&&ngNode(g,[...ngSel][0]);
  if(n?.group)ngEnter(n);
  else if(ngPath.length)ngLeave();
  else window.CreateMaximize?.();
}
function ngGroupRows(n,d,hd){
  const child=ngById(n.group);if(!child)return;
  const count=el('button','ngusers');count.textContent=ngUsers(child);
  count.title='Make single user';
  count.onpointerdown=e=>e.stopPropagation();
  count.onclick=()=>ngGroupActions(n)[1].action();
  hd.append(count);
  for(const port of child.outputs){
    const row=el('div','ng-in ng-io');
    row.append(document.createTextNode(port.name),ngSock('out',port.id,'out'+(port.kind.startsWith('value')?' val':'')));
    d.append(row);
  }
}
function ngBreadcrumbs(g){
  ngPath.forEach((step,i)=>{
    const b=el('button','ngusers');b.textContent=ngById(step.parent).name+' ›';
    b.onclick=()=>ngLeave(i);ngHead.append(b);
  });
  const name=el('button','ngusers');name.textContent=g.name;
  name.onclick=()=>InlineName.open('graph',g.id,{el:name});
  const del=el('button','ngusers','×');del.title='Delete group and unpack all instances';
  del.onclick=()=>ngDeleteGraph(g);
  ngHead.append(name,del);
}
var ngPickedInput=null;
function ngSeed(g){
  if(!g)return;
  const instances=g.outputs?ngGroupUsers(g).map(x=>x.node):
    ngInstances().filter(x=>x.e.values.graph===g.id).map(x=>x.e);
  for(const inst of instances)for(const input of g.inputs){
    if(inst.values[input.pid]===undefined)inst.values[input.pid]=structuredClone(input.def);
  }
}
function ngInputDetails(g){
  const side=ngIns.parentElement;
  side.querySelector('.ng-details')?.remove();
  const x=ngInput(g,ngPickedInput)||g.inputs[0];
  if(!x)return;
  ngPickedInput=x.id;
  for(const row of ngIns.children)row.classList.toggle('cur',row.dataset.id===x.id);
  const box=el('div','ng-details'),title=el('div','ng-sh');
  title.textContent=x.name;box.append(title);side.append(box);
  if(x.type==='layer'){
    const mode=el('button','ngusers');mode.textContent=x.mode==='source'?'Layer source':'Layer in comp';
    mode.onclick=()=>ngEdit('layer mode',()=>{x.mode=x.mode==='source'?'comp':'source'});
    box.append(mode);return;
  }
  const p=ngInpParam(x);
  const set=v=>{ngSeed(g);x.def=structuredClone(v);dirty=true};
  const ctx={p,label:x.name,get:()=>x.def,base:()=>x.p.default,
    begin:()=>{ctx.before=JSON.stringify(g)},set,
    commit:()=>{if(ctx.before)ngRecord(g,ctx.before,'change default');ngDraw(true);panelBuild()},
    change:v=>ngEdit('change default',()=>set(v)),reset:()=>ctx.change(x.p.default)};
  if(CONTROLS[p.type]){
    const control=CONTROLS[p.type](ctx);control.update();
    const row=el('label','ng-setting','Default');row.append(control.el);box.append(row);
  }
  if(x.type!=='number')return;
  for(const [label,k] of [['Min','min'],['Max','hardMax']]){
    const row=el('label','ng-setting',label),field=el('input','ngsel');
    field.type='number';field.step='any';field.value=x.p[k]??'';
    field.onchange=()=>{
      const v=field.valueAsNumber;
      if(!Number.isFinite(v)|| (k==='min'?v>=x.p.hardMax:v<=x.p.min)){
        field.value=x.p[k];toast('Min must be below Max');return;
      }
      ngEdit('change input range',()=>{
        ngSeed(g);x.p[k]=v;x.p.lo=x.p.min;x.p.softMax=x.p.hardMax;
        x.def=clamp(x.def,x.p.min,x.p.hardMax);
      });
    };
    field.onkeydown=e=>{if(e.key==='Enter')field.blur()};
    row.append(field);box.append(row);
  }
}
