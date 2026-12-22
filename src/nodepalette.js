// The same palette, keyboard handling and fuzzy scoring as Ctrl+Space.
// A connection is committed only when the user confirms placement.
function ngAddSearch(event,context){
  const g=ngTarget()?.g;if(!g)return;
  const {node,kind,key,from}=context||{};
  const source=from&&ngOutKind(g,from);
  const wanted=node&&!from&&ngInKind(node,kind,key);
  const menus=[];
  function item(name,caption,action,aliases=[],icon='nodes.add_inputs'){
    menus.push({kind:'command',id:'nodes.palette.'+name+'.'+caption,name,caption,
      aliases,icon:cmdIcon(icon)||'',run:()=>{
        if(ngTarget()?.g!==g)return;
        ngPlace(g,{create:action,source:from});
      }});
  }
  if(wanted&&node.type!=='reroute'){
    const p=kind==='v'&&nodeParams(node).find(p=>p.id===key);
    const outlet=input=>(draft,[x,y])=>{
      const target=ngNode(draft,node.id);
      const port=input||ngNewInput(draft,p?
        {name:lbl('param.'+p.id),type:p.type,p:{...p},def:ngVal(null,target,p.id,draft)}:
        {name:'Layer',type:'layer',p:{id:'layer',type:'layer'},def:null,mode:'comp'});
      const view=ngInputView(draft,port,x-24,y-14);
      (kind==='v'?target.vin:target.inp)[key]=view.id+':'+port.id;
      return view;
    };
    if(p||wanted==='image')item('Group Input','Expose a new input',outlet(),['expose','new input','layer']);
    for(const input of g.inputs){
      if((input.type==='layer'?'image':'value:'+input.type)!==wanted)continue;
      if(input.type==='enum'&&JSON.stringify(input.p.options)!==JSON.stringify(p?.options))continue;
      item(input.name,'Group Input · reuse',outlet(input),['group input','reuse']);
    }
  }
  const match=(a,b)=>a===b||a==='any'||b==='any',util=type=>!!NODE_TYPES[type].value||type==='math'; // utility nodes also take what they can convert
  function option(type,child){
    const sample={type,group:child?.id,inp:{},vin:{},values:{}};
    const spec=ngSpec(sample),name=type==='inputs'?'Group Input':type==='in'?'Layer image':spec.label;
    const icon=spec.icon||'effect.'+type;
    const ports=child?ngOutsOf(child):(spec.outs?spec.outs(sample).map(o=>({...o,kind:spec.kind(g,sample,o.id)})):[{id:'out',kind:type==='reroute'?'any':type==='math'?'value:number':type==='in'?'image':spec.kind?.(g,sample,'out')||'image'}]);
    const inputs=[...spec.ins.map(id=>({id,kind:'image',label:spec.inLabel?.[id]||NODE_IN_LABEL[id]})),
      ...nodeParams(sample).filter(p=>!['curves','ramp'].includes(p.type)).map(p=>({id:p.id,px:p.px,kind:'value:'+p.type,label:p.ngName||lbl('param.'+p.id)}))];
    if(type==='reroute')inputs[0].kind='any';
    const sinks=from?inputs.filter(i=>match(source,i.kind)||(util(type)?ngKindFit(source,i.kind):false)||source==='image'&&i.px):[null];
    const outs=wanted?ports.filter(p=>match(wanted,p.kind)||wanted!=='image'&&ngKindFit(p.kind,wanted)||wanted==='image'&&util(type)&&spec.ins.length):[null];
    for(const sink of sinks)for(const output of outs){
      const desc=[child?(child.outputs?'Group':'Effect Nodes'):'Node',sink?.label||output?.name].filter(Boolean).join(' · ');
      item(name,desc,(draft,[px,py])=>{
        const x=px-24,y=py-14;
        const n=child?ngGroupNode(draft,child,x,y):ngNewNode(draft,type,x,y);
        if(type==='in')n.onlyInput='src'; // only the layer's picture
        if(sink)n[sink.kind.startsWith('value')?'vin':'inp'][sink.id]=from;
        else if(wanted){
          const target=ngNode(draft,node.id);
          (kind==='v'?target.vin:target.inp)[key]=n.id+(child||spec.outs?':'+output.id:'');
        }
        return n;
      },[...(EFFECTS[type]?.aliases||[]),type,desc.toLowerCase()],icon);
    }
  }
  for(const type of Object.keys(NODE_TYPES)){
    if(['out','group'].includes(type)||type==='in'&&(g.outputs||!wanted))continue;
    if(context&&['inputs','frame'].includes(type))continue;
    if(type==='frame'){item('Frame','Add frame',(draft,[x,y])=>ngCreateFrame(draft,x-24,y-14,[]));continue}
    option(type);
  }
  for(const child of NG)if(!ngContains(child,g.id))option('group',child);
  if(!context)for(const entry of ngLibraryRest())
    item(entry.name,'Library',(draft,[x,y])=>ngGroupNode(draft,ngLibraryLoad(entry),x-24,y-14),['library','group'],'nodes.group');
  if(!context)item('New group','Empty group',(draft,[x,y])=>ngGroupNode(draft,ngEmptyGroup(),x-24,y-14),['group','empty','new'],'nodes.group');
  ngListSearch(menus,context?'Connect compatible node':'Add node',[event.clientX,event.clientY]);
}
// the one list popup for nodes: Shift+A, a dragged cable and Shift+S
function ngListSearch(items,placeholder,at=lastPtr){
  openSearch(q=>items.map(it=>({...it,score:scoreText(q.trim().toLowerCase(),it.name,it.aliases).s}))
    .filter(it=>it.score).sort((a,b)=>b.score-a.score),at[0]-36,at[1]-28);
  srch.box.querySelector('input').placeholder=placeholder;
  srch.box.querySelector('.sfoot span').lastChild.textContent='Select';
}
function ngToggleSockets(){
  if(ngDragging)return;
  ngEdit('toggle sockets',g=>{
    for(const n of g.nodes.filter(n=>ngSel.has(n.id)&&ngIsIo(n))){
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
  if(ngUsers(child)>1){ // one user = no number (Blender)
    const count=el('button','ngusers');count.textContent=ngUsers(child);
    count.title='Make single user';
    count.onpointerdown=e=>e.stopPropagation();
    count.onclick=()=>ngSingleUser(n);
    hd.append(count);
  }
  const outs=ngOutsOf(child),main=outs.find(port=>!port.kind.startsWith('value')); // the main image output sits on the header (straight stream)
  for(const port of outs){
    if(port===main){const sk=ngSock('out',port.id,'out');sk.title=port.name;hd.append(sk);continue}
    const row=el('div','ng-in ng-io');
    row.append(ngNameEl('output',child.id+'/'+port.id,port.name),ngSock('out',port.id,'out'+(port.kind.startsWith('value')?' val':'')));
    d.append(row);
  }
}
function ngBreadcrumbs(g){
  ngPath.forEach((step,i)=>{
    const b=el('button','ngusers');b.textContent=ngById(step.parent).name+' ›';
    b.onclick=()=>ngLeave(i);ngHead.append(b);
  });
  const name=el('button','ngusers');name.append(ngNameEl('graph',g.id,g.name));
  name.onclick=()=>InlineName.open('graph',g.id,{el:name});
  const del=el('button','ngusers','×');del.title='Delete group and unpack all instances';
  del.onclick=()=>ngDeleteGraph(g);
  ngHead.append(name,del);
}
var ngPickedInput=null;
function ngSeed(g){
  if(!g)return;
  const instances=[...ngGroupUsers(g).map(x=>x.node),...(g.outputs?[]:ngInstances().filter(x=>x.e.values.graph===g.id).map(x=>x.e))];
  for(const inst of instances)for(const input of g.inputs){
    if(inst.values[input.pid]===undefined)inst.values[input.pid]=structuredClone(input.def);
  }
}
function ngInputDetails(g){
  const side=ngIns.parentElement;
  side.querySelector('.ng-details')?.remove();
  ngDefField=null;
  const x=ngInput(g,ngPickedInput)||g.inputs[0];
  if(!x)return;
  ngPickedInput=x.id;
  for(const row of ngIns.children)row.classList.toggle('cur',row.dataset.id===x.id);
  const box=el('div','ng-details'),title=el('div','ng-sh');
  title.append(ngNameEl('input',g.id+'/'+x.id,x.name));box.append(title);side.append(box);
  ngInputOptions(g,x,box);
  if(x.type==='layer'){
    const mode=el('button','ngusers');mode.textContent=x.mode==='source'?'Layer source':'Layer in comp';
    mode.onclick=()=>ngEdit('layer mode',()=>{x.mode=x.mode==='source'?'comp':'source'});
    box.append(mode);return;
  }
  const p=ngInpParam(x);
  const set=v=>{ngSeed(g);x.def=structuredClone(v);ngFieldsRefresh();dirty=true};
  const ctx={p,label:x.name,get:()=>x.def,base:()=>x.p.default,
    begin:()=>{ctx.before=JSON.stringify(g)},set,
    commit:()=>{if(ctx.before)ngRecord(g,ctx.before,'change default');ngDraw(true);panelBuild()},
    change:v=>ngEdit('change default',()=>set(v)),reset:()=>ctx.change(x.p.default)};
  if(CONTROLS[p.type]){
    const control=CONTROLS[p.type](ctx);control.update();ngDefField=control.update;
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
