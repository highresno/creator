// ---------- Properties = the LIST version (Magnus 2026-12-21, V2 of "Prototype - Properties") ----------
// Under the layer head: a list on the left (Transform, which starts with Blend + Opacity, then every effect in render order) and the
// picked block(s) on the right, always open. Click = show that one, Ctrl+click = add / remove. Picking an effect in the
// timeline (its group header) picks it here too. Transform and a text layer's Text are a fixed section above the divider;
// the effects below it are sorted by dragging (reorder.js), all picked ones together. The list's width is dragged at its edge; N over Properties hides/shows it.
let plOpen=(()=>{try{return localStorage.getItem('create.proto.plist')!=='0'}catch(e){return true}})();
let plW=(()=>{try{return +localStorage.getItem('create.proto.plistw')||168}catch(e){return 168}})();
let plForce=false; // effectBlock draws open while the list builds its blocks
function plKeys(L){return ['transform',...L.effects.map(e=>e.uid)]} // no Layer section: Blend + Opacity lead Transform (Magnus 2026-12-21)
function plPick(L){const ok=plKeys(L);let p=(L.pick||['transform']).filter(k=>ok.includes(k));if(!p.length)p=['transform'];
  if(P.selected&&ok.includes(P.selected)&&!p.includes(P.selected))p=[P.selected]; // picked elsewhere (timeline header)
  L.pick=p;return p}
function plHead(txt){const h=el('div','plhead');h.textContent=txt;return h}
function propsList(body){const L=sel,pick=plPick(L);
  const w=el('div','plist'+(plOpen?'':' nolist'));w.style.setProperty('--plist-w',plW+'px');
  const list=el('div','pllist'),sp=el('div','plsplit'),det=el('div','pldet');w.append(list,sp,det);body.append(w);body.classList.add('haslist');
  const movable=e=>!!e&&!EFFECTS[e.effect].fixed,shape=e=>e.effect==='vshape',one=k=>L.effects.find(x=>x.uid===k); // shapes are sorted among themselves (vector.js)
  const item=(key,icon,name,e)=>{const r=el('div','plrow'+(pick.includes(key)?' sel':'')+(e&&!e.enabled?' off':''));r.dataset.key=key;
    const ic=el('span','plico');ic.innerHTML=icon||'';const nm=el('span','plname');{const t=el('span');t.textContent=name;if(e)InlineName.mark(t,'fx',e.uid);nm.append(t)}r.append(ic,nm);
    if(e&&!EFFECTS[e.effect].fixed){const mix=e.values?.amount;if(typeof mix==='number'&&mix<100){const m=el('span','plmix');m.textContent=Math.round(mix)+'%';r.append(m)}
      const eye=el('button','tl-pb pleye');eye.innerHTML=e.enabled?TL_EYE:TL_EYE_OFF;const tip=e.enabled?'Turn effect off':'Turn effect on';eye.dataset.tip=tip;eye.setAttribute('aria-label',tip);
      eye.addEventListener('mousedown',ev=>ev.stopPropagation());
      eye.addEventListener('click',ev=>{ev.stopPropagation();pChange((e.enabled?'turn off ':'turn on ')+lbl('effect.'+e.effect),()=>{e.enabled=!e.enabled},true);panelBuild();if(typeof tlRender==='function')tlRender(true)});r.append(eye)}
    r.addEventListener('mousedown',ev=>{if(ev.button!==0)return;ev.stopPropagation();
      if(!ev.ctrlKey&&!ev.metaKey&&pick.length>1&&pick.includes(key))return; // one of several picked: maybe a drag of them all, picked alone on release
      if(ev.ctrlKey||ev.metaKey){const i=pick.indexOf(key);if(i>=0&&pick.length>1)pick.splice(i,1);else if(i<0)pick.push(key)}else pick.splice(0,pick.length,key);
      picked()});
    const picked=()=>{const fx=pick.filter(k=>k!=='layer'&&k!=='transform');P.selected=fx.includes(key)?key:(fx[fx.length-1]||null);sel.view=P.selected;fxFocus=true;
      panelBuild();if(typeof tlRender==='function')tlRender(true)};
    r.addEventListener('pointerdown',ev=>{if(ev.ctrlKey||ev.metaKey||ev.target.closest('button'))return;
      const several=pick.length>1&&pick.includes(key),alone=()=>{if(several){pick.splice(0,pick.length,key);picked()}};
      if(!movable(e)){if(several)r.addEventListener('click',alone,{once:true});return}
      const uids=several?pick.filter(k=>movable(one(k))&&shape(one(k))===shape(e)):[key];
      sortDrag(ev,{key,moved:()=>uids,tap:alone,box:()=>document.querySelector('.pllist'),
        items:()=>[...document.querySelectorAll('.pllist .plrow')].filter(n=>movable(one(n.dataset.key))&&shape(one(n.dataset.key))===shape(e)).map(n=>({key:n.dataset.key,els:[n]})),
        drop:order=>fxReorder(L,order)})});
    if(e)r.addEventListener('contextmenu',ev=>{ev.preventDefault();ev.stopPropagation();selectFx(e.uid);effectMenu(e,ev.clientX,ev.clientY)});
    list.append(r)};
  item('transform',cmdIcon('layer.reset_position'),lbl('section.transform'));
  const fixed=L.effects.filter(vcFixed),free=L.effects.filter(e=>!vcFixed(e));
  for(const e of fixed)item(e.uid,fxIcon(e),fxName(e),e);
  if(free.length)list.append(el('div','pldiv'));
  for(const e of free)item(e.uid,cmdIcon('effect.'+e.effect),fxName(e),e);
  const {tfRows}=transformRows();
  const shapes=vcPicked(L),all=plKeys(L).filter(k=>pick.includes(k)&&!(shapes.includes(k)&&k!==shapes[shapes.length-1])); // several shapes are edited as one
  for(const k of all){
    if(k==='transform'){const b=el('div','plblock');b.append(plHead(lbl('section.transform')),...tfRows);det.append(b)}
    else{const e=L.effects.find(x=>x.uid===k);if(e){plForce=true;try{det.append(effectBlock(e))}finally{plForce=false}}}}
  if(plOpen&&all.length===1)for(const h of det.querySelectorAll('.plhead,.fxhead'))h.remove(); // the title is already in the list (Magnus): values start right at the top; on/off is the eye in the list
  sp.addEventListener('pointerdown',ev=>{if(ev.button!==0)return;ev.preventDefault();ev.stopPropagation();const x0=ev.clientX,w0=list.offsetWidth;document.body.classList.add('scrubbing');
    const mv=e2=>{plW=Math.max(96,Math.min(body.clientWidth-160,w0+e2.clientX-x0));w.style.setProperty('--plist-w',plW+'px')};
    const end=ok=>{removeEventListener('pointermove',mv);removeEventListener('pointerup',up);document.body.classList.remove('scrubbing');if(typeof opCancel!=='undefined')opCancel=null;
      if(!ok){plW=w0;w.style.setProperty('--plist-w',plW+'px')}try{localStorage.setItem('create.proto.plistw',String(plW))}catch(e){}};
    const up=()=>end(true);if(typeof opCancel!=='undefined')opCancel=()=>end(false); // right-click cancels (Magnus)
    addEventListener('pointermove',mv);addEventListener('pointerup',up)})}
// N over Properties = hide / show the list (Magnus: N opens and closes the side panels in every panel)
function togglePropertiesList(){
  plOpen=!plOpen;
  try{localStorage.setItem('create.proto.plist',plOpen?'1':'0')}catch{}
  panelBuild();
}
