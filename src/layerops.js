// Layer edits from the right-click menu (Magnus 2026-12-20: "a proper dropdown with the usual things, like Duplicate").
// They act on every selected layer. One undo step keeps the layer list before/after plus each changed layer's state.
function layerClone(L){const N={};for(const k in L)if(!['fxOut','fxBuf','fxKey','preview','tex','src','srcVer'].includes(k))N[k]=L[k];
  N.uid='layer'+(layerN++);N.effects=JSON.parse(JSON.stringify(L.effects||[]));N.keys=L.keys?JSON.parse(JSON.stringify(L.keys)):null;
  N.tex=makeTex();upload(N,L.src);return N}
function pushStruct(before,selBefore,mods,label){
  const list=mods.filter(o=>JSON.stringify(o.from)!==JSON.stringify(o.to));
  undo.push({L:null,struct:{from:before,to:[...layers],sel:{from:selBefore,to:[...selSet]}},multi:list,label});
  if(undo.length>300)undo.shift();redo.length=0}
const layerTargets=()=>layers.filter(L=>selSet.has(L));
const trackFree=(t,a,b,skip)=>!layers.some(o=>o!==skip&&o.track===t&&o.in<b&&a<o.out);
function layersDuplicate(){const ts=layerTargets();if(!ts.length)return;const before=[...layers],sb=[...selSet],made=[];
  for(const L of ts){const N=layerClone(L);let t=L.track+1;while(!trackFree(t,N.in,N.out,null))t++;N.track=t;
    N.name=L.name;layers.splice(layers.indexOf(L)+1,0,N);made.push(N)}
  tlSort();selList(made);pushStruct(before,sb,[],ts.length>1?'duplicate layers':'duplicate layer');afterLayerEdit()}
function splitLayersAt(list,f,selectNew=true){const ts=list.filter(L=>L.in<f&&f<L.out);if(!ts.length)return;
  const before=[...layers],sb=[...selSet],mods=[],made=[];
  for(const L of ts){const from=stateOf(L),N=layerClone(L);N.in=f;L.out=f;mods.push({L,from,to:stateOf(L)});layers.splice(layers.indexOf(L)+1,0,N);made.push(N)}
  tlSort();if(selectNew)selList(made);pushStruct(before,sb,mods,'split');afterLayerEdit()}
function layersSplit(){splitLayersAt(layerTargets(),Math.round(T))}
function layersTrim(end){const f=Math.round(T),list=[];
  for(const L of layerTargets())if(L.in<f&&f<L.out){const from=stateOf(L);if(end)L.out=f;else L.in=f;list.push({L,from,to:stateOf(L)})}
  if(list.length){pushMulti(list,end?'trim end':'trim start');afterLayerEdit()}}
function layersDelete(){const ts=layerTargets();if(!ts.length)return;const before=[...layers],sb=[...selSet];
  for(const L of ts)layers.splice(layers.indexOf(L),1);selList([]);pushStruct(before,sb,[],ts.length>1?'delete layers':'delete layer');afterLayerEdit()}
function layerRename(L){const f=el('input','field');f.value=L.name;f.setAttribute('aria-label','Name');
  dialog('Rename',[f],[{label:'Cancel'},{label:'Rename',primary:true,run:()=>{const n=f.value.trim();if(!n||n===L.name)return;
    undo.push({L,multi:[{L,from:{name:L.name},to:{name:n}}],label:'rename'});redo.length=0;L.name=n;L.nameOwn=true;afterLayerEdit()}}]);
  requestAnimationFrame(()=>f.select())}
function afterLayerEdit(){if(typeof T==='number')for(const L of layers)evalAnim(L,T);panelBuild();dirty=true;if(typeof tlRender==='function')tlRender(true)}
function layerMenu(L,x,y,frame){
  if(!selSet.has(L))selOnly(L);else sel=L;
  const ts=layerTargets(),f=typeof T==='number'?Math.round(T):0,inside=ts.some(o=>o.in<f&&f<o.out);
  openMenu(x,y,[
    {label:'Duplicate',action:layersDuplicate},
    {label:'Split at playhead',disabled:!inside,action:layersSplit},
    {label:'Trim start to playhead',disabled:!inside,action:()=>layersTrim(false)},
    {label:'Trim end to playhead',disabled:!inside,action:()=>layersTrim(true)},
    'sep',
    {label:'Clear keyframes',disabled:!ts.some(o=>o.keys),action:()=>{for(const o of ts)clearKeys(o,null)}},
    {label:'Rename…',kbd:'F2',disabled:ts.length!==1,action:()=>layerRename(L)},
    {label:'Label colour…',action:()=>typeof colorMenu==='function'&&colorMenu(L,x,y)},
    {label:'Frame selected',kbd:'F',action:frame},
    'sep',
    {label:'Delete',danger:true,action:layersDelete}]);
  panelBuild();dirty=true}
// F2 = rename the active layer (Magnus 2026-12-20, approved key)
addEventListener('keydown',e=>{if(e.key!=='F2'||e.ctrlKey||e.altKey||e.shiftKey||e.metaKey||!sel||sel===comp||mv||drag||dlgEl)return;
  const t=e.target;if(t&&t.closest&&t.closest('input,textarea,[contenteditable="true"]'))return;e.preventDefault();closeMenu();layerRename(sel)});
// Search is the way to reach everything (Magnus 2026-12-20): every layer, timeline and key action is a command too
{const has=()=>selSet.size>0;
 const reset=(p,label)=>()=>{if(sel)commitSet(sel,p(sel),label)};
 COMMANDS.push(
  {id:'layer.duplicate',name:'Duplicate layer',aliases:['copy','clone','duplicate'],run:()=>has()&&layersDuplicate()},
  {id:'layer.split',name:'Split at playhead',aliases:['cut','razor','split','blade'],run:()=>has()&&layersSplit()},
  {id:'layer.trim_start',name:'Trim start to playhead',aliases:['trim','in point','cut'],run:()=>has()&&layersTrim(false)},
  {id:'layer.trim_end',name:'Trim end to playhead',aliases:['trim','out point','cut'],run:()=>has()&&layersTrim(true)},
  {id:'layer.rename',name:'Rename layer…',kbd:'F2',aliases:['name','rename','label'],run:()=>sel&&sel!==comp&&layerRename(sel)},
  {id:'layer.label_colour',name:'Label colour…',aliases:['color','colour','label','tag'],run:()=>{if(!sel||typeof colorMenu!=='function')return;colorMenu(sel,ptrCss.x,ptrCss.y)}},
  {id:'layer.delete',name:'Delete layer',aliases:['remove','delete','clear'],run:()=>has()&&layersDelete()},
  {id:'layer.reset_position',name:'Reset position',kbd:'Alt G',aliases:['center','centre','reset','move'],run:reset(()=>({px:comp.w/2,py:comp.h/2}),'reset position')},
  {id:'layer.reset_rotation',name:'Reset rotation',kbd:'Alt R',aliases:['reset','rotate','angle'],run:reset(()=>({rot:0}),'reset rotation')},
  {id:'layer.reset_scale',name:'Reset scale',kbd:'Alt S',aliases:['reset','size','100%'],run:reset(()=>({sx:1,sy:1}),'reset scale')},
  {id:'layer.center_anchor',name:'Centre anchor',kbd:'Ctrl Alt Home',aliases:['anchor','pivot','origin','center'],run:()=>{if(!sel)return;const from=snapT(sel);setAnchorKeep(sel,sel.w/2,sel.h/2);undo.push({L:sel,from,to:snapT(sel)});redo.length=0;updateProps();dirty=true}},
  ...['position','scale','rotation','opacity'].map(g=>({id:'key.'+g,name:'Keyframe '+KLABEL[g],kbd:'I',aliases:['key','keyframe','insert','animate',g],run:()=>sel&&keyGroup(sel,g,true)})),
  {id:'time.play',name:'Play / stop',kbd:'Space',aliases:['play','stop','pause','preview'],run:()=>play(!playing)},
  {id:'layer.solo_viewer',name:'Solo: also in the viewer',aliases:['solo','viewer','canvas','isolate'],checked:()=>tlSoloView,run:()=>tlSoloViewToggle()},
  {id:'layer.solo',name:'Solo selected layers',kbd:'Num /',aliases:['solo','isolate','local view','only this','focus'],checked:()=>!!tlSolo,run:()=>tlSoloToggle()},
  {id:'time.auto_key',name:'Auto keying',aliases:['record','auto key','keyframe','animate'],checked:()=>autoKeyOn,run:()=>akB.click()},
  {id:'time.start',name:'Go to start',aliases:['first frame','beginning','rewind'],run:()=>setT(comp.rs)},
  {id:'time.end',name:'Go to end',aliases:['last frame','end'],run:()=>setT(comp.re)},
  {id:'timeline.frame_all',name:'Timeline: frame all',kbd:'Home',aliases:['fit','frame','timeline','zoom'],run:()=>tlFit()},
  {id:'timeline.frame_selected',name:'Timeline: frame selected',kbd:'F',aliases:['frame','timeline','zoom','focus'],run:()=>{tlFrameSel();tlRender(true)}},
  ...[['KeyP','position'],['KeyS','scale'],['KeyR','rotation'],['KeyT','opacity']].map(([k,g])=>({id:'timeline.show_'+g,name:'Timeline: show '+KLABEL[g],kbd:k.slice(3),aliases:['show','reveal','property','timeline',g],run:()=>{if(tlShow!==g)tlShowKey(k)}})),
  {id:'timeline.show_audio',name:'Timeline: show Volume',kbd:'A',aliases:['show','reveal','audio','sound','volume','waveform','timeline'],run:()=>{if(tlShow!=='volume')tlShowKey('KeyA')}},
  {id:'timeline.show_keyed',name:'Timeline: show all keyed',kbd:'Esc',aliases:['show','keyed','all','timeline'],run:()=>{tlShow=null;tlRender(true)}},
  {id:'view.clean',name:'Hide UI and overlays',kbd:'Tab',aliases:['clean','hide','overlays','fullscreen','presentation'],run:()=>dispatchEvent(new KeyboardEvent('keydown',{code:'Tab',key:'Tab'}))},
 )}
// track switches in search too (they act on the tracks of the selected layers)
COMMANDS.push(...[['hidden','Hide / show track',['eye','visible','hide','show','solo','track']],['locked','Lock / unlock track',['lock','unlock','protect','track']],['pin','Keep keyframes open',['pin','keyframes','open','track','expand']]].map(([k,name,aliases])=>({id:'track.'+k,name,aliases,
  run:()=>{const trs=new Set([...selSet].map(L=>L.track));for(const tr of trs){const s=tlTrk[tr]=tlTrk[tr]||{};s[k]=!s[k]}if(k==='locked'){for(const L of [...selSet])if(tlLocked(L))selSet.delete(L);if(sel&&tlLocked(sel))sel=[...selSet].pop()||null;panelBuild()}dirty=true;tlRender(true)}})));
COMMANDS.push({id:'key.scale_selected',name:'Scale selected keyframes',kbd:'S',aliases:['scale','stretch','time','keyframes','keys','playhead'],run:()=>tlScaleKeys()});
COMMANDS.push({id:'key.delete_selected',name:'Delete selected keyframes',kbd:'X',aliases:['delete','remove','keyframes','keys','clear'],run:()=>tlDeleteKeys()});
COMMANDS.push({id:'key.clear',name:'Clear keyframes',aliases:['clear','remove','delete','keyframes','keys','animation'],run:()=>{for(const L of [...selSet])clearKeys(L,null)}},...['position','scale','rotation','opacity','anchor'].map(g=>({id:'key.clear_'+g,name:'Clear '+KLABEL[g]+' keyframes',aliases:['clear','keyframes','keys',g],run:()=>{for(const L of [...selSet])clearKeys(L,g)}})));

COMMANDS.push({id:'track.colour',name:'Track colour…',aliases:['track','colour','color','label','tint'],run:()=>{if(sel)trackColorMenu(sel.track,ptrCss.x,ptrCss.y)}});

$('layerName').addEventListener('dblclick',()=>{if(sel&&sel!==comp)layerRename(sel)}); // double-click the name in Properties = rename this layer only
