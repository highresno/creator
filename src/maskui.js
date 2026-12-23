// ---------- Masks 2/2: Properties, the Mask field, commands (Magnus 2026-12-20 and 2026-12-22) ----------
// There is no mask panel: a mask is found in the Mask field's list (name + number of users) and in search.
// Works on a mask M through the same functions as a Vector layer (vector.js, vectorui.js), M is the host.

// ---------- changes to the list of masks. Each runs inside an undo step on a layer, or as its own ----------
const mskAdd=M=>{comp.masks=[...mskAll(),M];return M};
const mskSwap=(M,N)=>{comp.masks=mskAll().map(x=>x===M?N:x);return N};
// a step that only changes masks
function mskStep(label,fn){fn();stepPush({L:sel,multi:[],label});afterLayerEdit()}
// point effect e of layer L at a mask (null = none)
function mskSetOn(L,e,uid,label){const from=stateOf(L);e.values.mask=uid;pushUndo(L,from,stateOf(L),label);afterLayerEdit()}
// a mask drawn or made on layer L: it goes into the picked empty Mask effect, or a new one last in the list
function mskDraw(L,form,vals,label){let M,s;AppHistory.group(label||'new mask',()=>{const from=stateOf(L);M=mskMake({parent:L.uid});if(form){s=vcMakeShape(M,form,vals);M.effects=[s]}mskAdd(M);
    let e=L.effects.find(x=>x.uid===P.selected);if(!(e&&e.effect==='mask'&&!mskOf(e))){e=newInstance('mask');L.effects=[...L.effects,e]}e.values.mask=M.uid;P.selected=e.uid;L.pick=[e.uid];L.view=e.uid;pushUndo(L,from,stateOf(L),label||'new mask','drawn on this layer; mskEach gives the others their own')});
  vcMaskPick.set(M,s?[s.uid]:[]);afterLayerEdit();return {H:M,e:s}}
// a new mask on every selected layer, each its own and in its own size
const mskEach=(label,fn)=>fwEach(sel,label,L=>{if(mskCan(L))fn(L)});
// a source that is not drawn: into the active mask, or a new mask on the selected layer
function mskSource(form,label){if(!sel||!mskCan(sel))return;const M=mskActive();let L=sel;const F=M||L,g=()=>{const far=M&&mskFar(L,M),k=far?{h:far}:M?lyMul(lyInv(vcFlat(M)),vcFlat(L)):LY_I,a=vcAp(k,L.w/2,L.h/2),by=(x,y)=>round1(Math.hypot(...vcBy(k,L.w/2-x/4,L.h/2-y/4,x/2,y/2)));return {sh_x:round1(a[0]),sh_y:round1(a[1]),sh_w:by(L.w,0),sh_h:by(0,L.h)}};
  return M?vcAddShape(M,form,g,label):mskEach(label,o=>{L=o;mskDraw(L,form,g(),label)})}
// free from its parent, or tied to a layer: it stays where it is
function mskParent(M,uid){const N={...M,parent:uid};if((M.parent||null)===(uid||null))return;Object.assign(N,lyParState(M));N.effects=M.effects;lySetParent(N,uid);if(!N.parent)N.parent=null;const p=vcMaskPick.get(M);mskStep(uid?'parent mask':'clear mask parent',()=>{mskSwap(M,N);if(p)vcMaskPick.set(N,p)})}
// layers that go away (deleted, moved into a comp): the masks tied to them stay where they are
function mskOrphan(gone){const g=new Set(gone.map(L=>L.uid));for(const M of mskAll())if(M.parent&&g.has(M.parent)){const N={...M};lySetParent(N,null);N.parent=null;mskSwap(M,N)}}
// a layer is copied (duplicate, split, Alt+drag): masks that follow it are copied along, so each layer can move with its own
function mskCopyFor(L,N){for(const M of mskAll().filter(M=>M.parent===L.uid)){const es=(N.effects||[]).filter(e=>e.values.mask===M.uid);if(!es.length)continue;
    const C=mskAdd(mskMake({...structuredClone(M),uid:undefined,name:undefined}));C.parent=N.uid;for(const e of es)e.values.mask=C.uid}}
{const f=mskMake;mskMake=function(o){const M=f({});for(const k in o)if(o[k]!==undefined)M[k]=o[k];return M}}
// pre-compose: what the moved layers use goes along; a mask the others still use is there twice after that
function mskMove(ts,fields,shift){const uids=new Set(ts.flatMap(L=>(L.effects||[]).map(e=>e.values.mask).filter(Boolean))),used=mskAll().filter(M=>uids.has(M.uid));if(!used.length)return;
  fields.masks=used.map(M=>{const N=structuredClone(M);if(N.parent&&!ts.some(L=>L.uid===N.parent)){lySetParent(N,null);N.parent=null}if(shift&&N.keys)for(const g in N.keys)for(const k of N.keys[g])k.f-=shift;return N});
  const left=new Set(layers.filter(L=>!ts.includes(L)).flatMap(L=>(L.effects||[]).map(e=>e.values.mask)));comp.masks=mskAll().filter(M=>!uids.has(M.uid)||left.has(M.uid))}

// ---------- painting in a mask (brushtool.js) ----------
// Brush = more is seen, Eraser = less. A stroke goes into the picked brush source, else the last source if that is a brush, else a new one
function mskPaintAt(){const L=sel;if(!L||L===comp||!layers.includes(L)||!L.effects)return null;const M=mskActive(),e=L.effects.find(x=>x.uid===P.selected),empty=!M&&e&&e.effect==='mask';if(!M&&!empty)return null;
  if(tlLocked(L))return {no:'Track is locked'};if(!inTime(L))return {no:T>=L.in&&T<L.out?'Layer is hidden':'Playhead is outside the layer'};
  if(pdErase()&&(empty||!mskLive(M).length))return {no:'Nothing to erase in this mask'};if(empty)return {empty:L};
  const br=x=>x&&x.enabled&&x.values.sh_form==='brush',es=vcShapes(M),src=es.findLast(x=>vcPicked(M).includes(x.uid)&&br(x))||(br(es[es.length-1])?es[es.length-1]:null);return {M,src}}
// how comp px become the source's px. A new source has its middle where the first stroke starts
function mskPaintIn({M,src},p){if(!src){const a=vcAp(vcInv(vcW(M)),p.x,p.y);src=vcMakeShape(M,'brush',{sh_x:round1(a[0]),sh_y:round1(a[1])})}
  const I=vcInv(vcSM(M,src));return {src,k:vcArea(I,p.x,p.y),at:(x,y)=>vcAp(I,x,y),erase:pdErase()!==(src.values.sh_combine==='subtract')}}
const mskStroke=s=>{s.pts=Float32Array.from(s.pts);s.color='#FFFFFF';return Strokes.add(s).id}; // tokens-ok: a mask is white
function mskPaintDone(M,src,s){const id=mskStroke(s),fresh=!M.effects.includes(src);vcEdit(M,pdErase()?'erase in mask':'paint mask',()=>{if(fresh)M.effects=[...M.effects,src];src.values.sh_ids=[...src.values.sh_ids,id]});if(fresh)vcPick(M,[src.uid])}
function mskPaintNew(L,s){const I=vcInv(vcW(L)),k=vcArea(I,s.pts[0],s.pts[1]),o=vcAp(I,s.pts[0],s.pts[1]).map(round1);for(let i=0;i<s.pts.length;i+=3){const q=vcAp(I,s.pts[i],s.pts[i+1]);s.pts[i]=q[0]-o[0];s.pts[i+1]=q[1]-o[1]}s.size*=k;mskDraw(L,'brush',{sh_x:o[0],sh_y:o[1],sh_ids:[mskStroke(s)]},'paint mask')}
const mskPaintIds=()=>COMPS.flatMap(c=>(ncFields(c).masks||[]).flatMap(M=>M.effects.flatMap(e=>e.values.sh_ids||[])));

// ---------- the Mask field ----------
function mskMenu(x,y,w,cur,pick,o={}){ngSearchMenu(x,y,w,'Search masks',()=>[...(o.none===false?[]:[{label:'None',cur:!cur,act:()=>pick(null)}]),
  ...mskAll().map(M=>({label:M.name,cur:M.uid===cur,count:mskUsers(M).length||undefined,act:()=>pick(M.uid)})),...(o.make?[{label:'New mask',act:o.make}]:[])])}
CONTROLS.mask=function(ctx){const b=el('button','dd');b.innerHTML=`<span></span>${ICON.chev}`;b.setAttribute('aria-label','Mask');const update=()=>{const M=mskGet(ctx.get());b.firstChild.textContent=M?M.name:'None'};
  b.addEventListener('click',()=>{const r=b.getBoundingClientRect(),L=sel,e=ctx.inst;mskMenu(r.left,r.bottom+4,r.width,ctx.get(),uid=>mskSetOn(L,e,uid,'mask'),{make:()=>mskNewOn(L,e)})});
  b.addEventListener('contextmenu',ev=>{const M=mskGet(ctx.get());if(!M)return;ev.preventDefault();ev.stopPropagation();const r=b.getBoundingClientRect();
    openMenu(ev.clientX,ev.clientY,[{label:'Rename…',action:()=>InlineName.open('mask',M.uid,{el:b.firstChild})},{label:'Make a copy for this one',disabled:mskUsers(M).length<2,action:()=>mskSingle(sel,ctx.inst)},'sep',{label:'Remove mask',danger:true,action:()=>mskSetOn(sel,ctx.inst,null,'remove mask')}])});
  return {el:b,update}};
// an empty mask for effect e: what is drawn next goes into it
function mskNewOn(L,e){mskOwn(L,e,'new mask',mskNewOne)}
function mskSingle(L,e){mskOwn(L,e,'copy mask',mskSingleOne)}
const mskOwn=(L,e,label,fn)=>fwEach(L,label,o=>{const x=o===L?e:fwTwin(L.effects,e,o);if(x)fn(o,x)});
function mskNewOne(L,e){AppHistory.group('new mask',()=>{const from=stateOf(L),M=mskAdd(mskMake({parent:L.uid}));e.values.mask=M.uid;pushUndo(L,from,stateOf(L),'new mask')});afterLayerEdit()}
function mskSingleOne(L,e){const M=mskOf(e);if(!M)return;AppHistory.group('copy mask',()=>{const from=stateOf(L),C=mskAdd(mskMake({...structuredClone(M),uid:undefined,name:undefined}));e.values.mask=C.uid;pushUndo(L,from,stateOf(L),'copy mask')});afterLayerEdit()}
InlineName.kind('mask',{obj:mskGet,get:id=>mskGet(id)?.name??null,set:(id,v)=>{const M=mskGet(id);if(M)mskStep('rename mask',()=>{const N=mskSwap(M,{...M,name:v});vcMaskPick.set(N,vcMaskPick.get(M)||[])})}});
const mskShapeAt=uid=>{for(const M of mskAll()){const e=M.effects.find(x=>x.uid===uid);if(e)return {M:mskActive()?.effects.some(x=>x.uid===uid)?mskActive():M,e}}return null};
InlineName.kind('mskshape',{picked:uid=>{const M=uid&&mskShapeAt(uid)?.M;if(!M)return null;const was=vcPicked(M);return {keys:was.map(u=>'mskshape:'+u),back:()=>vcPick(mskGet(M.uid)||M,was)}},
  orig:uid=>{const a=mskShapeAt(uid);return a?lbl('enum.sh_form.'+a.e.values.sh_form):null},get:uid=>mskShapeAt(uid)?.e.name??null,set:(uid,v)=>{const a=mskShapeAt(uid);if(a)vcEdit(a.M,'rename shape',()=>{vcShape(a.M,uid).name=v})}});

// ---------- in Properties: the field, this user's own values, then the shapes everybody shares ----------
const mskP=id=>MASK_PARAMS.find(p=>p.id===id);
function mskRows(e,box){box.append(paramRow(e,mskP('mask')));if(!mskOf(e))return;for(const id of ['mask_feather','mask_expand','mask_invert','mask_op'])box.append(paramRow(e,mskP(id)))}
function mskBody(e,box){mskRows(e,box);const M=mskOf(e);if(M)mskShared(M,box)}
function mskShared(M,box){const pick=vcPicked(M),es=vcShapes(M);
  if(es.length){const list=el('div','msklist');
    for(const e of es){const r=el('div','plrow'+(pick.includes(e.uid)?' sel':'')+(e.enabled?'':' off'));r.dataset.key=e.uid;const ic=el('span','plico');ic.innerHTML=vcIcon(e);const nm=el('span','plname'),t=el('span');t.textContent=fxName(e);InlineName.mark(t,'mskshape',e.uid);nm.append(t);
      const mode=el('button','dd mskmode');mode.innerHTML=`<span></span>${ICON.chev}`;mode.firstChild.textContent=lbl('enum.sh_combine.'+e.values.sh_combine);mode.setAttribute('aria-label','Mode of '+fxName(e));
      const stop=ev=>ev.stopPropagation();mode.addEventListener('pointerdown',stop);mode.addEventListener('mousedown',stop);
      mode.addEventListener('click',ev=>{ev.stopPropagation();const q=mode.getBoundingClientRect(),v0=e.values.sh_combine,put=v=>{e.values.sh_combine=v;dirty=true};
        openMenu(q.right-120,q.bottom+4,MSK_MODES.map(m=>({label:lbl('enum.sh_combine.'+m),checked:m===v0,hover:()=>put(m),action:()=>{put(v0);vcEdit(M,'mask mode',()=>{for(const x of vcSet(M,vcShape(M,e.uid)))x.values.sh_combine=m})}})),{values:true,onLeave:()=>put(v0),onClose:c=>{if(!c)put(v0)}})});
      const eye=el('button','tl-pb pleye');eye.innerHTML=e.enabled?TL_EYE:TL_EYE_OFF;eye.dataset.tip=e.enabled?'Turn shape off':'Turn shape on';eye.setAttribute('aria-label',eye.dataset.tip);eye.addEventListener('pointerdown',stop);eye.addEventListener('mousedown',stop);
      eye.addEventListener('click',ev=>{ev.stopPropagation();vcEdit(M,e.enabled?'turn off shape':'turn on shape',()=>{const x=vcShape(M,e.uid);x.enabled=!x.enabled})});r.append(ic,nm,mode,eye);
      r.addEventListener('mousedown',ev=>{if(ev.button===0)ev.stopPropagation()});
      r.addEventListener('pointerdown',ev=>{if(ev.button!==0)return;fxFocus=true;const add=ev.ctrlKey||ev.metaKey,was=vcPicked(M);if(add){vcPick(M,was.includes(e.uid)?was.filter(u=>u!==e.uid):[...was,e.uid]);return}
        const uids=was.includes(e.uid)?was:[e.uid];sortDrag(ev,{key:e.uid,moved:()=>uids,tap:()=>vcPick(M,[e.uid]),box:()=>document.querySelector('.pldet'),items:()=>[...document.querySelectorAll('.msklist .plrow')].map(n=>({key:n.dataset.key,els:[n]})),
          drop:order=>vcEdit(M,'move shape',()=>{M.effects=sortApply(M.effects,x=>x.uid,order)})})});
      r.addEventListener('contextmenu',ev=>{ev.preventDefault();ev.stopPropagation();vcMenu(M,vcShape(M,e.uid),ev.clientX,ev.clientY)});list.append(r)}
    box.append(list);const e=es.findLast(x=>pick.includes(x.uid));if(e)vcBody(M,e,box)}
  box.append(el('div','rowgap'));const O=()=>mskGet(M.uid)||M;
  box.append(makeRow('Mask parent','',[{p:{id:'mask_parent',type:'layer',default:null},label:'Mask parent',get:()=>O().parent,base:()=>null,begin(){},set(){},commit(){},change:v=>mskParent(O(),v),reset:()=>mskParent(O(),null)}]))}
// feather of the picked points (Direct selection): shared by all users, their own Feather comes on top
function mskPointRow(H,e,box){const on=()=>vcShapes(H).filter(x=>vcSelOf(H,x).size&&!x.values.sh_mods.length);if(!on().length)return;let from=null;
  const get=()=>{const x=on()[0];if(!x)return 0;return vcBase(x.values).p[[...vcSelOf(H,x)][0]]?.[6]||0},set=v=>{for(const x of on()){const s=vcSelOf(H,x);vcToPath(H,x);const Q=x.values.sh_path;x.values.sh_path={c:Q.c,p:Q.p.map((q,i)=>s.has(i)?[...q.slice(0,6),Math.max(0,v)]:q)}}dirty=true;panelRefresh()};
  const c={p:txaNum('point_feather','px',0,{min:0,snap:5}),label:'Point feather',get,base:()=>0,begin:()=>{from??=stateOf(H)},set,commit:()=>{if(!from)return;const f=from;from=null;pushUndo(H,f,stateOf(H),'point feather');panelRefresh();tlRender(true)},change:v=>{c.begin();set(v);c.commit()},reset:()=>c.change(0)};
  box.append(makeRow('Point feather','',[c]))}
LABELS['param.point_feather']='Point feather';
// in the viewer: how far the points' feather reaches
function mskOverlay(H,scr){for(const e of vcShapes(H)){if(!e.enabled||!mskFeathered(e.values)||e.values.sh_mods.length)continue;const cv2=[],g={beginPath(){this.p=[]},moveTo(x,y){this.p.push([x,y])},lineTo(x,y){this.p.push([x,y])},closePath(){},fill(){cv2.push(this.p)}};mskRings(g,vcSM(H,e),e.values.sh_path);
    oc.beginPath();cv2[0].forEach((q,i)=>oc[i?'lineTo':'moveTo'](...scr(...q)));oc.closePath();oc.lineWidth=dpr;oc.strokeStyle=col.muted;oc.stroke()}}

// ---------- the timeline: a mask's keys are rows of every effect that uses it, and can be edited in any of them ----------
const mskKeyG=(M,g)=>'msk.'+M.uid+'.'+g;
function mskKeyOwn(L,g){if(typeof g!=='string'||!g.startsWith('msk.'))return [L,g];const i=g.indexOf('.',4);return [mskGet(g.slice(4,i)),g.slice(i+1)]}
{const f=ngKeyOwn;ngKeyOwn=(L,g)=>typeof g==='string'&&g.startsWith('msk.')?mskKeyOwn(L,g):f(L,g)}
// the rows: every path, and what else is keyed
function mskKeyRows(e){const M=mskFx(e)?mskOf(e):null;if(!M)return [];return vcShapes(M).flatMap(s=>effectRowKeys(s).filter(g=>g.endsWith('.sh_path')||M.keys&&M.keys[g]?.length).map(g=>{fxKReg(mskKeyG(M,g),KLABEL[g]);return mskKeyG(M,g)}))}
function mskRowParts(g){const [M,k]=mskKeyOwn(null,g),s=M&&fxKInst(M,k);return s?[[fxName(s),['mskshape',s.uid]],[KLABEL[k]]]:[]}
function mskRowMark(g){const [M]=mskKeyOwn(null,g),n=M?mskUsers(M).length:0;if(n<2)return null;const m=el('span','tl-ico tl-ng');m.innerHTML=cmdIcon('effect.mask');m.dataset.tip=M.name+', shared by '+n+' effects';return m}
const mskKeyed=()=>mskAll().filter(M=>M.keys&&mskUsers(M).length);
const mskRowsSig=()=>mskReady?JSON.stringify(mskAll().map(M=>[M.uid,M.keys,mskUsers(M).length,M.effects.map(e=>[e.uid,e.name,e.values.sh_form])])):'';

// ---------- commands ----------
const mskFree=()=>mskAll().filter(M=>!mskUsers(M).length);
function mskLink(){if(!mskAll().length)return;const L=sel,[x,y]=lastPtr;mskMenu(x-110,y,220,null,uid=>{const from=stateOf(L),e=newInstance('mask');e.values.mask=uid;L.effects=[...L.effects,e];P.selected=e.uid;L.pick=[e.uid];L.view=e.uid;pushUndo(L,from,stateOf(L),'link mask');afterLayerEdit()},{none:false})}
{const panels=['viewer','timeline','properties'];COMMANDS.push(
  {id:'mask.new',name:'New mask',aliases:['mask','matte','cut','roto','add'],panels,run:()=>{if(sel&&mskCan(sel))mskEach('new mask',L=>{const b=boxOf(L);mskDraw(L,'rect',{sh_x:round1((b[0]+b[2])/2),sh_y:round1((b[1]+b[3])/2),sh_w:round1(b[2]-b[0]),sh_h:round1(b[3]-b[1])})})}},
  {id:'mask.gradient',name:'Gradient mask',aliases:['mask','gradient','fade','ramp','soft'],panels,run:()=>mskSource('gradient','gradient mask')},
  {id:'mask.brush',name:'Brush mask',aliases:['mask','paint','brush','roto','draw','erase'],panels,run:()=>{if(!sel||!mskCan(sel))return;const e=sel.effects.find(x=>x.uid===P.selected);if(!mskActive()&&!(e&&e.effect==='mask'))mskDraw(sel,null,null,'brush mask');ViewTools.set('brush')}},
  {id:'mask.layer',name:'Mask from layer',aliases:['mask','matte','track matte','luma','alpha','brightness','layer'],panels,run:()=>mskSource('layer','mask from layer')},
  {id:'mask.link',name:'Link existing mask',aliases:['mask','link','share','reuse','same'],panels,run:mskLink},
  {id:'mask.follow',name:'Mask follows the layer',aliases:['mask','parent','unlink','attach','stick','free'],panels,checked:()=>{const M=mskActive();return !!M&&M.parent===sel.uid},run:()=>{const M=mskActive();if(M)mskParent(M,M.parent===sel.uid?null:sel.uid)}},
  {id:'mask.purge',name:'Purge unused masks',aliases:['mask','delete','clean','remove','unused'],panels,run:()=>{const n=mskFree();if(n.length)mskStep(n.length>1?'purge masks':'purge mask',()=>{comp.masks=mskAll().filter(M=>!n.includes(M))})}})}
