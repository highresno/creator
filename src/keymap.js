// ===== GLOBAL SHORTCUT SYSTEM (Magnus 2026-12-21, thread "Plan one global shortcut system") =====
// RULES (every agent follows these unless Magnus asks for a specific change, and always tells him which keys it added):
// 1. One key per action, never two. Rare actions have no key: they live in Ctrl+Space search.
// 2. A plain key means the same verb in every panel (G move, S scale, R rotate, X delete, M mute, F focus, Num / solo).
//    A panel where a verb makes no sense may borrow that key for something of its own. Shift/Alt/Ctrl + key are free keys.
// 3. Keys belong to the PANEL TYPE (not the layout) and act on the selection in the panel under the pointer.
// 4. KEYMAP below is the one list of every key. Settings > Keys reads it. An entry with run{} is dispatched here
//    (km = keymap); one without run is still handled by older code and is listed so the docs stay complete.
//    Every action is also a command (COMMANDS) so search finds it.
var KM_PANELS=[['viewer','Viewer'],['timeline','Timeline'],['properties','Properties'],['nodes','Nodes'],['media','Media']];
var kmPanelName=p=>(KM_PANELS.find(x=>x[0]===p)||[0,'this panel'])[1];
function kmPanelAt(x,y){const at=document.elementFromPoint(x,y);if(!at)return null;
  for(const [id,p] of [['viewerHost','viewer'],['timelineHost','timeline'],['propsHost','properties'],['nodesHost','nodes'],['mediaHost','media']])if(at.closest('#'+id))return p;return null}
var kmSelLayers=()=>selSet.size?[...selSet]:sel&&sel!==comp?[sel]:[];
function kmFxSel(){if(!sel||sel===comp||!sel.effects)return [];const ids=new Set(sel.effects.map(e=>e.uid));
  let p=(sel.pick||[]).filter(k=>ids.has(k));if(!p.length&&P.selected&&ids.has(P.selected))p=[P.selected];return p.map(u=>sel.effects.find(e=>e.uid===u))}
var kmRefresh=()=>{dirty=true;panelBuild();if(typeof tlRender==='function')tlRender(true)};
// ---------- M = MUTE: out of the result (picture and sound). Layers, effects and nodes share the same verb ----------
function kmMuteLayers(){const ls=kmSelLayers().filter(L=>!tlLocked(L));if(!ls.length)return;const to=!ls.every(L=>L.muted);
  pushMulti(ls.map(L=>({L,from:{muted:!!L.muted},to:{muted:to}})),to?'mute':'unmute');for(const L of ls)L.muted=to;kmRefresh()}
function kmMuteFx(){const fx=kmFxSel().filter(e=>e.effect!=='text'); // the text itself is muted with its layer
  if(!fx.length)return;const to=fx.some(e=>e.enabled); // any on = turn all off
  pChange(to?'turn off effects':'turn on effects',()=>{for(const e of fx)e.enabled=!to},true);kmRefresh()}
function kmMuteNodes(){if(!ngSel.size)return;ngEdit('mute nodes',g=>{const ns=g.nodes.filter(n=>ngSel.has(n.id)&&n.type!=='in'&&n.type!=='out');const to=!ns.every(n=>n.muted);for(const n of ns)n.muted=to})}
// ---------- Num / = SOLO: everything selected alone, the rest off for now. Several solos can be on at once ----------
var kmFxSolo=new Set(),kmNgSolo=new Set(); // effect uids; graph id + ':' + node id
const soloEffectId=(layer,id)=>layer?.uid+':'+id;
var kmFxOn=(L,e)=>!kmFxSolo||!kmFxSolo.size||!L.effects.some(x=>kmFxSolo.has(soloEffectId(L,x.uid)))||kmFxSolo.has(soloEffectId(L,e.uid));
function kmSoloFx(){const fx=kmFxSel();if(!fx.length)return;const ids=fx.map(e=>soloEffectId(sel,e.uid));
  if(ids.every(u=>kmFxSolo.has(u)))for(const u of ids)kmFxSolo.delete(u);else{for(const e of sel.effects)kmFxSolo.delete(soloEffectId(sel,e.uid));for(const u of ids)kmFxSolo.add(u)}kmRefresh()}
function kmSoloNodes(){const t=ngTarget();if(!t||!ngSel.size)return;const ids=[...ngSel].map(id=>t.g.id+':'+id);
  if(ids.every(k=>kmNgSolo.has(k)))for(const k of ids)kmNgSolo.delete(k);else{for(const n of t.g.nodes)kmNgSolo.delete(t.g.id+':'+n.id);for(const k of ids)kmNgSolo.add(k)}dirty=true;ngDraw(true)}
function kmNgBypass(g,n){if(!kmNgSolo)return false;if(n.type==='in'||n.type==='out')return false;if(n.muted)return true;
  // a node inside a group is off when it, or the group it sits in, is left out by a solo in its own graph
  return kmNgSolo.size>0&&[n._src||g.id+':'+n.id,...(n._in||[])].some(key=>!kmNgSolo.has(key)&&kmNgSoloIn(key.split(':')[0]))}
function kmNgSoloIn(id){return [...kmNgSolo].some(k=>k.startsWith(id+':')&&ngNode(ngById(id),k.slice(id.length+1)))}
function kmSoloEndFx(){kmFxSolo.clear();kmRefresh()}
function kmSoloEndNodes(){kmNgSolo.clear();dirty=true;ngDraw(true)}
// the areas that show the dashed solo frame (timeline.js draws it, layer solo included)
function kmSoloAreas(){const out=[];if(!kmFxSolo)return out;const live=layers.some(L=>(L.effects||[]).some(e=>kmFxSolo.has(soloEffectId(L,e.uid))));
  const pa=live&&document.getElementById('propsHost').closest('.area');if(pa)out.push(pa);
  const na=kmNgSolo.size&&document.getElementById('nodesHost').closest('.area');if(na)out.push(na);return out}
// ---------- F = FOCUS: frame the selection; nothing selected (or F F) = everything ----------
var kmLastF=0;const kmFF=()=>{const now=performance.now(),two=now-kmLastF<350;kmLastF=two?0:now;return two};
function kmFocusNodes(){const all=kmFF()||!ngSel.size,t=ngTarget();if(all||!t)return ngFrame();
  const ds=[...ngWorld.querySelectorAll('.ng-node')].filter(d=>ngSel.has(d.dataset.id));if(!ds.length)return ngFrame();
  let x0=1e9,y0=1e9,x1=-1e9,y1=-1e9;for(const d of ds){const n=ngNode(t.g,d.dataset.id);x0=Math.min(x0,n.x);y0=Math.min(y0,n.y);x1=Math.max(x1,n.x+d.offsetWidth);y1=Math.max(y1,n.y+d.offsetHeight)}
  const W=ngView.clientWidth,H=ngView.clientHeight,m=40,z=Math.min(1.5,Math.max(.2,Math.min((W-2*m)/(x1-x0),(H-2*m)/(y1-y0))));ngCam={z,x:(W-(x1-x0)*z)/2-x0*z,y:(H-(y1-y0)*z)/2-y0*z};ngApplyCam()}
function kmFocusProps(){const all=kmFF(),h=document.getElementById('propsHost');
  const r=!all&&(h.querySelector('.plrow.sel:not([data-key="transform"]):not([data-key="layer"])')||h.querySelector('.plrow.sel'));
  if(r){r.scrollIntoView({block:'nearest'});const b=h.querySelector('.fx.sel,.fx:not(.collapsed)');if(b)b.scrollIntoView({block:'nearest'})}
  else for(const s of h.querySelectorAll('*'))if(s.scrollHeight>s.clientHeight+1&&getComputedStyle(s).overflowY!=='visible')s.scrollTop=0}
// ---------- UNDO / REDO: one history for the whole app (history.js), so the pointer's panel does not matter (Magnus 2026-12-22) ----------
function kmHistory(e,go){if(!opBusy(e))AppHistory[go]()} // never in the middle of a drag or a move
AppHistory.before(()=>{if(window.CreatePicker)CreatePicker.close(true);if(typeof txTyped==='function')txTyped()}); // an open colour or typing becomes a step first
// ---------- THE KEY LIST: verb, key, what it does in each panel. do{} = shown in Settings, run{} = handled here ----------
var KEYMAP=[
  {verb:'Search',k:'Ctrl+Space',do:{'*':'Search for this panel'}},
  {verb:'Search',k:'Ctrl+Space Space',do:{properties:'Search values',media:'Search media','*':'Global search'}},
  {verb:'Undo',k:'Ctrl+Z',code:'KeyZ',mods:'Ctrl+',run:{'*':e=>kmHistory(e,'undo')},do:{'*':'Take back the last thing done, in any panel'}},
  {verb:'Redo',k:'Ctrl+Shift+Z',code:'KeyZ',mods:'Ctrl+Shift+',run:{'*':e=>kmHistory(e,'redo')},do:{'*':'Do it again, in the same order'}},
  {verb:'Play',k:'Space',do:{'*':'Play / stop'}},
  {verb:'Add node',k:'Shift+A',code:'KeyA',mods:'Shift+',cmd:'nodes.palette',name:'Add node',run:{nodes:()=>{if(!ngDragging)ngAddSearch({clientX:lastPtr[0],clientY:lastPtr[1]})}},do:{nodes:'Search nodes and groups'}},
  {verb:'Search',k:'Shift+A',code:'KeyA',mods:'Shift+',cmd:'timeline.search_values',name:'Search layer values',run:{timeline:e=>{if(!e||!opBusy(e))tlValueSearch()}},do:{timeline:'Search the values and effects of the selected layers'}},
  {verb:'Search',k:'Shift+Enter',do:{timeline:'In the value search: pick and keep the list open'}},
  {verb:'Group',k:'Ctrl+G',code:'KeyG',mods:'Ctrl+',cmd:'nodes.group',name:'Group selected nodes',run:{nodes:()=>{if(!ngDragging)ngMakeGroup()}},do:{nodes:'Group selected nodes'}},
  {verb:'Group',k:'Ctrl+G',code:'KeyG',mods:'Ctrl+',cmd:'layer.precompose',name:'Pre-compose',run:{timeline:e=>{if(!e||!opBusy(e))ncPrecompose()},viewer:e=>{if(!e||!opBusy(e))ncPrecompose()}},do:{timeline:'Selected layers into a new comp',viewer:'Selected layers into a new comp'}},
  {verb:'Hide unused',k:'Ctrl+H',code:'KeyH',mods:'Ctrl+',cmd:'nodes.hide_unused',name:'Toggle unused sockets',run:{nodes:()=>ngHideUnused()},do:{nodes:'Hide / show unused sockets'}},
  {verb:'Fold',k:'H',code:'KeyH',mods:'',cmd:'nodes.fold',name:'Fold nodes',run:{nodes:()=>ngFold()},do:{nodes:'Fold selected nodes to their title'}},
  {verb:'Group',k:'Ctrl+Alt+G',code:'KeyG',mods:'Ctrl+Alt+',cmd:'nodes.ungroup',name:'Ungroup',run:{nodes:()=>ngUngroup()},do:{nodes:'Ungroup'}},
  {verb:'Frame box',k:'Ctrl+J',code:'KeyJ',mods:'Ctrl+',cmd:'nodes.add_frame',name:'Add Frame',run:{nodes:()=>{if(!ngDragging)ngAddFrame()}},do:{nodes:'Frame around selected nodes'}},
  {verb:'Swap',k:'Shift+S',code:'KeyS',mods:'Shift+',cmd:'nodes.swap',name:'Swap node type',run:{nodes:()=>ngSwapSearch()},do:{nodes:'Swap to another node, links stay'}},
  {verb:'Select all',k:'Ctrl+A',code:'KeyA',mods:'Ctrl+',cmd:'nodes.select_all',name:'Select all nodes',run:{nodes:()=>ngSelectAll()},do:{nodes:'Select all nodes'}},
  {verb:'Copy',k:'Ctrl+C',code:'KeyC',mods:'Ctrl+',cmd:'nodes.copy',name:'Copy nodes',run:{nodes:()=>ngCopy()},do:{nodes:'Copy selected nodes'}},
  {verb:'Cut',k:'Ctrl+X',code:'KeyX',mods:'Ctrl+',cmd:'nodes.cut',name:'Cut nodes',run:{nodes:()=>ngCut()},do:{nodes:'Cut selected nodes, the chain is joined'}},
  {verb:'Paste',k:'Ctrl+V',code:'KeyV',mods:'Ctrl+',cmd:'nodes.paste',name:'Paste nodes',run:{nodes:()=>ngPaste()},do:{nodes:'Paste nodes at the pointer'}},
  {verb:'Maximize',k:'Tab',code:'Tab',run:{nodes:ngTab},do:{viewer:'Maximize panel / back',timeline:'Maximize panel / back',properties:'Maximize panel / back',nodes:'Enter or leave group, otherwise maximize',media:'Maximize panel / back'}},
  {verb:'Side panels',k:'N',code:'KeyN',run:{properties:togglePropertiesList,nodes:toggleNodeInputs,timeline:e=>{if(!opBusy(e))tgToggle()}},do:{viewer:'Clean view',timeline:'Show / hide layer groups',properties:'Show / hide the list',nodes:'Show / hide Inputs',media:'Show / hide side panels'}},
  ...Array.from({length:9},(_,i)=>({verb:'Comp tab',k:'Alt+'+(i+1),code:'Digit'+(i+1),mods:'Alt+',run:{'*':()=>compTabGo(i)},row:'Alt+1–9',more:i>0,do:{'*':'Go to that comp tab'}})), // Magnus 2026-12-22 (the browser owns Ctrl+1..9)
  {verb:'Tool',k:'V',code:'KeyV',mods:'',run:{viewer:toolSelect,timeline:toolSelect,properties:toolSelect,nodes:toolSelect},do:{viewer:'Selection',timeline:'Selection',properties:'Selection',nodes:'Selection'}}, // everywhere (Magnus 2026-12-23, was A)
  {verb:'Tools',k:'Q',code:'KeyQ',mods:'',cmd:'tool.menu',name:'Tool menu',run:{viewer:e=>viewPie({x:lastPtr[0],y:lastPtr[1]},e&&e.code),timeline:e=>tlPie({x:lastPtr[0],y:lastPtr[1]},e&&e.code)},do:{viewer:'Tool menu: hold, point, let go',timeline:'Tool menu: hold, point, let go'}},
  // the timeline's tools (TL_TOOLS, tltools.js) and its editing keys (tledit.js), as in Premiere (Magnus 2026-12-23)
  ...TL_TOOLS.filter(t=>t.id!=='select').map(t=>({verb:'Tool',k:t.key,code:'Key'+t.key.slice(-1),mods:t.key.slice(0,-1),run:{timeline:()=>setTlTool(t.id)},do:{timeline:t.label}})),
  {verb:'Split',k:'Ctrl+K',code:'KeyK',mods:'Ctrl+',any:true,cmd:'layer.split',name:'Split at playhead',run:{timeline:()=>layersSplit()},do:{timeline:'Split at the playhead: selected clips, else the one under the pointer'}},
  {verb:'Split',k:'Ctrl+Shift+K',code:'KeyK',mods:'Ctrl+Shift+',any:true,cmd:'layer.split_all',name:'Split all tracks at playhead',run:{timeline:()=>tlSplitAll()},do:{timeline:'Split every track at the playhead'}},
  {verb:'Trim',k:'W',code:'KeyW',mods:'',any:true,cmd:'layer.ripple_start',name:'Ripple trim start to playhead',run:{timeline:()=>tlRippleTrim(false)},do:{timeline:'Trim the start to the playhead and close the gap'}},
  {verb:'Trim',k:'E',code:'KeyE',mods:'',any:true,cmd:'layer.ripple_end',name:'Ripple trim end to playhead',run:{timeline:()=>tlRippleTrim(true)},do:{timeline:'Trim the end to the playhead and close the gap'}},
  {verb:'Trim',k:'Shift+W',code:'KeyW',mods:'Shift+',any:true,cmd:'layer.trim_start',name:'Trim start to playhead',run:{timeline:()=>layersTrim(false)},do:{timeline:'Trim the start to the playhead'}},
  {verb:'Trim',k:'Shift+E',code:'KeyE',mods:'Shift+',any:true,cmd:'layer.trim_end',name:'Trim end to playhead',run:{timeline:()=>layersTrim(true)},do:{timeline:'Trim the end to the playhead'}},
  {verb:'Delete',k:'Shift+X',code:'KeyX',mods:'Shift+',any:true,cmd:'layer.ripple_delete',name:'Ripple delete',run:{timeline:()=>tlRippleDelete()},do:{timeline:'Delete clips and close the gap, nothing selected = close the gap under the pointer'}},
  {verb:'Copy',k:'Ctrl+C',code:'KeyC',mods:'Ctrl+',any:true,cmd:'layer.copy',name:'Copy clips',run:{timeline:()=>tlCopy()},do:{timeline:'Copy selected clips'}},
  {verb:'Cut',k:'Ctrl+X',code:'KeyX',mods:'Ctrl+',any:true,cmd:'layer.cut',name:'Cut clips',run:{timeline:()=>tlCutClips()},do:{timeline:'Cut selected clips'}},
  {verb:'Paste',k:'Ctrl+V',code:'KeyV',mods:'Ctrl+',any:true,cmd:'layer.paste',name:'Paste clips',run:{timeline:()=>tlPaste()},do:{timeline:'Paste clips at the playhead'}},
  {verb:'Select all',k:'Ctrl+A',code:'KeyA',mods:'Ctrl+',any:true,cmd:'layer.select_all',name:'Select all clips',run:{timeline:()=>tlPick(layers.filter(tlFree))},do:{timeline:'Select all clips'}},
  {verb:'Select',k:'D',code:'KeyD',mods:'',any:true,cmd:'layer.select_at_playhead',name:'Select clip at playhead',run:{timeline:()=>tlPick([tlAtHead()])},do:{timeline:'Select the clip at the playhead'}},
  {verb:'Nudge',k:'Alt+←',code:'ArrowLeft',mods:'Alt+',any:true,rep:true,cmd:'layer.nudge_left',name:'Nudge left',run:{timeline:e=>tlStep(-1,0,e)},do:{timeline:'Move clips or keys one frame back'}},
  {verb:'Nudge',k:'Alt+→',code:'ArrowRight',mods:'Alt+',any:true,rep:true,cmd:'layer.nudge_right',name:'Nudge right',run:{timeline:e=>tlStep(1,0,e)},do:{timeline:'Move clips or keys one frame forward'}},
  {verb:'Nudge',k:'Alt+Shift+←',code:'ArrowLeft',mods:'Alt+Shift+',any:true,rep:true,cmd:'layer.nudge_left_10',name:'Nudge left 10 frames',run:{timeline:e=>tlStep(-10,0,e)},do:{timeline:'Move clips or keys ten frames back'}},
  {verb:'Nudge',k:'Alt+Shift+→',code:'ArrowRight',mods:'Alt+Shift+',any:true,rep:true,cmd:'layer.nudge_right_10',name:'Nudge right 10 frames',run:{timeline:e=>tlStep(10,0,e)},do:{timeline:'Move clips or keys ten frames forward'}},
  {verb:'Track',k:'Alt+↑',code:'ArrowUp',mods:'Alt+',any:true,cmd:'layer.track_up',name:'Move clips a track up',run:{timeline:e=>tlStep(0,1,e)},do:{timeline:'Move clips to the track above'}},
  {verb:'Track',k:'Alt+↓',code:'ArrowDown',mods:'Alt+',any:true,cmd:'layer.track_down',name:'Move clips a track down',run:{timeline:e=>tlStep(0,-1,e)},do:{timeline:'Move clips to the track below'}},
  {verb:'Move',k:'G',code:'KeyG',run:{nodes:ngGrabSelected},do:{nodes:'Move nodes · hold Shift to rewire',viewer:'Move selected layers',timeline:'Move selected markers, else keys, else clips'}},
  {verb:'Scale',k:'S',do:{viewer:'Scale selected layers',timeline:'Scale selected keys around the playhead'}},
  {verb:'Rotate',k:'R',do:{viewer:'Rotate selected layers'}},
  {verb:'Reset',k:'Alt+G',do:{viewer:'Reset position'}},{verb:'Reset',k:'Alt+S',do:{viewer:'Reset scale'}},{verb:'Reset',k:'Alt+R',do:{viewer:'Reset rotation'}},
  {verb:'Reset value',k:'Backspace',do:{viewer:'Reset the comp name under the pointer',timeline:'Reset the value or name under the pointer',properties:'Reset the value or name under the pointer',nodes:'Reset the value or name under the pointer',media:'Reset the name under the pointer'}},
  {verb:'Delete',k:'X Delete',do:{viewer:'Delete selected layers',timeline:'Delete selected markers, else keys, else clips · over the groups: the group',properties:'Delete selected effect',nodes:'Delete selected nodes',media:'Delete selected bins or media'}},
  {verb:'Mute',k:'M',code:'KeyM',mods:'',own:true,cmd:'km.mute',name:'Mute selected',
    do:{viewer:'Mute selected layers',timeline:'Mute selected clips',properties:'Turn selected effects off / on',nodes:'Mute selected nodes'},
    run:{viewer:kmMuteLayers,timeline:kmMuteLayers,properties:kmMuteFx,nodes:kmMuteNodes}},
  {verb:'Solo',k:'Num /',code:'NumpadDivide',mods:'',own:true,cmd:'layer.solo',name:'Solo selected',
    do:{viewer:'Solo selected layers',timeline:'Solo selected layers',properties:'Solo selected effects',nodes:'Solo selected nodes'},
    run:{viewer:()=>tlSoloToggle(),timeline:()=>tlSoloToggle(),properties:kmSoloFx,nodes:kmSoloNodes}},
  {verb:'Focus',k:'F',code:'KeyF',mods:'',cmd:'view.frame_selected',
    do:{viewer:'Frame selection, nothing selected = all',timeline:'Frame selection, nothing selected = all',properties:'Scroll to selected effect',nodes:'Frame selected nodes, nothing selected = all'},
    run:{properties:kmFocusProps,nodes:kmFocusNodes}},
  {verb:'Show values',k:'U',code:'KeyU',mods:'',own:true,cmd:'km.show_keyed',name:'Show keyed values',
    do:{timeline:'Open or close the keyed values of the selected layers'},run:{timeline:()=>tlUKey()}},
  {verb:'Focus',k:'F F',do:{viewer:'Frame all',timeline:'Frame all',properties:'Scroll to the top',nodes:'Frame all nodes'}},
  {verb:'Duplicate',k:'Shift+D',code:'KeyD',mods:'Shift+',own:true,cmd:'km.duplicate_move',name:'Duplicate and move',
    do:{nodes:'Duplicate selected nodes; the copies follow the pointer',timeline:'Duplicate selected clips; the copies follow the pointer (G), click places, Esc or right-click cancels'},run:{timeline:()=>tlDupMove(),nodes:()=>ngDuplicate()}},
  {verb:'Marker',k:'Shift+M',code:'KeyM',mods:'Shift+',own:true,cmd:'km.marker',name:'Add marker',
    do:{viewer:'Marker at the playhead (on selected clips, else the comp)',timeline:'Marker at the playhead (over the ruler: comp; else selected clips, else comp)'},run:{viewer:()=>mkAdd(),timeline:()=>mkAdd()}},
  {verb:'Keyframe',k:'I',do:{viewer:'Key menu for the selected layer',timeline:'Key the value under the pointer',properties:'Key the value under the pointer'}},
  {verb:'Rename',k:'F2',do:{viewer:'Rename the selected layers',timeline:'Rename the selected markers, else the layers · over the groups: the group',properties:'Rename the selected layers',media:'Rename the selected media or bins'}},
  {verb:'Deselect',k:'Esc',do:{'*':'Cancel / deselect'}},
  {verb:'Time',k:'←',code:'ArrowLeft',mods:'',any:true,rep:true,cmd:'time.prev_frame',name:'Previous frame',run:{timeline:()=>tlGo(T-1)},do:{timeline:'One frame back'}},
  {verb:'Time',k:'→',code:'ArrowRight',mods:'',any:true,rep:true,cmd:'time.next_frame',name:'Next frame',run:{timeline:()=>tlGo(T+1)},do:{timeline:'One frame forward'}},
  {verb:'Time',k:'Shift+←',code:'ArrowLeft',mods:'Shift+',any:true,rep:true,cmd:'time.back_10',name:'Back 10 frames',run:{timeline:()=>tlGo(Math.max(0,T-10))},do:{timeline:'Ten frames back'}},
  {verb:'Time',k:'Shift+→',code:'ArrowRight',mods:'Shift+',any:true,rep:true,cmd:'time.forward_10',name:'Forward 10 frames',run:{timeline:()=>tlGo(T+10)},do:{timeline:'Ten frames forward'}},
  {verb:'Time',k:'↑',code:'ArrowUp',mods:'',any:true,rep:true,cmd:'time.prev_edge',name:'Previous clip edge',run:{timeline:()=>tlGo(tlEdge(-1))},do:{timeline:'Previous clip edge'}},
  {verb:'Time',k:'↓',code:'ArrowDown',mods:'',any:true,rep:true,cmd:'time.next_edge',name:'Next clip edge',run:{timeline:()=>tlGo(tlEdge(1))},do:{timeline:'Next clip edge'}},
  {verb:'Time',k:'Home',code:'Home',mods:'',any:true,cmd:'time.start',name:'Go to start',run:{timeline:()=>tlGo(comp.rs)},do:{timeline:'Go to Start'}},
  {verb:'Time',k:'End',code:'End',mods:'',any:true,cmd:'time.end',name:'Go to end',run:{timeline:()=>tlGo(comp.re)},do:{timeline:'Go to End'}},
  {verb:'Start / End',k:'Ctrl+Home',code:'Home',mods:'Ctrl+',any:true,cmd:'time.set_start',name:'Set Start at playhead',run:{timeline:()=>tlSetRange(false)},do:{timeline:'Set Start at the playhead'}},
  {verb:'Start / End',k:'Ctrl+End',code:'End',mods:'Ctrl+',any:true,cmd:'time.set_end',name:'Set End at playhead',run:{timeline:()=>tlSetRange(true)},do:{timeline:'Set End at the playhead'}},
  {verb:'Zoom',k:'Num 1',do:{viewer:'100%'}},{verb:'Zoom',k:'Num 2 4 8',do:{viewer:'Zoom 200 / 400 / 800% (Ctrl = 1/n)'}},
  {verb:'Rulers',k:'Ctrl+R',do:{viewer:'Rulers'}},
];
// mouse (approved, shown under the keys in Settings)
var KM_MOUSE=[['Ctrl+Shift+click','Nodes: show the node in the viewer (again = its next output, then off)'],['Ctrl+click','Layer groups: add the group to the solo'],['Wheel','Zoom'],['Ctrl+right drag','Nodes: cut links'],['Shift+right drag','Nodes: reroute points on the links it crosses'],['Middle drag','Pan'],['Alt+wheel','Move in time'],['Ctrl+wheel','Pan sideways · Media: thumbnail size, smallest = list'],['Shift+wheel','Media: sideways'],['Alt+drag','Viewer: the anchor moves, a scale handle scales evenly · Timeline: duplicate'],['Double-click a comp layer','Go into the comp'],['Double-click marker','Go to it (on its name: rename)'],['Drag marker end','Marker length'],['Shift+click','Value search in the timeline: pick and keep the list open'],['Right-click during an operation','Cancel it']];
var kmParts=s=>s.split('+').flatMap(x=>/^Num /.test(x)?[x]:x.split(' ')).filter(Boolean);
var kmDo=(k,p)=>k.do[p]||k.do['*']||'';
// ---------- the one dispatcher, first in line (registered at the top of the canvas script) ----------
function kmDown(e){if(!KEYMAP||ngDragging)return;if(sortKey(e))return; // a row is being dragged (reorder.js)
  const t=e.composedPath?e.composedPath()[0]:e.target;
  // a text field undoes its own text; a search field that keeps focus (data-app-undo) leaves undo to the app
  if(t&&t.closest&&t.closest('input,textarea,select,[contenteditable="true"]')&&!((e.ctrlKey||e.metaKey)&&e.code==='KeyZ'&&t.closest('[data-app-undo]')))return;
  if(srch||dlgEl||settingsEl||mv||drag)return;
  if(ToolPie.on){ToolPie.key(e);return}
  if(menuEl&&e.code!=='KeyZ')return; // an open menu has the keys
  const mods=(e.ctrlKey||e.metaKey?'Ctrl+':'')+(e.altKey?'Alt+':'')+(e.shiftKey?'Shift+':'');
  // one key per action (Magnus): F frames, Tab maximizes; Num . and Alt+Space do nothing, and Home only in the timeline (Go to Start). The ONE exception: X and Delete both delete (Magnus 2026-12-21, both are muscle memory).
  if((!mods&&(e.code==='Home'&&kmPanelAt(lastPtr[0],lastPtr[1])!=='timeline'||e.code==='NumpadDecimal'))||(mods==='Alt+'&&e.code==='Space')){e.preventDefault();e.stopImmediatePropagation();return}
  if(!mods&&e.code==='Backspace'&&!opBusy(e)&&InlineName.resetAt(lastPtr[0],lastPtr[1])){e.preventDefault();e.stopImmediatePropagation();return} // over a renamed thing's name (rename.js)
  if(typeof tgKeyDown==='function'&&tgKeyDown(e,mods)){e.stopImmediatePropagation();return} // layergroups.js: X / F2 on the group last clicked
  const panel=kmPanelAt(lastPtr[0],lastPtr[1]);
  if(typeof mkKeyDown==='function'&&mkKeyDown(e,mods,panel)){e.stopImmediatePropagation();return} // markers.js: G / X / F2 on selected markers
  if(typeof ViewTools==='object'&&ViewTools.key(e,panel)){e.stopImmediatePropagation();return} // the viewer's active tool (tools.js)
  if(opBusy(e)&&e.code!=='KeyZ')return; // a drag or a move runs: its own keys (X, Y, numbers ...) come first
  for(const k of KEYMAP){if(!k.code||k.code!==e.code||(k.mods||'')!==mods)continue;const fn=k.run&&(k.run[panel]||k.run['*']);
    if(!fn&&!k.own)continue;e.preventDefault();e.stopImmediatePropagation();if(!fn||e.repeat&&!k.run['*']&&!k.rep)return; // rep: goes on while the key is held
    const why=k.cmd&&kmWhy(k.cmd,panel);if(why)toast(why);else fn(e);return}} // the key and its grey row follow the same condition (cmdneeds.js)
// every key action is a command too (search finds it, its key shows beside it). panels = where it fits; elsewhere it shows greyed.
// any = the key belongs to one panel, but the command does the same wherever it is run (search, a menu in the viewer)
// what "Number names" works on in a panel: the first of these with several selected
var KM_NAMED={timeline:['marker','layer'],viewer:['layer'],properties:['fx','layer'],nodes:['graph'],get media(){return CreateMedia.nameKinds()}};
var kmNumberKind=p=>(KM_NAMED[p]||KM_NAMED.timeline).find(t=>InlineName.several(t))||null;
var kmCtx=null,kmName=null; // the panel and the name under the pointer when search opened
function kmRunCmd(cmd){const k=KEYMAP.find(x=>x.cmd===cmd);const fn=k&&(k.run[kmCtx]||(k.any||!kmCtx)&&(k.run.timeline||Object.values(k.run)[0]));if(fn)fn();else toast('Not in '+kmPanelName(kmCtx))}
{const panelsOf=k=>Object.keys(k.run||k.do).filter(p=>p!=='*');
  for(const k of KEYMAP){if(!k.cmd)continue;const c=COMMANDS.find(x=>x.id===k.cmd),run=()=>kmRunCmd(k.cmd);
    if(k.cmd==='view.frame_selected'){if(c)c.panels=['viewer'];continue}
    const more=k.any?{}:{panels:panelsOf(k)};if(c)Object.assign(c,{name:k.name,kbd:k.k,run,...more});else COMMANDS.push({id:k.cmd,name:k.name,kbd:k.k,aliases:[k.verb.toLowerCase(),...(k.any?['clip']:[])],run,...more})}
  const fa=COMMANDS.find(c=>c.id==='view.frame_all');if(fa)delete fa.kbd;
  for(const c of COMMANDS){if(c.panels)continue;
    if(/^(view\.(frame|actual|rulers|pixel|dots|clean)|guide\.)/.test(c.id))c.panels=['viewer'];
    else if(/^nodes\.add/.test(c.id))c.panels=['nodes'];
    else if(c.id==='media.new_comp')c.panels=['media'];}
  COMMANDS.push({id:'name.reset',name:'Reset name',kbd:'Backspace',aliases:['original','name','rename','default'],run:()=>{if(!kmName||!InlineName.reset(kmName.type,kmName.id))toast('No renamed name under the pointer')}},
    {id:'name.number',name:'Number names',aliases:['number','names','rename','sequence','count','several','batch'],run:()=>{const t=kmNumberKind(kmCtx);if(t)InlineName.number(t);else toast('Select several first')}},
    {id:'km.solo_end',name:'End solo',aliases:['solo','unsolo','off'],run:()=>{if(tlSolo){tlSolo=null;tlRender(true)}kmSoloEndFx();kmSoloEndNodes()}},
    {id:'app.keys',name:'Keyboard shortcuts',aliases:['keys','shortcuts','hotkeys','keymap','settings'],run:()=>{settingsTab='keys';openSettings()}});}
// ---------- contextual search (Magnus): the panel under the pointer decides. Top: 3 recent + 5 pinned for that panel.
// Things that don't fit the panel still show, greyed, below the ones you can use. Right-click an item = pin / unpin it here.
var KM_PIN_DEF={viewer:['c:view.frame_selected','c:km.mute','c:layer.solo','c:view.rulers','c:view.clean'],timeline:['c:layer.solo','c:km.mute','c:km.marker','c:km.solo_end','c:app.keys'],
  properties:['c:km.mute','c:layer.solo','c:km.solo_end','c:layer.remove_all_effects','c:app.keys'],nodes:['c:nodes.add_blend','c:nodes.add_gaussian_blur','c:km.mute','c:layer.solo','c:km.solo_end'],media:['c:app.keys']};
var kmStore=(k,d)=>{try{const v=JSON.parse(localStorage.getItem(k));return v&&typeof v==='object'?v:d}catch(e){return d}},kmSave=(k,v)=>{try{localStorage.setItem(k,JSON.stringify(v))}catch(e){}};
var kmRecentS=kmStore('create.proto.search.recent',{}),kmPinS=kmStore('create.proto.search.pins',null)||JSON.parse(JSON.stringify(KM_PIN_DEF));
var kmItemKey=it=>it.kind==='command'?(COMMANDS.some(c=>c.id===it.id)?'c:'+it.id:null):it.kind==='effect'?'e:'+it.id:null;
function kmRecent(it){const k=kmItemKey(it),p=kmCtx||'none';if(!k)return;const a=(kmRecentS[p]||[]).filter(x=>x!==k);a.unshift(k);kmRecentS[p]=a.slice(0,3);kmSave('create.proto.search.recent',kmRecentS)}
function kmPinToggle(it){const k=kmItemKey(it),p=kmCtx||'none';if(!k)return;const a=kmPinS[p]||(kmPinS[p]=[]),i=a.indexOf(k);
  if(i>=0)a.splice(i,1);else{if(a.length>=5)a.pop();a.unshift(k)}kmSave('create.proto.search.pins',kmPinS);toast((i>=0?'Unpinned in ':'Pinned in ')+kmPanelName(p))}
// how a command looks in every list: its own icon, and whether it is on. The one place for it
var kmCmdLook=c=>({icon:cmdIcon(c.id)||ICON.terminal,on:!!(c.checked&&c.checked())});
function kmCmdItem(id){const c=COMMANDS.find(x=>x.id===id);if(!c||c.hidden)return null;
  return {kind:'command',id:c.id,name:c.name||lbl('cmd.'+c.id),...kmCmdLook(c),kbd:c.kbd,caption:'',run:c.run,score:0}}
function kmFits(it){const ctx=kmCtx;if(!ctx)return true;
  if(it.kind==='effect')return ctx!=='media';
  if(it.kind==='command'){const c=COMMANDS.find(x=>x.id===it.id);return !c||!c.panels||c.panels.includes(ctx)}return true}
function kmSearchPost(out,text){if(!kmPinS)return out.sort((a,b)=>b.score-a.score).slice(0,14);
  let top=[];
  if(!text){const seen=new Set(),pick=(keys,cap)=>{for(const k of keys||[]){if(seen.has(k))continue;const id=k.slice(2);
      const it=k[0]==='c'?kmCmdItem(id):out.find(x=>kmItemKey(x)===k);if(!it)continue;seen.add(k);top.push({...it,caption:cap,km:true})}};
    pick(kmRecentS[kmCtx||'none'],'Recent');pick(kmPinS[kmCtx||'none'],'Pinned');out=out.filter(x=>!seen.has(kmItemKey(x)))}
  // one place decides what is grey (cmdneeds.js), also for Recent and Pinned; grey ones sit below everything that can run (Magnus)
  for(const it of [...top,...out]){it.disabled=kmItemWhy(it)||null;if(it.disabled)it.caption=it.km?it.caption+' · '+it.disabled:it.disabled}
  out.sort((a,b)=>b.score-a.score);const all=[...top,...out];
  const sorted=[...all.filter(it=>!it.disabled),...all.filter(it=>it.disabled)];return text?sorted:sorted.slice(0,14)}
function kmSearchOpen(){if(drvHover&&!drvHover.elx?.matches(':hover'))drvHover=null; // value commands: the value under the pointer, never one it left
  kmName=InlineName.at(lastPtr[0],lastPtr[1]);kmCtx=kmPanelAt(lastPtr[0],lastPtr[1]);for(const a of document.querySelectorAll('.km-ctx'))a.classList.remove('km-ctx');
  const h={viewer:'viewerHost',timeline:'timelineHost',properties:'propsHost',nodes:'nodesHost',media:'mediaHost'}[kmCtx],a=h&&document.getElementById(h)&&document.getElementById(h).closest('.area');if(a)a.classList.add('km-ctx')}
function kmSearchClose(){for(const a of document.querySelectorAll('.km-ctx'))a.classList.remove('km-ctx')}
// mode corners (Magnus): effect solo shows in the Properties corner, node solo in the Nodes corner; click = end it
function kmModeBox(tip,end){const box=el('div','modes-item');box.hidden=true;const b=el('button','tl-solo');b.dataset.tip=tip;b.setAttribute('aria-label',tip);
  const t=el('span','');b.append(t);box.append(b);b.addEventListener('click',end);box.t=t;return box}
var kmFxBox=kmModeBox('End effect solo',()=>kmSoloEndFx()),kmNgBox=kmModeBox('End node solo',()=>kmSoloEndNodes()),kmShowBox=kmModeBox('End showing a node',()=>ngShowEnd());
function kmModeSet(box,n,host,text){box.hidden=!n;if(n){const s=text||'Solo '+n;if(box.t.textContent!==s)box.t.textContent=s}modePlace(box,host)}
// ---------- marks that follow state every frame: muted clips/nodes, soloed effects/nodes (markers: markers.js) ----------
(function kmLoop(){requestAnimationFrame(kmLoop);
  const tlh=document.getElementById('timelineHost');
  if(tlh&&tlh.isConnected){for(const b of tlh.querySelectorAll('.tl-bar[data-uid]')){const L=layers.find(x=>x.uid===b.dataset.uid);if(!L)continue;b.classList.toggle('km-muted',!!L.muted)}}
  const ph=document.getElementById('propsHost');if(ph)for(const r of ph.querySelectorAll('.plrow[data-key]'))r.classList.toggle('solo-frame',kmFxSolo.has(soloEffectId(sel,r.dataset.key)));
  const t=ngTarget();if(t)for(const d of ngWorld.querySelectorAll('.ng-node[data-id]')){const n=ngNode(t.g,d.dataset.id);d.classList.toggle('km-muted',!!(n&&n.muted));d.classList.toggle('solo-frame',kmNgSolo.has(t.g.id+':'+d.dataset.id))}
  kmModeSet(kmFxBox,kmFxSolo.size,'propsHost');kmModeSet(kmNgBox,kmNgSolo.size,'nodesHost');kmModeSet(kmShowBox,ngShown?1:0,'nodesHost','Viewing node')})();

// ---------- Settings > Keys: a table (verbs × panels) and a keyboard (pick a panel, click a key) ----------
var kmView='table',kmKbPanel='viewer',kmKbKey=null;
function kmKeysBody(){const box=el('div','km-keys');
  const seg=el('div','km-seg');for(const [id,l] of [['table','Table'],['keyboard','Keyboard']]){const b=el('button','km-segb'+(kmView===id?' cur':''));b.textContent=l;b.addEventListener('click',()=>{kmView=id;settingsRender()});seg.append(b)}
  box.append(seg);box.append(kmView==='table'?kmTable():kmKeyboard());return box}
function kmTable(){const w=el('div','km-tw'),t=el('table','km-t'),hr=el('tr');
  for(const h of ['Key','',...KM_PANELS.map(p=>p[1])]){const th=el('th');th.textContent=h;hr.append(th)}const th=el('thead');th.append(hr);t.append(th);const tb=el('tbody');
  for(const k of KEYMAP){if(k.more)continue;const tr=el('tr'),kc=el('td','km-k');for(const part of kmParts(k.row||k.k)) // row = the label for a run of keys, more = the rest of that run
    {const c=el('span','c-key');c.textContent=part;kc.append(c)}
    const vb=el('td','km-v');vb.textContent=k.verb;tr.append(kc,vb);
    for(const [p] of KM_PANELS){const td=el('td');const d=kmDo(k,p);td.textContent=d;if(!d)td.className='km-none';tr.append(td)}tb.append(tr)}
  for(const [m,d] of KM_MOUSE){const tr=el('tr','km-mouse'),a=el('td','km-k'),b=el('td','km-v'),c=el('td');a.textContent=m;b.textContent='Mouse';c.colSpan=KM_PANELS.length;c.textContent=d;tr.append(a,b,c);tb.append(tr)}
  t.append(tb);w.append(t);return w}
// Norwegian keyboard, bound by physical position (e.code)
var KM_KB=[[['Escape','Esc'],['F1'],['F2'],['F3'],['F4'],['F5'],['F6'],['F7'],['F8'],['F9'],['F10'],['F11'],['F12']],
  [['Backquote','|'],...'1234567890'.split('').map(d=>['Digit'+d,d]),['Minus','+'],['Equal','\\'],['Backspace','⌫',2]],
  [['Tab','Tab',1.5],...'QWERTYUIOP'.split('').map(c=>['Key'+c,c]),['BracketLeft','Å'],['BracketRight','¨'],['Enter','Enter',1.5]],
  [['CapsLock','Caps',1.75],...'ASDFGHJKL'.split('').map(c=>['Key'+c,c]),['Semicolon','Ø'],['Quote','Æ'],['Backslash',"'"],['_','',1.25]],
  [['ShiftLeft','Shift',1.25],['IntlBackslash','<'],...'ZXCVBNM'.split('').map(c=>['Key'+c,c]),['Comma',','],['Period','.'],['Slash','-'],['ShiftRight','Shift',2.75]],
  [['ControlLeft','Ctrl',1.5],['MetaLeft','Win'],['AltLeft','Alt',1.25],['Space','Space',6.25],['AltRight','AltGr',1.25],['ControlRight','Ctrl',1.5]]];
var KM_NAV=[[['Insert','Ins'],['Home'],['PageUp','PgUp']],[['Delete','Del'],['End'],['PageDown','PgDn']],[],[['_',''],['ArrowUp','↑'],['_','']],[['ArrowLeft','←'],['ArrowDown','↓'],['ArrowRight','→']]];
var KM_NUM=[[['NumLock','Num'],['NumpadDivide','/'],['NumpadMultiply','*'],['NumpadSubtract','−']],[['Numpad7','7'],['Numpad8','8'],['Numpad9','9'],['NumpadAdd','+']],[['Numpad4','4'],['Numpad5','5'],['Numpad6','6'],['_','']],[['Numpad1','1'],['Numpad2','2'],['Numpad3','3'],['NumpadEnter','Ent']],[['Numpad0','0',2],['NumpadDecimal','.'],['_','']]];
// which physical key a KEYMAP entry uses (from its label)
function kmCodes(k){const last=k.k.replace(/^(Ctrl\+|Alt\+|Shift\+)+/,'').split(' ')[0];
  const map={'Space':'Space','Tab':'Tab','Esc':'Escape','Backspace':'Backspace','Enter':'Enter','End':'End','Home':'Home','Num':'Numpad'};
  if(k.code)return [k.code];if(k.verb==='Delete')return ['KeyX','Delete'];if(/^Num/.test(k.k))return k.k==='Num 1'?['Numpad1']:k.k.startsWith('Num 2')?['Numpad2','Numpad4','Numpad8']:[];
  if(map[last])return [map[last]];if(/^F\d+$/.test(last))return [last];if(/^[A-Z]$/.test(last))return ['Key'+last];return []}
function kmKeyboard(){const w=el('div','km-kbw'),pk=el('div','km-seg');
  for(const [id,l] of KM_PANELS){const b=el('button','km-segb'+(kmKbPanel===id?' cur':''));b.textContent=l;b.addEventListener('click',()=>{kmKbPanel=id;settingsRender()});pk.append(b)}
  const uses={};for(const k of KEYMAP){const d=kmDo(k,kmKbPanel);if(!d)continue;for(const c of kmCodes(k))(uses[c]=uses[c]||[]).push([k.k,d])}
  const kb=el('div','km-kb'),blk=rows=>{const b=el('div','km-blk');for(const r of rows){const row=el('div','km-row');
      for(const [code,label,wd] of r){const x=el(code==='_'?'span':'button','km-key'+(uses[code]?' on':'')+(kmKbKey===code?' cur':''));x.style.setProperty('--w',wd||1);x.textContent=label===undefined?code:label;
        if(code!=='_')x.addEventListener('click',()=>{kmKbKey=code;settingsRender()});row.append(x)}b.append(row)}return b};
  kb.append(blk(KM_KB),blk(KM_NAV),blk(KM_NUM));
  const det=el('div','km-det');for(const [k,d] of uses[kmKbKey]||[]){const r=el('div','km-dr'),a=el('span','c-key'),b=el('span');a.textContent=k;b.textContent=d;r.append(a,b);det.append(r)}
  w.append(pk,kb,det);return w}
SETTINGS_TABS.push({id:'keys',label:'Keys',body:kmKeysBody});
