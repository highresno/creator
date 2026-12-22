// ---------- the VIEWER'S TOOLS: one registry (Magnus 2026-12-23, threads brush, masks and pie menu) ----------
// One tool is active at a time; 'select' is the resting one. The timeline has its own list (TL_TOOLS, tltools.js).
//   ViewTools.add({id, label, icon, key, cmd, name, aliases, group,   what it is (key: a letter Magnus approved; cmd: its command)
//     on(), off(), changed(),          switched to / away from; changed = another comp or layer was picked while it is active
//     down(ev,p), right(ev,p),         a left / right press. Return {move(ev,p), up(ev,p), cancel()} to follow the drag
//     hover(ev,p), leave(), dbl(ev,p), menu(ev,p),   no button down; the pointer left; double-click; right-click
//     key(ev),                         a key before the app's own keys: return true when it was used
//     overlay(oc,p,scr), quiet})       draws over the picture (scr: comp px -> screen px); quiet = the layer's handles are away
//   ViewTools.set(id), .cur, .get(id), .list() in the order added, .onChange(fn), .busy()
// p = {x, y} in comp px, {sx, sy} in screen px, zoom. The tool gets the pointer before handles, layers and menus, with every
// modifier. Middle button, wheel and the panel's own buttons stay the viewer's. Esc or a right-click cancels a drag (opCancel);
// Esc without a drag goes back to Selection. The pointer is always the arrow with the tool's icon in a box beside it (canvas.html): a tool
// never sets a cursor, but its overlay may draw round the tip. The tools show in the pie on Q (viewPie) by themselves, in PIE_ORDER.
var ViewTools=(()=>{
  const all=[],subs=[];let cur='select',op=null,stamp='',last=null,eat=false;
  const host=$('viewerHost'),get=id=>all.find(t=>t.id===id),now=()=>get(cur);
  const own=()=>cur!=='select'&&cur!=='text'; // the text tool keeps its own handling (text.js)
  const at=ev=>{const r=cv.getBoundingClientRect(),sx=(ev.clientX-r.left)*dpr,sy=(ev.clientY-r.top)*dpr,[x,y]=worldAt(sx,sy);return {x,y,sx,sy,zoom:shown(performance.now()).zoom}};
  const tell=()=>{for(const f of subs)f(cur)};
  const mark=()=>{const L=COMPS[compCur];return (L?L.id:'')+'|'+(sel&&sel!==comp?sel.uid:'')};
  function set(id){if(!get(id)||id===cur)return;if(op)op.end(false);const was=now();
    if(cur==='text')txTool(false);else{cur='select';was.off&&was.off()}
    cur=id;stamp=mark();setGizmoCursor(null);hover=null;cv.classList.remove('over');
    if(id==='text')txTool(true);else{const t=now();t.on&&t.on()}
    dirty=true;tell()}
  // text.js switches itself on and off
  function note(id,on){const to=on?id:'select';if(on?cur===id:cur!==id)return;if(on&&own()){const was=now();cur='select';was.off&&was.off()}cur=to;tell()}
  function follow(ev,h,button){const id=ev.pointerId,mine=e=>e.pointerId===id;try{cv.setPointerCapture(id)}catch(_){}
    const move=e=>{if(!mine(e))return;e.stopPropagation();last=at(e);h.move&&h.move(e,last)},
      up=e=>{if(!mine(e)||e.button!==button)return;e.stopPropagation();end(true,e)},lost=e=>{if(mine(e))end(false)};
    const end=(ok,e)=>{if(op!==me)return;op=null;if(opCancel===cancel)opCancel=null;removeEventListener('pointermove',move,true);removeEventListener('pointerup',up,true);removeEventListener('pointercancel',lost,true);
      try{cv.releasePointerCapture(id)}catch(_){}
      if(ok)h.up&&h.up(e,at(e));else h.cancel&&h.cancel();dirty=true};
    const me=op={end},cancel=opCancel=()=>end(false);
    addEventListener('pointermove',move,true);addEventListener('pointerup',up,true);addEventListener('pointercancel',lost,true)}
  host.addEventListener('pointerdown',ev=>{if(!own()||ev.target!==cv||mv||drag||spaceDown||ev.button!==0&&ev.button!==2)return;
    ev.stopPropagation();ev.preventDefault();if(op)return;cv.focus({preventScroll:true});fxFocus=false;last=at(ev);mouse=[last.sx,last.sy];
    const t=now(),h=ev.button?t.right&&t.right(ev,last):t.down&&t.down(ev,last);if(ev.button)eat=!!h;
    if(h&&typeof h==='object')follow(ev,h,ev.button)},true);
  host.addEventListener('pointermove',ev=>{if(!own()||mv||drag||op)return;if(ev.target!==cv){now().leave&&now().leave();return}
    ev.stopPropagation();last=at(ev);mouse=[last.sx,last.sy];if(S.rulers)dirty=true;updatePos(shown(performance.now()));if(!ev.buttons&&now().hover)now().hover(ev,last)},true);
  host.addEventListener('dblclick',ev=>{if(!own()||ev.target!==cv)return;ev.stopPropagation();if(now().dbl)now().dbl(ev,at(ev))},true);
  host.addEventListener('contextmenu',ev=>{if(!own()||ev.target!==cv)return;ev.stopPropagation();ev.preventDefault();if(eat||op){eat=false;return}if(now().menu)now().menu(ev,at(ev))},true);
  host.addEventListener('pointerleave',()=>{last=null;if(own()&&now().leave)now().leave()});
  // called first by kmDown (keymap.js)
  function key(ev,panel){if(!own())return false;
    if(op){if(ev.key==='Escape')op.end(false);ev.preventDefault();return true}
    if(now().key&&now().key(ev))return ev.preventDefault(),true;
    if(ev.key==='Escape'&&(panel==='viewer'||!panel)){ev.preventDefault();set('select');return true}
    return false}
  // called by every paint
  function draw(oc,c,ox,oy){if(!own())return;const m=mark(),t=now();if(m!==stamp){stamp=m;t.changed&&t.changed()}
    if(t.overlay&&!clean)t.overlay(oc,last,(x,y)=>[ox+x*c.zoom,oy+y*c.zoom])}
  function add(t){all.push(t);if(!t.cmd)return t;
    const run=()=>set(t.id);COMMANDS.push({id:t.cmd,name:t.name||t.label,...(t.key?{kbd:t.key}:{}),aliases:t.aliases||[],panels:['viewer'],checked:()=>cur===t.id,run});
    if(t.key)KEYMAP.push({verb:t.label,k:t.key,code:'Key'+t.key,mods:'',run:{viewer:run},do:{viewer:t.does||t.label}});return t}
  add({id:'select',label:'Selection',key:'V',icon:cmdIcon('tool.select')});add({id:'text',label:'Text',key:'T',icon:cmdIcon('text.new')});
  const icon=id=>{const t=get(id);return t.icon||(t.cmd?cmdIcon(t.cmd):'')};
  return {add,set,get,icon,note,key,draw,list:()=>[...all],get cur(){return cur},busy:()=>!!op,quiet:()=>own()&&!!now().quiet,onChange:f=>{subs.push(f)}}})();
// ---------- Q over the viewer: the same pie as in the timeline (toolpie.js), and a button in the viewer's header ----------
// The place of each tool, by id or group; tools with the same group share a slot. A tool not named here comes before Text.
const PIE_ORDER=['select','points','pen','shapes','brush','eraser'];
function viewPie(at,code){const slots=[],rank=t=>{if(t.id==='text')return 99;const i=PIE_ORDER.findIndex(k=>k===t.id||k===t.group);return i<0?50:i};
  for(const t of ViewTools.list().sort((a,b)=>rank(a)-rank(b))){const it={id:t.id,label:t.label,key:t.key||'',icon:ViewTools.icon(t.id)},s=t.group&&slots.find(s=>s.group===t.group);if(s)s.push(it);else slots.push(Object.assign([it],{group:t.group}))}
  ToolPie.open({slots,cur:ViewTools.cur,pick:ViewTools.set,...at,code})}
const vhTool=toolBtn(at=>viewPie(at)),vhToolShow=()=>{vhTool.show({...ViewTools.get(ViewTools.cur),icon:ViewTools.icon(ViewTools.cur)});updToolBox()};
ViewTools.onChange(vhToolShow);vhToolShow();vhComp.before(vhTool);
