// ---------- The node shell: the ONE set of building blocks every node is made of (Magnus 2026-12-22) ----------
// A node type only DECLARES what it is (NODE_TYPES: label, icon, ins, outs, params, blocks). How a node looks is drawn here
// and nowhere else, with the sizes and colours in nodeshell.css (--node-*). So a visual change is made in one place and shows
// on every node, group and io node, in every panel that has nodes.
//   ngShellBox     the box: place, selected, small (io), shown in the viewer
//   ngShellHead    the header: icon, name, main image in and out (level, so the main stream is straight)
//   ngPortRow      a row with a name and a socket: 'in' on the left, 'out' on the right
//   ngValueRow     a value: name, field(s) and socket(s). The field is the same as in Properties (makeRow)
//   ngBlockRow     a type's own body row (NODE_TYPES.x.blocks): text, a button or a progress bar
//   ngLookEl       what is set on the node itself: colour, width, picture, time (nodelook.js)
//   ngNodeEl       puts them together from what the type says
var ngSock=(kind,name,cls)=>{const s=el('i','ng-sock '+cls);s.dataset.k=kind;s.dataset.n=name;return s};
var ngIsVal=kind=>String(kind).startsWith('value');
function ngShellBox(n,cls=''){
  const d=el('div','ng-node'+cls+(ngSel.has(n.id)?' sel':''));d.dataset.id=n.id;d.style.left=n.x+'px';d.style.top=n.y+'px';return d}
// o: {icon (svg), name (text or element), shown}. main() puts a socket on the header
function ngShellHead(o){
  const hd=el('div','ng-hd'),ic=el('span','ng-ico'),nm=el('span','ng-nm');ic.innerHTML=o.icon||'';nm.append(o.name);hd.append(ic,nm);
  if(o.shown){const eye=el('button','ng-eye',cmdIcon('nodes.show'));eye.dataset.tip='End showing this node';eye.onpointerdown=ev=>ev.stopPropagation();eye.onclick=()=>ngShowEnd();nm.after(eye)}
  hd.main=(side,id,o2={})=>{const s=ngSock(side,id,side+(o2.val?' val':''));if(o2.tip)s.title=o2.tip;side==='in'?hd.prepend(s):hd.append(s);return s};
  return hd}
// label: text or an element that can be renamed. No label and no socket id = the empty socket that makes a new one
function ngPortRow(side,id,label,o={}){
  const fresh=id===NG_NEW,row=el('div','ng-in'+(fresh?' ng-new':'')+(side==='out'?' ng-io':'')),sock=ngSock(side,id,side+(fresh?' new':o.val?' val':''));
  const name=label&&(typeof label==='string'?Object.assign(el('span'),{textContent:label}):label);
  row.append(...(side==='out'?[name,sock]:[sock,name]).filter(Boolean));return row}
// a row of its own in a node's body. b: {text(), run(), icon, progress()} each optional; live = kept up to date while the panel shows
function ngBlockRow(b){
  const row=el('div','ng-block'),upd=[];
  if(b.run){const bt=el('button','ng-blockbtn',b.icon?cmdIcon(b.icon)||'':'');const t=el('span');bt.append(t);upd.push(()=>{t.textContent=b.text()});
    bt.onpointerdown=ev=>ev.stopPropagation();bt.onclick=()=>b.run();row.append(bt)}
  else if(b.text){const t=el('span','ng-blocktext');upd.push(()=>{t.textContent=b.text()});row.append(t)}
  if(b.progress){const bar=el('div','ng-blockbar'),fill=el('i');bar.append(fill);upd.push(()=>{const p=b.progress();bar.hidden=p==null;fill.style.width=100*Math.min(1,Math.max(0,p||0))+'%'});row.append(bar)}
  const field={update:()=>upd.forEach(f=>f())};field.update();ngFields.push(field);return row}

// ---------- values ----------
// what a field on a node reads and writes. x = one field of a shared row (nodetransform.js)
function ngValueCtx(t,g,n,q,x,field){
  const lr=n.vin[q.id],put=v=>{if(x)x.set(v);else n.values[q.id]=v};
  const ctx={p:x?x.p:q,n:ngCtxN(n),label:x?lbl('param.'+x.p.id):q.ngName||lbl('param.'+q.id),get:lr?(x?x.get:()=>ngVal(t.e,n,q.id,g)??q.default):()=>ngRaw(x?x.get:()=>ngVal(null,n,q.id,g))??q.default,base:x?x.base:()=>q.default,
    set:v=>{if(lr)return;put(v);ngFieldsRefresh(field());dirty=true},begin:()=>{if(!ctx._f)ctx._f=JSON.stringify(g)},
    commit:()=>{if(ctx._f){ngRecord(g,ctx._f,ctx.label);ctx._f=null}ngDraw(true);panelBuild()},
    change:v=>{if(!lr)ngEdit(ctx.label,()=>put(v))},
    reset:()=>{if(!lr)ngEdit('reset '+ctx.label,()=>put(x?x.base():structuredClone(q.default)))}};
  if(!lr&&ngById(g.id))ctx.ng=ngAddr(g,n,q.id); // drivers and expressions (nodedrive.js)
  return ctx}
// ps = the params that share this row (mostly one). Returns the row, with row.ctx = its first field
function ngValueRow(t,g,n,ps,T2,draft){
  const p=ps[0],linked=ps.every(q=>n.vin[q.id]),xf=p.row&&ngXfRow(t.e,n,g,p.row),params=nodeParams(n);let field=null;
  const ctxs=xf?xf.fields.map(x=>ngValueCtx(t,g,n,params.find(q=>q.id===x.pid),x,()=>field)):[ngValueCtx(t,g,n,p,null,()=>field)],ctx=ctxs[0];
  const keyOf=q=>canKey(q)&&!n.vin[q.id]&&!draft?ngKeyId(g,n,q.id):null,kgs=ps.map(keyOf),kg=kgs.find(Boolean)||null;
  ps.forEach((q,i)=>{if(kgs[i])KLABEL[kgs[i]]=q.ngName||lbl('param.'+q.id)});
  const n0=live.length,r=makeRow(xf?lbl('param.'+p.row):ctx.label,p.ngTip||'',ctxs,xf?{kgs:xf.fields.map(x=>kgs[ps.findIndex(q=>q.id===x.pid)]),link:xf.link}:kg?{kg}:{}),ups=live.splice(n0);
  field={wide:r.classList.contains('pwide'),ver:sel?sel.uid+':'+sel.srcVer:'',update:()=>ups.forEach(f=>f())};ngFields.push(field);
  r.classList.add('ng-p');r.dataset.pid=p.id;r.ctx=ctx;
  if(linked){r.classList.add('ng-x','ng-lock');if((p.type==='number'||p.px)&&!p.one&&ngImgLink(g,n,p.id))r.classList.add('ng-pic');for(const c of r.children)c.inert=true}
  const own=n.group&&ngById(n.group)?.inputs.find(x=>x.pid===p.id),mark=own?['input',n.group+'/'+own.id]:p.mark; // a name you can change: a group's value has its input's name, a param may say mark
  if(mark){let lab=r.querySelector('.plabel');
    if(linked){const plain=lab.cloneNode(true);plain.inert=false;lab.replaceWith(plain);lab=plain} // linked: the name can be changed, the value can't be dragged
    InlineName.mark(lab.children[1],...mark)}
  if(T2.off?.(n).includes(p.id))r.classList.add('ng-off');
  if(xf&&!linked)xf.fields.forEach((x,i)=>{if(n.vin[x.pid]){const c=r.querySelectorAll('.nf')[i];r.classList.add('ng-x');c.inert=true;c.classList.add('ng-locked')}});
  ps.forEach((q,i)=>{const s=ngSock('v',q.id,'in val');if(ps.length>1){s.style.top=(ps.length>2?100*(i+1)/(ps.length+1):28+44*i)+'%';s.title=lbl('param.'+q.id)}r.append(s)});
  // the menu is the one every value has (paramMenu); the node adds Expose / Unlink. A row with several fields: each its own on
  // the field, and on the name what goes for all of them
  const wire=q=>{const of=ps.length>1?' '+lbl('param.'+q.id):'';return n.vin[q.id]?{label:'Unlink'+of,action:()=>ngEdit('unlink',()=>{delete n.vin[q.id]})}:{label:'Expose'+of,action:()=>ngEdit('expose',g2=>ngExpose(g2,n,q))}},mine=p.menu?.()||[];
  ctxs.forEach((c,i)=>c.more=()=>[wire(xf?params.find(q=>q.id===xf.fields[i].pid):p),...(mine.length?['sep',...mine]:[])]);
  const each=kgs.filter(Boolean),all=(label,fn)=>AppHistory.group(label,()=>each.forEach(fn));
  r.addEventListener('contextmenu',ev=>{ev.preventDefault();ev.stopPropagation();if(ps.length===1&&!linked)return; // makeRow opened it
    openMenu(ev.clientX,ev.clientY,[...(kg?[{label:'Add keyframe',kbd:'I',disabled:each.every(k=>keyAt(null,k,T)),action:()=>all('keyframe',k=>keyGroup(null,k,true))},{label:'Delete keyframe',disabled:!each.some(k=>keyAt(null,k,T)),action:()=>all('delete keyframe',k=>keyGroup(null,k,false))},{label:'Clear keyframes',disabled:!each.some(k=>animated(null,k)),action:()=>all('clear keyframes',k=>clearKeys(null,k))},'sep']:[]),
      ...ps.map(wire),...(mine.length?['sep',...mine]:[])])});
  return r}

// ---------- the whole node ----------
function ngNodeEl(t,g,n,draft){
  const T2=ngSpec(n),io=ngIsIo(n),child=n.group&&ngById(n.group),isVal=sock=>ngIsVal(ngOutKind(g,sock==='out'?n.id:n.id+':'+sock));
  if(n.type==='reroute'){const d=ngShellBox(n,' ng-rr ng-hd');d.append(ngSock('in','in','in'),ngSock('out','out','out'));return d}
  const shown=ngIsShown(g,n),d=ngShellBox(n,(n.type==='in'||n.type==='out'?' io':'')+(shown?' shown':''));
  const hd=ngShellHead({icon:cmdIcon(T2.icon||'effect.'+n.type),name:child?ngNameEl('graph',n.group,T2.label):ngCanName(n)?ngNameEl('node',g.id+'/'+n.id,ngNodeName(n)):T2.label,shown});d.append(hd);
  if(T2.out&&(n.type!=='in'||ngPicShown(g,n)))hd.main('out','out',{val:isVal('out')});
  // outputs
  if(io){
    const inputs=ngVisibleInputs(g,n);
    for(const inp of inputs){const l=el('span');l.textContent=l.title=inp.name;InlineName.mark(l,'input',g.id+'/'+inp.id);
      const r=ngPortRow('out',inp.id,l,{val:inp.type!=='layer'});
      r.addEventListener('contextmenu',ev=>{ev.preventDefault();ev.stopPropagation();
        openMenu(ev.clientX,ev.clientY,[{label:'Copy as single input',action:()=>ngEdit('copy input',graph=>ngInputView(graph,inp,n.x+ngWOf(n)+48,n.y))},...ngInputMenu(n)])});
      d.append(r)}
    const pen=document.createElement('canvas').getContext('2d');pen.font=getComputedStyle(ngIns).font||'13px sans-serif';
    d.style.width=Math.ceil(Math.max(113,...inputs.map(i=>pen.measureText(i.name).width+40)))+'px';
    if(!ngTidyInputs(n))d.append(ngPortRow('out',NG_NEW));
  }
  if(child){
    if(ngUsers(child)>1)hd.append(ngCountEl(ngUsers(child),()=>ngSingleUser(n))); // one user = no number (Blender)
    const outs=ngOutsOf(child),main=outs.find(port=>!ngIsVal(port.kind));
    for(const port of outs)if(port===main)hd.main('out',port.id,{tip:port.name});else d.append(ngPortRow('out',port.id,ngNameEl('output',child.id+'/'+port.id,port.name),{val:ngIsVal(port.kind)}));
  }
  const portName=(id,name)=>{const m=T2.mark?.(id);return m?ngNameEl(...m,name):name},zoneMenu=(r,id)=>{if(T2.zone)r.addEventListener('contextmenu',ev=>{const l=ngZoneLines(n,id);if(!l.length)return;ev.preventDefault();ev.stopPropagation();openMenu(ev.clientX,ev.clientY,l)});return r};
  {const outs=T2.outs?T2.outs(n):[],main=T2.zone&&outs.find(port=>!isVal(port.id));
    for(const port of outs)if(port===main)hd.main('out',port.id,{tip:port.name});else d.append(zoneMenu(ngPortRow('out',port.id,portName(port.id,port.name),{val:isVal(port.id)}),port.id))}
  // inputs. The first picture sits on the header, level with the picture going out: the main stream is straight (Magnus)
  if(n.type==='out'&&g.outputs){
    const main=g.outputs.find(port=>!ngIsVal(port.kind));
    for(const port of g.outputs)if(port===main)hd.main('in',port.id,{tip:port.name});else d.append(ngPortRow('in',port.id,ngNameEl('output',g.id+'/'+port.id,port.name),{val:ngIsVal(port.kind)}));
    d.append(ngPortRow('in',NG_NEW));
  }else T2.ins.forEach((k,i)=>{const name=(T2.inLabel||NODE_IN_LABEL)[k];
    if(i===0)hd.main('in',k,{tip:name});else d.append(zoneMenu(ngPortRow('in',k,name&&n.group?ngNameEl('input',n.group+'/'+k,name):portName(k,name)),k))});
  // values. Those with the same row name share a row; a group's sections fold on the node too
  const params=nodeParams(n);let sec=null;
  for(const p of params){const ps=p.row?params.filter(q=>q.row===p.row):[p];if(ps[0]!==p)continue;
    const r=ngValueRow(t,g,n,ps,T2,draft);
    if(child&&p.ngSec){if(sec?.id!==p.ngSec){sec=ngSecOnNode(child,n,p.ngSec);d.append(sec.el)}if(sec.add(r,p,r.ctx,ps.every(q=>n.vin[q.id])))continue}
    d.append(r)}
  if(T2.zone)d.append(ngPortRow('in',NG_NEW)); // link something here: it goes round too
  for(const b of T2.blocks?T2.blocks(n,g,t):[])d.append(ngBlockRow(b));
  d.addEventListener('contextmenu',ev=>{if(ev.defaultPrevented)return;ev.preventDefault();ev.stopPropagation();if(ngEatMenu)return;if(!ngSel.has(n.id)){ngSel=new Set([n.id]);ngDraw(true)}ngNodeMenu(ev.clientX,ev.clientY,n)});
  ngNodeShape(g,n,d);ngLookEl(d,hd,g,n);return d}
