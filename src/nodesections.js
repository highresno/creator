// ---------- Sections in the inputs of a graph or group (Magnus 2026-12-22, like panels in Blender's group interface) ----------
// g.sections = [{id,name,closed,toggle}], input.sec = its section. The list at the side, Properties and a group node show the
// same sections. toggle = the id of an on/off input that sits in the section's header; off = its rows are dimmed.
// g.inputs is always kept in the order it is shown: inputs without a section first, then section by section.
var ngSec=(g,id)=>g.sections?.find(s=>s.id===id);
InlineName.kind('section',{obj:id=>ngNamed(id,'sections').x,get:id=>ngNamed(id,'sections').x?.name??null,set:(id,v)=>{const {g,x}=ngNamed(id,'sections');if(x)ngRenamed(g,'rename section',x,v)}});
// the header: arrow, name, on/off
function ngSecHead(g,sec,open,fold,ctx){
  const head=el('div','ng-sec'+(open?' open':'')),arrow=el('button','ng-secarrow',ICON.chev);
  arrow.setAttribute('aria-label',open?'Close section':'Open section');arrow.setAttribute('aria-expanded',String(open));
  head.append(arrow,ngNameEl('section',g.id+'/'+sec.id,sec.name));
  if(ctx){const c=CONTROLS.bool(ctx);c.update();c.el.classList.add('ng-secon');head.append(c.el);head._ctx=ctx}
  arrow.addEventListener('click',ev=>{ev.stopPropagation();fold()});
  head.addEventListener('click',ev=>{if(!ev.target.closest('[data-rn],button,input'))fold()});
  head.addEventListener('contextmenu',ev=>{if(ctx){ev.preventDefault();ev.stopPropagation();paramMenu(ev.clientX,ev.clientY,ctx)}});
  return head;
}
// Properties. row(inp) = the row of an input, row(inp,true) = only its value (the switch in the header)
function ngSecBody(g,e,body,row){
  let sec=null,open=true,off=false;
  for(const inp of g.inputs){
    if(inp.sec!==(sec?.id)){
      sec=ngSec(g,inp.sec);open=true;off=false;
      if(sec&&g.inputs.some(i=>i.sec===sec.id&&!i.hide)){
        const at='ngsec.'+e.uid+'.'+sec.id,toggle=ngInput(g,sec.toggle);
        open=P.open[at]??!sec.closed;off=!!toggle&&!ngInVal(e,toggle);
        body.append(ngSecHead(g,sec,open,()=>{P.open[at]=!open;panelBuild()},toggle&&{...row(toggle,true),change:v=>{row(toggle,true).change(v);panelBuild()}}));
      }
    }
    if(inp.hide||!open||inp.id===sec?.toggle)continue;
    const r=row(inp);if(sec)r.classList.add('in-sec');if(off)r.classList.add('ng-off');
    body.append(r);
  }
}
// a group node. A closed section keeps the sockets of its linked values on its header
function ngSecOnNode(child,n,id){
  const sec=ngSec(child,id),open=!(n.closed?n.closed.includes(id):sec?.closed);
  const toggle=ngInput(child,sec?.toggle),box={id,el:null};
  const fold=()=>ngEdit(open?'close section':'open section',()=>{
    const shut=new Set(n.closed||(child.sections||[]).filter(s=>s.closed).map(s=>s.id));
    if(open)shut.add(id);else shut.delete(id);n.closed=[...shut];
  });
  const val=pid=>ngVal(ngTarget()?.e,n,pid);
  const off=!!toggle&&!val(toggle.pid);
  box.el=ngSecHead(child,sec||{id,name:'Section'},open,fold,toggle&&{p:ngInpParam(toggle),label:toggle.name,get:()=>val(toggle.pid),base:()=>toggle.def,
    change:v=>{if(!n.vin[toggle.pid])ngEdit(toggle.name,()=>{n.values[toggle.pid]=v})},reset:()=>ngEdit('reset '+toggle.name,()=>{n.values[toggle.pid]=toggle.def})});
  box.el.addEventListener('pointerdown',ev=>{if(!ev.target.closest('.ng-sock'))ev.stopPropagation()});
  box.add=(row,p,ctx,linked)=>{ // true = the row itself is not shown
    if(off)row.classList.add('ng-off');
    row.classList.add('in-sec');
    if(open&&p.id!==toggle?.pid)return false;
    if(linked||p.id===toggle?.pid){const s=row.querySelector('.ng-sock');if(s)box.el.append(s)}
    return true;
  };
  return box;
}
// ---------- the list at the side: sections are rows too, sorted by the same drag ----------
function ngSecList(g,draw){
  const head=sec=>{
    const row=el('div','ng-inrow ng-secrow');row.dataset.id='s:'+sec.id;
    const name=ngNameEl('section',g.id+'/'+sec.id,sec.name);name.classList.add('ng-inn');row.append(name);
    row.addEventListener('contextmenu',ev=>{ev.preventDefault();ev.stopPropagation();openMenu(ev.clientX,ev.clientY,[
      {label:'Rename…',action:()=>InlineName.open('section',g.id+'/'+sec.id,{within:'.ng-ins'})},
      {label:'On / off switch',checked:!!ngInput(g,sec.toggle),action:()=>ngSecToggle(sec.id)},
      {label:'Closed by default',checked:!!sec.closed,action:()=>ngEdit('close section by default',()=>{if(sec.closed)delete sec.closed;else sec.closed=true})},
      {label:'New section',action:()=>ngNewSection()},'sep',
      {label:'Delete section',action:()=>ngEdit('delete section',g2=>{for(const i of g2.inputs)if(i.sec===sec.id)delete i.sec;g2.sections=g2.sections.filter(s=>s.id!==sec.id);ngSecSort(g2)})}])});
    row.addEventListener('pointerdown',ev=>{if(ev.target.closest('input,button'))return;
      sortDrag(ev,{key:'s:'+sec.id,items:()=>[...ngIns.children].filter(n=>n.dataset.id).map(n=>({key:n.dataset.id,els:[n]})),box:()=>ngIns.parentNode,
        moved:()=>['s:'+sec.id,...g.inputs.filter(i=>i.sec===sec.id).map(i=>i.id)],drop:order=>ngEdit('reorder sections',g2=>ngSecOrder(g2,order))})});
    ngIns.append(row);
  };
  for(const inp of g.inputs)if(!inp.sec)draw(inp);
  for(const sec of g.sections||[]){head(sec);for(const inp of g.inputs)if(inp.sec===sec.id)draw(inp)}
}
function ngSecSort(g){
  const at=new Map((g.sections||[]).map((s,i)=>[s.id,i+1]));
  for(const i of g.inputs)if(i.sec&&!at.has(i.sec))delete i.sec;
  g.inputs=g.inputs.map((i,k)=>[i,k]).sort((a,b)=>(at.get(a[0].sec)||0)-(at.get(b[0].sec)||0)||a[1]-b[1]).map(x=>x[0]);
}
// the dropped order: an input belongs to the section header above it
function ngSecOrder(g,order){
  const inputs=[],sections=[];let sec=null;
  for(const key of order){
    if(key.startsWith('s:')){sec=ngSec(g,key.slice(2));if(sec)sections.push(sec);continue}
    const inp=ngInput(g,key);if(!inp)continue;
    if(sec)inp.sec=sec.id;else delete inp.sec;
    inputs.push(inp);
  }
  g.inputs=[...inputs,...g.inputs.filter(i=>!inputs.includes(i))];
  if(sections.length)g.sections=sections;
  for(const s of g.sections||[])if(s.toggle&&ngInput(g,s.toggle)?.sec!==s.id)delete s.toggle; // a switch dragged out is a plain value again
  ngSecSort(g);
}
function ngNewSection(inputId){
  ngEdit('new section',g=>{
    g.sections=g.sections||[];let n=1,k=1;
    while(g.sections.some(s=>s.name==='Section '+n))n++;
    while(g.sections.some(s=>s.id==='s'+k))k++;
    g.sections.push({id:'s'+k,name:'Section '+n});
    const inp=ngInput(g,inputId);if(inp){inp.sec='s'+k;ngSecSort(g)}
  });
}
function ngSecToggle(id){
  ngEdit('section switch',g=>{
    const sec=ngSec(g,id);if(!sec)return;
    if(ngInput(g,sec.toggle)){delete sec.toggle;return} // the input stays as a normal row
    ngSeed(g);
    const inp=ngNewInput(g,{name:sec.name,type:'bool',p:{id:'on',type:'bool',default:true},def:true,sec:id});
    sec.toggle=inp.id;ngSecSort(g);
  });
}
// ---------- new inputs from the list, and what an input can be told: hide it, its tooltip ----------
function ngListMenu(ev){
  if(ev.target.closest('.ng-inrow,.ng-details')||!ngTarget())return;
  ev.preventDefault();
  const add=(name,type,p,def)=>()=>ngEdit('new input',g=>{ngSeed(g);ngNewInput(g,{name,type,p:{...p},def,...(type==='layer'?{mode:'comp'}:{})});ngSecSort(g)});
  openMenu(ev.clientX,ev.clientY,[{label:'New number',action:add('Value','number',ngMNum('value',0.5),0.5)},{label:'New color',action:add('Color','color',{id:'color_v',type:'color',default:'#FFFFFF'},'#FFFFFF')}, // tokens-ok: content colour
    {label:'New on / off',action:add('Switch','bool',{id:'on',type:'bool',default:true},true)},{label:'New layer',action:add('Layer','layer',{id:'layer',type:'layer'},null)},'sep',{label:'New section',action:()=>ngNewSection()}]);
}
ngIns.parentElement.addEventListener('contextmenu',ngListMenu);
function ngInputOptions(g,x,box){
  const show=el('label','ng-setting','Show'),sw=CONTROLS.bool({p:{id:'show',type:'bool'},get:()=>!x.hide,change:v=>ngEdit('hide input',()=>{if(v)delete x.hide;else x.hide=true})});
  sw.update();show.dataset.tip='Show in Properties';show.append(sw.el);
  const tip=el('label','ng-setting','Tooltip'),field=el('input','ngsel');field.type='text';field.spellcheck=false;field.value=x.tip||'';
  field.onchange=()=>ngEdit('input tooltip',()=>{const v=field.value.trim();if(v)x.tip=v;else delete x.tip});
  field.onkeydown=e=>{e.stopPropagation();if(e.key==='Enter')field.blur()};
  tip.append(field);box.append(show,tip);
}
ngCmd('nodes.add_section','New section',['section','panel','group','inputs','fold','header'],()=>ngNewSection(ngPickedInput&&ngInput(ngTarget()?.g,ngPickedInput)?.id));
