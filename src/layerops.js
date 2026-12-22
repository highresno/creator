// Layer edits from the right-click menu (Magnus 2026-12-20: "a proper dropdown with the usual things, like Duplicate").
// They act on every selected layer. One undo step keeps the layer list before/after plus each changed layer's state.
function layerClone(L, copyPlayback=true){const N=structuredClone(projLayer(L));
  N.uid='layer'+(layerN++);
  N.tex=makeTex();
  if(copyPlayback){
    upload(N,L.src);
    if(L.video)copyVideo(N,L.video);
  }
  if(N.kind==='Solid')N.solidUp=null;return N}
function pushStruct(before,selBefore,mods,label,tracksBefore){
  const list=mods.filter(o=>JSON.stringify(o.from)!==JSON.stringify(o.to));
  const tracksAfter=tracksBefore && JSON.stringify(tlTrk);
  const trk=tracksBefore!==tracksAfter?{from:tracksBefore,to:tracksAfter}:null;
  undo.push({L:null,trk,struct:{from:before,to:[...layers],sel:{from:selBefore,to:[...selSet]}},multi:list,label});
  if(undo.length>300)undo.shift();redo.length=0}
const layerTargets=()=>layers.filter(L=>selSet.has(L));
const trackFree=(t,a,b,skip)=>!layers.some(o=>o!==skip&&o.track===t&&o.in<b&&a<o.out);
function layersDuplicate(){const ts=layerTargets();if(!ts.length)return;const before=[...layers],sb=[...selSet],made=[];
  for(const L of ts){const N=layerClone(L);let t=L.track+1;while(!trackFree(t,N.in,N.out,null))t++;N.track=t;
    N.name=L.name;layers.splice(layers.indexOf(L)+1,0,N);made.push(N)}
  tlSort();selList(made);pushStruct(before,sb,[],ts.length>1?'duplicate layers':'duplicate layer');afterLayerEdit()}
function splitLayersAt(list,f,selectNew=true){const ts=list.filter(L=>L.in<f&&f<L.out);if(!ts.length)return;
  const before=[...layers],sb=[...selSet],mods=[],made=[];
  for(const L of ts){const from=clipState(L),N=layerClone(L);splitClip(L,N,f,from);mods.push({L,from,to:clipState(L)});layers.splice(layers.indexOf(L)+1,0,N);made.push(N)}
  tlSort();if(selectNew)selList(made);pushStruct(before,sb,mods,'split');afterLayerEdit()}
function layersSplit(){splitLayersAt(layerTargets(),Math.round(T))}
function layersTrim(end){const f=Math.round(T),list=[];
  for(const L of layerTargets())if(L.in<f&&f<L.out){const from=clipState(L);if(end)L.out=f;else trimStart(L,f,from);list.push({L,from,to:clipState(L)})}
  if(list.length){pushMulti(list,end?'trim end':'trim start');afterLayerEdit()}}
function layersDelete(){const ts=layerTargets();if(!ts.length)return;const before=[...layers],sb=[...selSet],mods=[];
  for(const o of layers)if(!ts.includes(o)&&o.parent&&ts.some(L=>L.uid===o.parent)){const from=lyParState(o);lySetParent(o,null);o.parent=null;mods.push({L:o,from,to:lyParState(o)})} // children stay where they are (AE)
  for(const L of ts){L.video?.pause();layers.splice(layers.indexOf(L),1)}selList([]);pushStruct(before,sb,mods,ts.length>1?'delete layers':'delete layer');afterLayerEdit()}
function renameLayer(L,name){
  if(!name || name===L.name)return;
  const from={name:L.name,nameOwn:L.nameOwn};
  const to={name,nameOwn:true};
  Object.assign(L,to);
  pushMulti([{L,from,to}],'rename');
  afterLayerEdit();
}
// inline, where the name stands: on the clip or in Properties, whichever panel the pointer is over (rename.js)
const layerOf=uid=>layers.find(x=>x.uid===uid);
// the original of a layer: its media's name, a text layer's text, else the name it was made with
function layerOrig(L){const m=L.mid&&window.CreateMedia&&CreateMedia.item?CreateMedia.item(L.mid):null;
  if(m)return m.name;if(L.kind==='Text')return txAutoName(txValues(L));
  return L.name0??(L.nameOwn&&LY_KINDS[L.kind]?lyName(L.kind):null)}
InlineName.kind('layer',{obj:layerOf,orig:uid=>{const L=layerOf(uid);return L&&layerOrig(L)},
  reset:(uid,name)=>{const L=layerOf(uid),from={name:L.name,nameOwn:L.nameOwn},to={name,nameOwn:false};Object.assign(L,to);pushMulti([{L,from,to}],'reset name');afterLayerEdit()},
  start:()=>tlGrpKeep(),get:uid=>{const L=layers.find(x=>x.uid===uid);return L&&!tlLocked(L)?L.name:null},set:(uid,name)=>{const L=layers.find(x=>x.uid===uid);if(L)renameLayer(L,name)}});
function layerRename(L){const at=document.elementFromPoint(lastPtr[0],lastPtr[1]);
  if(tlLocked(L)){toast('Track is locked');return}
  InlineName.open('layer',L.uid,{within:at&&at.closest('#timelineHost')?'.tl-tracks':'#props',at:lastPtr})}
function afterLayerEdit(){if(typeof T==='number')for(const L of layers)evalAnim(L,T);vidSync();panelBuild();dirty=true;if(typeof tlRender==='function')tlRender(true)}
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
  {id:'layer.sound',name:'Mute audio',aliases:['sound','audio','mute','silence','unmute','volume'],run:()=>tlSoundToggle()},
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
  {id:'view.clean',name:'Hide UI and overlays',kbd:'Tab',aliases:['clean','hide','overlays','fullscreen','presentation'],run:()=>dispatchEvent(new KeyboardEvent('keydown',{code:'Tab',key:'Tab'}))},
 )}
// track switches in search too (they act on the tracks of the selected layers)
COMMANDS.push(...[['hidden','Hide / show track',['eye','visible','hide','show','solo','track']],['locked','Lock / unlock track',['lock','unlock','protect','track']],['pin','Keep keyframes open',['pin','keyframes','open','track','expand']]].map(([k,name,aliases])=>({id:'track.'+k,name,aliases,
  run:()=>{const trs=new Set([...selSet].map(L=>L.track));for(const tr of trs){const s=tlTrk[tr]=tlTrk[tr]||{};s[k]=!s[k]}if(k==='locked'){for(const L of [...selSet])if(tlLocked(L))selSet.delete(L);if(sel&&tlLocked(sel))sel=[...selSet].pop()||null;panelBuild()}dirty=true;tlRender(true)}})));
COMMANDS.push({id:'key.scale_selected',name:'Scale selected keyframes',kbd:'S',aliases:['scale','stretch','time','keyframes','keys','playhead'],run:()=>tlScaleKeys()});
COMMANDS.push({id:'key.delete_selected',name:'Delete selected keyframes',kbd:'X',aliases:['delete','remove','keyframes','keys','clear'],run:()=>tlDeleteKeys()});
COMMANDS.push({id:'key.clear',name:'Clear keyframes',aliases:['clear','remove','delete','keyframes','keys','animation'],run:()=>{for(const L of [...selSet])clearKeys(L,null)}},...['position','scale','rotation','opacity','anchor'].map(g=>({id:'key.clear_'+g,name:'Clear '+KLABEL[g]+' keyframes',aliases:['clear','keyframes','keys',g],run:()=>{for(const L of [...selSet])clearKeys(L,g)}})));

COMMANDS.push({id:'track.colour',name:'Track colour…',aliases:['track','colour','color','label','tint'],run:()=>{if(sel)trackColorMenu(sel.track,ptrCss.x,ptrCss.y)}});

// renaming what has no key of its own is a command too (every action is a command)
InlineName.kind('fx',{orig:uid=>{const f=fxOwner(uid);return f?lbl('effect.'+f.e.effect):null},empty:true,start:()=>tlGrpKeep(),get:uid=>{const f=fxOwner(uid);return f?fxName(f.e):null},set:(uid,v)=>{const f=fxOwner(uid);if(!f)return;if(sel!==f.L)selOnly(f.L);
  const e=f.e,name=v&&v!==lbl('effect.'+e.effect)?v:null;if(name===(e.name||null))return;pChange('rename '+lbl('effect.'+e.effect),()=>{e.name=name},true);tlRender(true)}});
function fxOwner(uid){for(const L of layers){const e=(L.effects||[]).find(x=>x.uid===uid);if(e)return tlLocked(L)||e.effect==='text'?null:{L,e}}return null} // the Text row of a text layer has no name of its own
function renameFx(e){const at=document.elementFromPoint(lastPtr[0],lastPtr[1]);InlineName.open('fx',e.uid,{within:at&&at.closest('#timelineHost')?'#timelineHost':'#props',at:lastPtr})}
COMMANDS.push({id:'effect_name.rename',name:'Rename effect',aliases:['effect','name','rename'],panels:['properties','timeline'],run:()=>{const e=sel&&sel.effects.find(x=>x.uid===P.selected);if(e)renameFx(e);else toast('No effect selected')}},
  {id:'track.rename',name:'Rename track',aliases:['track','name','rename'],panels:['timeline'],run:()=>{if(sel)trackRename(sel.track)}});
