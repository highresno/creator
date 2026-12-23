// ---------- Vector shapes 2/3: their values in Properties, their menu and commands ----------
// Works on a host H (a Vector layer or a mask), never on `sel`. Several picked shapes are changed together (Magnus 2026-12-22):
// Position and Rotation by the same amount, every other value to the same value.
const VC_MODS={trim:'Trim path',repeat:'Repeater',offset:'Offset path'},VC_BYSTEP=new Set(['sh_x','sh_y','sh_rot']);
const vcIcon=e=>cmdIcon({path:'tool.pen',gradient:'mask.gradient',brush:'paint.brush',layer:'mask.layer'}[e.values.sh_form]||'tool.'+e.values.sh_form);
var fxIcon=e=>e.effect==='vshape'?vcIcon(e):cmdIcon('effect.'+e.effect);
// one undo step on a host; the timeline and the panel follow
function vcEdit(H,label,fn,one){if(!H)return;const from=stateOf(H);fn();pushUndo(H,from,stateOf(H),label,one);panelBuild();dirty=true;tlRender(true)}
const vcSet=(H,e)=>{const u=vcPicked(H);return u.includes(e.uid)?vcShapes(H).filter(x=>u.includes(x.uid)):[e]}; // the shapes an edit of e reaches
const vcKg=(H,e,pid)=>{const g=(H.mask?'msk.'+H.uid+'.':'')+'fx.'+e.uid+'.'+pid;fxKReg('fx.'+e.uid+'.'+pid,lbl('param.'+pid));fxKReg(g,lbl('param.'+pid));return g};
function vcCtx(H,e,p){const label=lbl('param.'+p.id),id=p.id;let from=null;
  const put=(x,v)=>{if(VC_BYSTEP.has(id))x.values[id]=+(x.values[id]+v-e.values[id]).toFixed(4);else x.values[id]=v&&typeof v==='object'?JSON.parse(JSON.stringify(v)):v},
    link=id==='sh_sx'?'sh_sy':id==='sh_sy'?'sh_sx':null;
  const set=v=>{const old=e.values[id],all=vcSet(H,e);for(const x of all.filter(x=>x!==e))put(x,v);
      if(link)for(const x of all)if(e.values.sh_link&&old)x.values[link]=+(x.values[link]*v/old).toFixed(4);e.values[id]=v;dirty=true;panelRefresh()},
    commit=()=>{if(!from)return;const f0=from;from=null;pushUndo(H,f0,stateOf(H),label);if(VC_KEPT.includes(id)&&!H.mask)vcKeep(id,e.values[id]);panelRefresh();tlRender(true)},begin=()=>{if(!from)from=stateOf(H)};
  const c={p,label,get:()=>e.values[id]??p.default,base:()=>p.default,set,begin,commit,change:v=>{begin();set(v);commit()},reset:()=>c.change(JSON.parse(JSON.stringify(p.default)))};
  if(!H.mask)c.inst=e; // a driver or an expression needs a layer
  if(id==='sh_form'){c.set=v=>{if(v!=='path'&&!VC_SRC.includes(v))e.values.sh_form=v;dirty=true};c.base=c.get; // hovering the list shows it; picking it moves the size along
    c.change=v=>vcEdit(H,'shape type',()=>{for(const x of vcSet(H,e))vcForm(H,x,v)})}
  return c}
function vcForm(H,e,form){const v=e.values;if(form===v.sh_form)return;if(form==='path')return vcToPath(H,e);
  if(v.sh_form==='path'){const b=vpBox(vpFlat(v.sh_path,1).l);if(b){const m=lyApply(vcMat(v),(b[0]+b[2])/2,(b[1]+b[3])/2);v.sh_w=round1(b[2]-b[0]);v.sh_h=round1(b[3]-b[1]);v.sh_x=m[0];v.sh_y=m[1]}if(H.keys)delete H.keys['fx.'+e.uid+'.sh_path'];if(H.keys&&!Object.keys(H.keys).length)H.keys=null}
  v.sh_form=form}
function vcBody(H,e,box){const ps=()=>vcParams(e),all=EFFECTS.vshape.params,P2=id=>all.find(p=>p.id===id),on=new Set(ps().map(p=>p.id)),v=e.values;
  const row=(label,...ids)=>{if(!ids.some(i=>on.has(i)))return;const cs=ids.map(i=>vcCtx(H,e,H.mask&&i==='sh_combine'?{...P2(i),default:'add',options:MSK_MODES}:!H.mask&&i==='sh_form'?{...P2(i),options:VC_FORMS}:P2(i))),kgs=ids.map(i=>['number','color'].includes(P2(i).type)?vcKg(H,e,i):null);
    const link=ids[0]==='sh_sx'?['sh_link','width and height',vcLinkOf(H,e)]:undefined;
    box.append(makeRow(label,'',cs,{...(kgs[0]?{kgs}:{}),link}))},gap=()=>box.append(el('div','rowgap'));
  const one=(...ids)=>ids.forEach(i=>row(lbl('param.'+i),i));
  one('sh_form','sh_layer','sh_use','sh_gtype');if(v.sh_form==='brush'){row('Start','sh_t0');row('End','sh_t1')}row('Size','sh_w','sh_h');one('sh_sides','sh_inner','sh_round');if(!H.mask)one('sh_combine'); // in a mask the mode stands in its list (maskui.js)
  if(H.mask)mskPointRow(H,e,box);
  if(!H.mask&&vcTone(v)){gap();one('sh_fill','sh_color','sh_ramp','sh_fill_op');gap();one('sh_stroke','sh_scolor','sh_sramp','sh_width','sh_pos','sh_join','sh_cap');row('Dash and gap','sh_dash','sh_gap');one('sh_doff');
  }
  if(on.has('sh_gx0')){gap();row('Gradient start','sh_gx0','sh_gy0');row('Gradient end','sh_gx1','sh_gy1')}
  gap();row('Position','sh_x','sh_y');row('Scale','sh_sx','sh_sy');one('sh_rot','sh_op');
  for(const m of ['offset','trim','repeat']){if(!vcHas(v,m))continue;const h=el('div','subhead',VC_MODS[m]);h.addEventListener('contextmenu',ev=>{ev.preventDefault();ev.stopPropagation();openMenu(ev.clientX,ev.clientY,[{label:'Remove '+VC_MODS[m].toLowerCase(),danger:true,action:()=>vcMod(m,H,[e.uid],false)}])});box.append(h);
    if(m==='offset')one('sh_off','sh_ojoin');else if(m==='trim')one('sh_t0','sh_t1','sh_toff');else{one('sh_n');row('Copy offset','sh_rx','sh_ry');one('sh_rrot','sh_rs','sh_rop')}}
  // rows that come and go with a choice: rebuild when it changes
  const sig=()=>ps().map(p=>p.id).join()+e.name;const was=sig();let asked=false;live.push(()=>{if(asked||sig()===was||document.body.classList.contains('scrubbing')||menuEl)return;asked=true;requestAnimationFrame(()=>panelBuild())})}
// the link between a shape's two scales, as the shared link button wants it
const vcLinkOf=(H,e)=>({ng:true,get sh_link(){return e.values.sh_link},set sh_link(x){vcEdit(H,(x?'link':'unlink')+' width and height',()=>{e.values.sh_link=x})}});

// ---------- things done to picked shapes ----------
function vcMod(m,H=vcHost(),uids=vcPicked(H),to){if(!uids.length)return;const es=vcShapes(H).filter(e=>uids.includes(e.uid)&&!vcSrc(e.values));to??=!es.every(e=>vcHas(e.values,m));
  vcEdit(H,(to?'add ':'remove ')+VC_MODS[m].toLowerCase(),()=>{for(const e of es){const v=e.values;v.sh_mods=to?[...new Set([...v.sh_mods,m])]:v.sh_mods.filter(x=>x!==m);
    if(to&&m==='repeat'&&v.sh_rx===100&&v.sh_ry===0){const b=vpBox(vcPts([vcOutline(v)],1));if(b)v.sh_rx=round1((b[2]-b[0])*1.2)||100} // the copies start beside each other
    if(!to){const ps={trim:['sh_t0','sh_t1','sh_toff'],repeat:['sh_n','sh_rx','sh_ry','sh_rrot','sh_rs','sh_rop'],offset:['sh_off']}[m];for(const p of ps){if(H.keys)delete H.keys['fx.'+e.uid+'.'+p];if(H.exp&&H.exp['fx.'+e.uid+'.'+p])exPut(H,'fx.'+e.uid+'.'+p,null)}if(H.keys&&!Object.keys(H.keys).length)H.keys=null}}});
  if(to)tlRowSet(H.mask?sel:H).add('grp:fx:'+(H.mask?P.selected:uids[uids.length-1]))}
function vcDelete(H,uids){if(!uids.length)return;const all=vcShapes(H),i=all.findIndex(e=>uids.includes(e.uid));vcEdit(H,uids.length>1?'delete shapes':'delete shape',()=>{H.effects=H.effects.filter(e=>!uids.includes(e.uid));for(const u of uids)fxKeysDrop(H,u)});
  const left=vcShapes(H);vcPick(H,left.length?[(left[i]||left[left.length-1]).uid]:[])}
function vcDuplicate(H,uids){const made=[];vcEdit(H,uids.length>1?'duplicate shapes':'duplicate shape',()=>{for(const u of uids){const e=vcShape(H,u),c=JSON.parse(JSON.stringify(e));c.uid='fx'+(fxN++);c.name=vcFreeName(H,c.values.sh_form);H.effects.splice(H.effects.indexOf(e)+1,0,c);fxKeysCopy(H,u,c.uid);made.push(c.uid)}});vcPick(H,made)}
function vcShift(H,uid,d){const es=vcShapes(H),i=es.findIndex(e=>e.uid===uid),o=es[i+d];if(!o)return;vcEdit(H,'move shape',()=>{const a=H.effects.indexOf(es[i]),b=H.effects.indexOf(o);[H.effects[a],H.effects[b]]=[H.effects[b],H.effects[a]]})}
const vcPaths=(H,uids)=>vcShapes(H).filter(e=>uids.includes(e.uid)&&e.values.sh_form==='path');
function vcMenu(H,e,x,y){if(!vcPicked(H).includes(e.uid))vcPick(H,[e.uid]);const u=vcPicked(H),es=vcShapes(H),i=es.indexOf(vcShape(H,e.uid)),one=u.length===1;
  openMenu(x,y,[{cmd:'shape.trim'},{cmd:'shape.repeat'},{cmd:'shape.offset'},'sep',{cmd:'shape.to_path'},{cmd:'shape.close'},{cmd:'shape.reverse'},'sep',
    {label:'Rename…',disabled:!!H.mask&&!document.querySelector('.msklist'),action:()=>InlineName.open(H.mask?'mskshape':'fx',e.uid,{within:'#props'})},...InlineName.numberItem(H.mask?'mskshape':'fx',e.uid),{label:'Duplicate',action:()=>vcDuplicate(H,u)},
    {label:'Move up',disabled:!one||i<=0,action:()=>vcShift(H,e.uid,-1)},{label:'Move down',disabled:!one||i===es.length-1,action:()=>vcShift(H,e.uid,1)},'sep',{label:'Delete',kbd:'X',danger:true,action:()=>vcDelete(H,u)}])}

COMMANDS.push(
  {id:'layer.new_vector',name:'New vector layer',aliases:['vector','shape','layer','new','add','path','draw'],panels:['timeline','viewer'],run:()=>lyNew('Vector')},
  {id:'shape.trim',name:'Trim path',aliases:['shape','trim','draw on','line','reveal','write on','start','end'],panels:['viewer','timeline','properties'],checked:()=>vcAll('trim'),run:()=>vcMod('trim')},
  {id:'shape.repeat',name:'Repeater',aliases:['shape','repeat','copies','array','clone','duplicate','pattern'],panels:['viewer','timeline','properties'],checked:()=>vcAll('repeat'),run:()=>vcMod('repeat')},
  {id:'shape.offset',name:'Offset path',aliases:['shape','offset','grow','shrink','expand','inset','outline'],panels:['viewer','timeline','properties'],checked:()=>vcAll('offset'),run:()=>vcMod('offset')},
  {id:'shape.to_path',name:'Convert to path',aliases:['shape','path','points','convert','bezier','edit'],panels:['viewer','timeline','properties'],run:()=>{const H=vcHost(),u=vcPicked(H);vcEdit(H,'convert to path',()=>{for(const e of vcShapes(H))if(u.includes(e.uid))vcToPath(H,e)})}},
  {id:'shape.close',name:'Close or open path',aliases:['shape','path','close','open','join','cut'],panels:['viewer','timeline','properties'],run:()=>{const H=vcHost(),es=vcPaths(H,vcPicked(H)),to=!es.every(e=>e.values.sh_path.c);vcEdit(H,to?'close path':'open path',()=>{for(const e of es)vcPathAll(H,e,p=>({c:to,p:p.p}))})}},
  {id:'shape.reverse',name:'Reverse path',aliases:['shape','path','direction','flip','start'],panels:['viewer','timeline','properties'],run:()=>{const H=vcHost();vcEdit(H,'reverse path',()=>{for(const e of vcPaths(H,vcPicked(H)))vcPathAll(H,e,vpReverse)})}});
const vcAll=m=>{const H=vcHost(),u=vcPicked(H);return u.length>0&&vcShapes(H).filter(e=>u.includes(e.uid)).every(e=>vcHas(e.values,m))};
