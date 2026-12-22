// ---------- ONE inline rename for the whole app (Magnus 2026-12-21) ----------
// Every name the user can change is renamed the same way: double-click the NAME, type where the text stands, left aligned.
// Enter / click outside keeps, Esc cancels. Double-click the rest of the thing still does what it always did.
//   InlineName.kind('layer', {get(id) -> name or null (= cannot be renamed), set(id, name), empty, start(id)}) start = take back what the first press began
//   InlineName.mark(el, 'layer', id)   the element that shows the name (or data-rn="layer:id" in HTML strings)
//   InlineName.open('layer', id, {el, within, at}) from F2, menus and commands
// Everything renamed remembers its original name: hover the name, Backspace = the original again (same gesture as values).
//   obj(id) -> the object that carries the name; its first name is kept there as name0 (saved with the project)
//   orig(id) -> the original when it is known without that (an effect's type, T1); undefined = use name0. reset(id, name) = more than set()
// The field lies on top of the text (never inside the row), so a panel may rebuild under it without losing what is typed.
// Panels rebuild between the two presses, so a double-click is two presses on the same NAME, not on the same element.
window.InlineName=(()=>{
  const DBL=400,SLOP=6,kinds={},PADX=5;
  let cur=null,tap={k:'',t:0,x:0,y:0},eat=null;
  const split=k=>{const i=k.indexOf(':');return [k.slice(0,i),k.slice(i+1)]};
  const nameAt=e=>{const t=e.composedPath()[0];return t&&t.closest?t.closest('[data-rn]'):null};
  const roots=()=>[document,...[...document.querySelectorAll('#mediaHost,#mediaHead,#mediaPop')].map(h=>h.shadowRoot).filter(Boolean)];
  const shown=x=>{const r=x.getBoundingClientRect();return x.isConnected&&x.getClientRects().length>0&&r.right>0&&r.bottom>0&&r.left<innerWidth&&r.top<innerHeight};
  // where a name stands now: the one nearest the pointer, in the panel `within` (a selector) if it is there
  function find(type,id,{within,at}={}){const all=roots().flatMap(r=>[...r.querySelectorAll(`[data-rn="${CSS.escape(type+':'+id)}"]`)]).filter(shown);
    const inn=within?all.filter(x=>x.closest(within)):[],list=inn.length?inn:all,d=x=>{const r=x.getBoundingClientRect();return at?Math.hypot(Math.max(r.left-at[0],0,at[0]-r.right),Math.max(r.top-at[1],0,at[1]-r.bottom)):0};
    return list.sort((a,b)=>d(a)-d(b))[0]||null}
  const up=n=>n.parentElement||(n.getRootNode().host||null);
  function place(inp,src,at){
    let x=at?at[0]:innerWidth/2,y=at?at[1]:innerHeight/2,h=0,w=0,edge=innerWidth,left=0;
    if(src){const cs=getComputedStyle(src),r=src.getBoundingClientRect(),k=src.offsetHeight?r.height/src.offsetHeight:1; // k = the zoom of a node canvas
      const rg=document.createRange();rg.selectNodeContents(src);const t=src.textContent?rg.getBoundingClientRect():r;
      x=t.width?t.left:r.left;y=(t.height?t.top+t.height/2:r.top+r.height/2);h=r.height;w=Math.min(t.width,r.width);
      for(const p of ['fontFamily','fontWeight','letterSpacing'])inp.style[p]=cs[p];
      inp.style.fontSize=Math.max(11,parseFloat(cs.fontSize)*k)+'px'; // a zoomed-out node stays readable while you type
      for(let n=src;n;n=up(n))if(n.matches('.tl-tracks,.area,.c-picker')){const a=n.getBoundingClientRect();edge=Math.min(edge,a.right);left=Math.max(left,a.left);if(!n.matches('.tl-tracks'))break}}
    h=Math.max(h,parseFloat(getComputedStyle(inp).fontSize)*1.5);
    x=Math.max(x,left+PADX+1);
    inp.style.height=h+'px';inp.style.top=y-h/2+'px';inp.style.left=x-PADX-1+'px';inp.style.paddingInline=PADX+'px';
    const c=document.createElement('canvas').getContext('2d'),cs=getComputedStyle(inp);c.font=`${cs.fontWeight} ${cs.fontSize} ${cs.fontFamily}`;
    // as wide as the text, never narrower than the name it covers, never past its panel
    return ()=>{const want=Math.max(w+2*PADX+4,c.measureText(inp.value).width*1.03+2*PADX+16,72);inp.style.width=Math.max(56,Math.min(want,edge-x+PADX-3))+'px'}}
  function open(type,id,o={}){
    const kd=kinds[type];if(!kd)return false;if(cur)cur(true);
    const value=kd.get(id);if(value==null)return false;
    const src=o.el&&shown(o.el)?o.el:find(type,id,o);
    const inp=document.createElement('input');inp.className='c-rename';inp.value=value;inp.spellcheck=false;inp.autocomplete='off';inp.setAttribute('aria-label','Name');
    document.body.append(inp);const fit=place(inp,src,o.at);fit();inp.addEventListener('input',fit);
    let ready=false,done=false;
    const end=ok=>{if(done)return;done=true;cur=null;removeEventListener('wheel',away,true);removeEventListener('resize',away);
      const v=inp.value.trim();inp.remove();if(ok&&v!==value&&(v||kd.empty)){keep(kd,id,value);kd.set(id,v)}};
    const away=e=>{if(e.target!==inp)end(true)};
    cur=end;end.inp=inp;end.at=performance.now();
    inp.addEventListener('keydown',e=>{e.stopPropagation();if(e.isComposing)return;
      if(e.key==='Enter'||e.key==='Tab'){e.preventDefault();end(true)}else if(e.key==='Escape'){e.preventDefault();end(false)}});
    inp.addEventListener('keyup',e=>e.stopPropagation());
    inp.addEventListener('blur',()=>{if(ready)end(true)}); // a menu or search box that closes takes the focus for a moment
    addEventListener('wheel',away,true);addEventListener('resize',away);
    inp.focus();inp.select();
    requestAnimationFrame(()=>{if(done)return;if(document.activeElement!==inp){inp.focus();inp.select()}ready=true});
    return true}
  function keep(kd,id,name){const o=kd.obj&&kd.obj(id);if(o&&o.name0==null)o.name0=name}
  const orig=(kd,id)=>(kd.orig&&kd.orig(id))??(kd.obj&&kd.obj(id)?.name0)??null;
  // back to the original name; false = nothing to reset (not renamed, locked, original unknown)
  function canReset(type,id){const kd=kinds[type],now=kd?kd.get(id):null;if(now==null||cur)return false;const o=orig(kd,id);return o!=null&&o!==now}
  function reset(type,id){if(!canReset(type,id))return false;const kd=kinds[type];(kd.reset||kd.set)(id,orig(kd,id));return true}
  const can=(type,id)=>kinds[type]?.get(id)!=null; // false = it has no name that can be changed now
  // the name under a point, also inside the media browser's shadow roots
  function at(x,y){let el=document.elementFromPoint(x,y);while(el&&el.shadowRoot){const i=el.shadowRoot.elementFromPoint(x,y);if(!i||i===el)break;el=i}
    const n=el&&el.closest('[data-rn]');return n?{el:n,type:split(n.dataset.rn)[0],id:split(n.dataset.rn)[1]}:null}
  // Backspace over a name. The label of a value row in Properties resets its VALUE, as every other row there (a linked value has nothing to reset, so there it is the name)
  function resetAt(x,y){const n=at(x,y);return !!n&&!n.el.closest('.prow:not(.ng-lock) .plabel')&&reset(n.type,n.id)}
  const mods=e=>e.ctrlKey||e.metaKey||e.altKey||e.shiftKey;
  addEventListener('pointerdown',e=>{
    eat=null;if(cur){if(e.composedPath()[0]===cur.inp){e.stopImmediatePropagation();
      if(performance.now()-cur.at<DBL){const p=cur.inp;p.addEventListener('mousedown',ev=>{ev.preventDefault();p.select()},{once:true})}return} // where one click already opens the name, the second press of a double-click keeps it all selected
    cur(true)} // a press outside keeps the name, then does its own thing
    const el=e.button===0&&!mods(e)?nameAt(e):null,k=el?el.dataset.rn:'',now=performance.now();
    if(!k||tap.k!==k||now-tap.t>=DBL||Math.hypot(e.clientX-tap.x,e.clientY-tap.y)>SLOP){tap={k,t:now,x:e.clientX,y:e.clientY};return}
    const [type,id]=split(k);tap={k:'',t:0,x:0,y:0};
    if(!kinds[type]||kinds[type].get(id)==null)return;
    e.stopImmediatePropagation();eat={type,id}},true); // no preventDefault here: it would swallow the mouse events below
  // the rest of the second press belongs to the rename: nothing under it may also react
  for(const t of ['mousedown','pointerup','mouseup','click','dblclick'])addEventListener(t,e=>{
    if(!eat)return;
    if(t!=='pointerup')e.preventDefault();e.stopImmediatePropagation();
    if(t==='mouseup'){const p=eat,at=[e.clientX,e.clientY];setTimeout(()=>{const kd=kinds[p.type];if(kd.start)kd.start(p.id);open(p.type,p.id,{at})})}},true);
  return {kind:(type,o)=>{kinds[type]=o},open,find,at,can,canReset,reset,resetAt,mark:(el,type,id)=>{el.dataset.rn=type+':'+id;return el},get active(){return !!cur}}
})();
