// ===== WHEN A COMMAND CAN RUN (Magnus 2026-12-22: what would do nothing now is grey, everywhere) =====
// RULE: every command says here what it needs. One answer, kmWhy(id, panel), is used by the search (Recent and Pinned too),
// the key, right-click menus ({cmd:'id'} in openMenu) and the File / Edit menus. A header button with a command: disabled=!!kmWhy(id).
// '' = it can run now; otherwise the short reason, shown on the grey row.
// New command: add its id to CMD_NEEDS ('always' when it always does something). A key ending in _ covers all ids that start
// with it. build.py stops on a command without a line here or without an icon, and tests/wneeds.js runs every command in
// several projects: a white one must change something, a grey one must not.
// Test the thing the command really works on (the same list its run() uses), not something that is usually true.
var ndGraph=()=>ngTarget()?.g,ndNodes=ok=>{const g=ndGraph();return !!g&&ngPicked(g).some(ok)};
var ndPick=()=>[...selSet].filter(L=>layers.includes(L)); // what the layer commands work on
var ndActive=()=>sel&&sel!==comp&&layers.includes(sel)?sel:null; // what the one-layer commands work on
var ndNoLayer=()=>layers.length?'No layer selected':'No layers';
var ndNoNode=ok=>!ndGraph()?'No Nodes':ndNodes(()=>true)?'Not for this node':'No node selected';
var ndVal=()=>drvHover&&drvHover.addr&&lyByUid(drvHover.addr.u)?drvHover.addr:null; // the value under the pointer
var ndEx=()=>{const a=ndVal();return a&&exCan(drvHover)&&!tlLocked(lyByUid(a.u))?[lyByUid(a.u),exGroupOf(a.k)]:null};
var ndShown=id=>{const h=document.getElementById(id);return !!h&&h.isConnected&&h.getClientRects().length>0};
var ndMedia=()=>window.CreateMedia&&CreateMedia.selected?tlMediaItems(CreateMedia.selected()):[];
var ndNear=(a,b)=>Math.abs(a-b)<1e-6;
// each need: (arg) => true, or the reason
var ndPicks=l=>tlKsel.size>0||selSet.size!==l.length||l.some(L=>!isSel(L)); // selecting just these changes something
var NEEDS={
  always:()=>true,
  comp:()=>!!COMPS[compCur]||'No comp',
  comps:()=>COMPS.length+mediaComps().filter(m=>compLinked(m)<0).length>(COMPS[compCur]?1:0)||'No other comp',
  otherTabs:()=>compTabs().length>1||'No other tab',
  undo:()=>AppHistory.done.length>0||'Nothing to undo',
  redo:()=>AppHistory.undone.length>0||'Nothing to redo',
  layers:()=>layers.some(tlSoloOn)||'No layers',
  layer:()=>ndPick().length>0||ndNoLayer(),
  selected:()=>!!ndActive()||tlTrkOn().length>0||ndNoLayer(),
  active:()=>!!ndActive()||ndNoLayer(),
  track:()=>tlTrkOn().length>0||'No track selected',
  trackUsed:()=>tlTrkOn().some(tr=>onTrack(tr).length)||(tlTrkOn().length?'The track is empty':'No track selected'),
  picture:()=>!ndActive()?ndNoLayer():!sel.audioOnly||'Audio only',
  text:()=>ndActive()?.kind==='Text'||'No text layer selected',
  paint:()=>pdIs(ndActive())||'No paint layer selected',
  drawingHere:()=>{const l=fwAll(sel).filter(pdIs);return !l.some(inTime)?'Playhead is outside':l.some(L=>inTime(L)&&!pdMarks(L).some(k=>k.f===T)&&(pdMarks(L).length>0||T!==L.in))||'Already a drawing here'},
  drawingPicked:()=>fwAll(sel).some(L=>pdIs(L)&&pdPicked(L))||'No drawing to copy',
  axis:tag=>txaChoices(sel).some(x=>x.id===TXA_AX+tag)||'Not in this font',
  sound:()=>!ndPick().length?ndNoLayer():ndPick().some(L=>(L.audio||L.audioOnly)&&!tlLocked(L))||'No audio',
  inside:()=>tlCutTargets().length>0||(!layers.length?'No layers':tlUnder().length?'No clip selected or under the pointer':'Playhead is outside'), // tledit.js
  insideAny:()=>tlUnder().length>0||(layers.length?'Playhead is outside':'No layers'),
  clips:()=>tlPicked().length>0||ndNoLayer(),
  clipsAny:()=>{const l=layers.filter(tlFree);return !l.length?'No clips':ndPicks(l)||'Already selected'},
  clipAtHead:()=>{const L=tlAtHead();return !L?'No clip at the playhead':ndPicks([L])||'Already selected'},
  clipsOrGap:()=>tlPicked().length>0||!!tlGapAt()||'No clip selected and no gap under the pointer',
  clipsCopied:()=>!tlClip?'Nothing copied':tlPasteOk().length>0||NC_SELF,
  step:by=>!!tlStepRoom(...by.split('/').map(Number))||(tlPicked().length?'No room there':ndNoLayer()),
  edge:dir=>tlEdge(+dir)!=null||'No clip edge there',
  notFirst:()=>T>0||'Already there',
  setRange:k=>(k==='end'?Math.max(comp.rs,T)!==comp.re:Math.min(T,comp.re)!==comp.rs)||'Already there',
  reset:p=>fwAll(sel).some(L=>{if(p!=='anchor')return !c3IsReset(L,p);if(c3IsCam(L)||L.audioOnly)return false;const b=boxOf(L);return !ndNear(L.ax,(b[0]+b[2])/2)||!ndNear(L.ay,(b[1]+b[3])/2)||!!L.d3&&!ndNear(L.az||0,0)})||'Already reset',
  unkeyed:g=>!c3All(sel,g).length?'Not for a camera':fwAll(sel).some(L=>c3All(L,g).some(x=>!keyAt(L,x,T)))||'Already keyed here',
  keyed:g=>!ndPick().length?ndNoLayer():ndPick().some(L=>g?c3All(L,g).some(x=>animated(L,x)):L.keys)||'No keyframes',
  // 3D layers and cameras (space3d.js)
  threeD:()=>ndPick().some(L=>c3Can(L)&&!tlLocked(L))||(ndPick().some(c3Can)?'Track is locked':'Not for this layer'),
  space:()=>c3Some()||'No 3D layers',
  flatView:()=>!c3FreeNow()||'In the 3D view',
  cameraHere:()=>!c3Active()?'No camera':!c3FreeNow()?'Already the camera view':!tlLocked(c3Active())||'Track is locked',
  notCamera:()=>!c3IsCam(sel)||'Not for a camera',
  shape:()=>vcPicked(vcHost()).length>0||'No shape selected',
  shapeForm:()=>vcShapes(vcHost()).some(e=>vcPicked(vcHost()).includes(e.uid)&&e.values.sh_form!=='path'&&!vcSrc(e.values))||'Already a path',
  shapeDrawn:()=>vcShapes(vcHost()).some(e=>vcPicked(vcHost()).includes(e.uid)&&!vcSrc(e.values))||'Not a drawn shape',
  shapePath:()=>vcPaths(vcHost(),vcPicked(vcHost())).length>0||'Not a path',
  maskable:()=>mskCan(sel)||'Nothing to mask here',
  maskOn:()=>!!mskActive()||'No mask selected',masks:()=>mskAll().length>0||'No masks',masksFree:()=>mskFree().length>0||'No unused masks',
  keys:()=>[...tlKsel].some(k=>{const [u,g,f]=k.split('~'),L=kidL(u);return L&&L.keys&&!tlLocked(L)})||'No keyframe selected',
  openValues:()=>SS_SAVE_WHY(),
  rows:()=>!ndPick().length?ndNoLayer():ndPick().some(L=>tlRowSet(L).size||tlUVals(L).length)||'No keyframes',
  solo:()=>!!tlSolo||'No solo',
  anySolo:()=>!!tlSolo||kmFxSolo.size>0||kmNgSolo.size>0||'No solo',
  soloLayer:()=>!!tlSolo||kmSelLayers().length>0||ndNoLayer(),
  parentable:()=>!ndPick().length?ndNoLayer():ndPick().some(L=>L.parent)||layers.some(o=>!ndPick().some(L=>lyDescends(o,L)))||'No other layer',
  parented:()=>!ndPick().length?ndNoLayer():ndPick().some(L=>L.parent)||'No parent',
  effect:()=>kmFxSel().length>0||'No effect selected',
  effectNotText:()=>kmFxSel().some(e=>!EFFECTS[e.effect].fixed)||'No effect selected',
  effectNamed:()=>!!(ndActive()&&P.selected&&InlineName.can('fx',P.selected)&&findFx(P.selected))||'No effect selected',
  effects:()=>!ndActive()?ndNoLayer():fwAll(sel).some(L=>(L.effects||[]).some(e=>!vcFixed(e)))||'No effects',
  time:to=>T!==(to==='start'?comp.rs:comp.re)||'Already there',
  timeline:()=>ndShown('timelineHost')||'Timeline is not open',
  media:()=>ndShown('mediaHost')||'Media is not open',
  binPicked:()=>window.CreateMedia&&CreateMedia.pickedBins().length>0||'No bin selected',
  smartRule:()=>window.CreateMedia&&CreateMedia.canSaveSmart()||'No media search to save',
  mediaFits:()=>!ndMedia().length?'No media selected':ncFits(ndMedia()[0])||NC_SELF,
  mediaPicked:()=>ndMedia().length>0||'No media selected',
  mediaPicture:()=>window.CreateMedia&&CreateMedia.colorItems().length>0||'No media selected',
  unlockedAny:()=>ncPick().length>0||'Track is locked',
  layerGroup:()=>!!tgNow()||'No group selected',
  groupLayers:()=>tgLayers(tgNow()).length>0||'The group is empty',
  groupSelect:()=>{const ls=tgSelectable(tgNow());return ls.length>0&&(ls.length!==selSet.size||ls.some(L=>!selSet.has(L)))||(ls.length?'Already selected':'No layers to select')},
  groupAdd:()=>ndPick().some(L=>!tgNow().l.includes(L.uid))||'Already in the group',
  groupRemove:()=>ndPick().some(L=>tgNow().l.includes(L.uid))||'Not in the group',
  compLayer:()=>!!ncOf(sel)||'Not a comp',
  unlocked:()=>!tlLocked(sel)||'Track is locked',
  // Nodes
  graph:()=>!!ndGraph()||'No Nodes',
  ownGraph:()=>!ndGraph()?'No Nodes':!ndGraph().outputs||'Not for a group',
  graphOrPin:()=>!!(ngPin||ndGraph())||'No Nodes',
  node:()=>ndNodes(()=>true)||ndNoNode(),
  nodes2:()=>ndGraph()&&ngPicked(ndGraph()).length>1||(ndGraph()?'Fewer than two nodes selected':'No Nodes'),
  toInsert:()=>ngPicked(ndGraph()).filter(n=>!['in','out','inputs'].includes(n.type)).length>1||'Only the group is selected',
  nodeNot:types=>ndNodes(n=>!types.split(',').includes(n.type))||ndNoNode(),
  nodeWide:()=>ndNodes(n=>n.w&&ngCanWide(n))||(ndNodes(()=>true)?'Already the usual width':ndNoNode()),
  nodeOff:()=>ndNodes(n=>n.type!=='out'&&!(n.type==='in'&&!n.onlyInput))||ndNoNode(),
  nodeShow:()=>!!ngShown||(ndGraph()&&ngPicked(ndGraph()).length>1?'Several nodes selected':ndNodes(n=>!['out','frame'].includes(n.type))||ndNoNode()),
  nodeMenu:()=>ndNodes(n=>n.type==='menu_switch')||(ndGraph()?'No Menu Switch selected':'No Nodes'),
  nodeGroup:()=>ndNodes(n=>n.group)||(ndGraph()?'No group selected':'No Nodes'),
  groupName:()=>!!ndGraph()&&(!!ndGraph().outputs||ndNodes(n=>n.group))||(ndGraph()?'No group selected':'No Nodes'),
  inGroup:()=>!!ndGraph()?.outputs&&ngGroupUsers(ndGraph()).length>0||'Not in a group',
  nodesCopied:()=>!!ngClip||'Nothing copied',
  library:()=>ngLibrary().length>0||'The library is empty',
  // markers and ruler guides
  markers:()=>mkAll().length>0||'No markers',
  marker:()=>mkPicked().length>0||'No marker selected',
  markerEdit:()=>mkPicked().some(p=>mkCanEdit(p.o))||'No marker selected',
  markerLong:()=>mkPicked().some(p=>p.m.d)||'No marker with a length selected',
  markerNext:()=>mkAll().some(p=>p.a>T)||'No marker after the playhead',
  markerPrev:()=>mkAll().some(p=>p.a<T)||'No marker before the playhead',
  markersComp:()=>mkList(comp).length>0||'No comp markers',
  markersClip:()=>!kmSelLayers().length?ndNoLayer():kmSelLayers().some(L=>mkCanEdit(L)&&mkList(L).length)||'No markers',
  guide:()=>rgList().some(g=>g.id===rgSel)&&!rgLocked()||'No guide selected',
  guides:()=>rgList().length>0||'No guides',
  overlay:()=>S.guides.length>0||'No guide is on',
  // the value or name under the pointer
  value:()=>!!ndVal()||'No value under the pointer',
  valuePaste:()=>{const a=ndVal(),d=a&&drvOf(a);return !!drvClip&&drvClip.comp===compCur&&!!lyByUid(drvClip.a.u)&&!drvSame(drvClip.a,a)&&!(d&&drvSame(d,drvClip.a))||'No value copied'},
  driver:()=>!!drvOf(ndVal())||'No driver',
  driven:()=>drvIsMaster(drvOf(ndVal())||ndVal())||'Drives nothing',
  exValue:()=>!!ndEx()||'No value under the pointer',
  expression:()=>!!exOf(...ndEx())||'No expression',
  expressionOn:()=>exOn(...ndEx())||'No expression',
  several:()=>{const t=kmNumberKind(kmCtx);return !t?'Select several first':InlineName.canNumber(t)||'Already numbered'},
  mediaNamed:()=>window.CreateMedia&&CreateMedia.canRename()||'No media selected',
  name:()=>!!kmName&&InlineName.canReset(kmName.type,kmName.id)||'No renamed name under the pointer',
};
// command -> needs, checked in this order (space = and, name:arg). A panel map when the key does something else per panel.
var CMD_NEEDS={
  'app.settings':'always','app.keys':'always','area.maximize':'always','file.import':'always','file.new_project':'always','view.clean':'always','view.transform':'comp',
  'edit.undo':'undo','edit.redo':'redo','edit.deselect':'selected',
  'comp.new':'always','comp.switch':'comps','comp.rename':'comp','comp.close':'comp','comp.close_others':'comp otherTabs','comp.close_all':'comp',
  'view.frame_selected':{properties:'always',nodes:'graph','*':'comp'},'view.frame_comp':'comp','view.frame_all':'comp','view.actual_pixels':'comp',
  'view.rulers':'comp flatView','view.pixel_grid':'comp flatView','view.dots':'comp','guide.off':'comp flatView overlay','guide._':'comp flatView','view.free_3d':'comp space','view.camera_here':'comp space cameraHere','layer.three_d':'layer threeD',
  'rguide.add_':'comp flatView','rguide.show':'comp flatView','rguide.lock':'comp flatView','rguide.edit':'comp flatView guide','rguide.clear':'comp flatView guides',
  'time.play':'comp','time.start':'comp time:start','time.end':'comp time:end','time.prev_frame':'comp notFirst','time.next_frame':'comp','time.back_10':'comp notFirst','time.forward_10':'comp','time.prev_edge':'comp edge:-1','time.next_edge':'comp edge:1','time.set_start':'comp setRange:start','time.set_end':'comp setRange:end','time.auto_key':'always',
  'timeline.frame_all':'timeline comp','timeline.frame_selected':'timeline comp','timeline.search_values':'timeline layers','timeline.save_search':'timeline openValues','tool._':'always',
  'layer.new_':'always','layer.duplicate':'layer','layer.delete':'layer','layer.split':'inside','layer.trim_':'inside','layer.ripple_start':'inside','layer.ripple_end':'inside','layer.split_all':'insideAny','layer.ripple_delete':'clipsOrGap',
  'layer.copy':'clips','layer.cut':'clips','layer.paste':'clipsCopied','layer.select_all':'clipsAny','layer.select_at_playhead':'clipAtHead',
  'layer.nudge_left':'step:-1/0','layer.nudge_right':'step:1/0','layer.nudge_left_10':'step:-10/0','layer.nudge_right_10':'step:10/0','layer.track_up':'step:0/1','layer.track_down':'step:0/-1',
 'layer.sound':'sound',
  'layer.rename':'active unlocked','layer.label_colour':'active','layer.solo_viewer':'solo','layer.replace_source':'active notCamera unlocked mediaFits','layer.precompose':'layer unlockedAny','layer.open_comp':'active compLayer',
  'layer.reset_position':'picture reset:position','layer.reset_rotation':'picture reset:rotation','layer.reset_scale':'picture reset:scale','layer.center_anchor':'picture reset:anchor',
  'timeline.groups':'timeline comp','layer.group_new':'layer','layer.group_solo':'layerGroup groupLayers','layer.group_select':'layerGroup groupSelect',
  'layer.group_add':'layerGroup layer groupAdd','layer.group_remove':'layerGroup layer groupRemove','layer.group_rename':'layerGroup','layer.group_delete':'layerGroup',
  'layer.parent':'parentable','layer.clear_parent':'parented','layer.remove_all_effects':'effects','effect_name.rename':'effectNamed',
  'layer.solo':{properties:'effect',nodes:'node','*':'soloLayer'},'km.solo_end':'anySolo',
  'km.mute':{properties:'effectNotText',nodes:'nodeNot:in,out','*':'layer'},'km.show_keyed':'rows','km.marker':'comp',
  'km.duplicate_move':{nodes:'nodeNot:out','*':'timeline layer'},
  'key.position':'picture unkeyed:position','key.scale':'picture unkeyed:scale','key.rotation':'picture unkeyed:rotation','key.opacity':'picture unkeyed:opacity',
  'key.clear':'keyed','key.clear_position':'keyed:position','key.clear_scale':'keyed:scale','key.clear_rotation':'keyed:rotation','key.clear_opacity':'keyed:opacity','key.clear_anchor':'keyed:anchor',
  'key.scale_selected':'timeline keys','key.delete_selected':'keys',
  'track.hidden':'trackUsed','track.locked':'trackUsed','track.colour':'track','track.rename':'track',
  'shape.trim':'shape shapeDrawn','shape.repeat':'shape shapeDrawn','shape.offset':'shape shapeDrawn','shape.to_path':'shape shapeForm','shape.close':'shape shapePath','shape.reverse':'shape shapePath',
  'mask.new':'active unlocked maskable','mask.gradient':'active unlocked maskable','mask.brush':'active unlocked maskable','mask.layer':'active unlocked maskable','mask.link':'active unlocked maskable masks','mask.follow':'active unlocked maskOn','mask.purge':'comp masksFree',
  'text.new':'always','text.tool':'comp','text.edit':'text','text.load_font':'text','text.animate_':'text',
  'text.animate_ax_wght':'text axis:wght','text.animate_ax_wdth':'text axis:wdth','text.animate_ax_slnt':'text axis:slnt',
  'paint.brush':'always','paint.eraser':'always','paint.new_drawing':'paint unlocked drawingHere','paint.duplicate_drawing':'paint unlocked drawingHere drawingPicked','paint.onion':'comp',
  'marker.delete':'markerEdit','marker.rename':'markerEdit','marker.colour':'markerEdit','marker.goto':'markers','marker.next':'markerNext','marker.prev':'markerPrev',
  'marker.select_all':'markers','marker.range':'markerLong','marker.delete_comp':'markersComp','marker.delete_clips':'markersClip',
  'value.copy_value':'value','value.paste_driver':'value valuePaste','value.remove_driver':'value driver','value.select_driven':'value driven',
  'value.expression':'exValue','value.expression_toggle':'exValue expression','value.expression_bake':'exValue expressionOn','value.expression_remove':'exValue expression',
  'name.reset':'name','name.number':'several','media.rename':'media mediaNamed',
  'media.new_comp':'mediaPicked','media.color_profile':'mediaPicture','media.delete_bin':'media binPicked','media.save_smart_bin':'media smartRule','media.save_smart_bin_new':'media smartRule','media.bins':'media','media.details':'media','media.grid':'media','media.list':'media',
  'nodes.open_panel':'always','nodes.new_graph':'always','nodes.palette':'graph','nodes.add_':'graph','nodes.arrange':'graph','nodes.select_all':'graph',
  'nodes.rename_graph':'graph','nodes.delete_graph':'graph','nodes.duplicate_graph':'ownGraph','nodes.pin':'graphOrPin','nodes.library_save':'graph','nodes.library_remove':'library',
  'nodes.show':'nodeShow','nodes.pull_out':'nodeNot:in,out,frame','nodes.link_picked':'nodes2','nodes.select_linked':'node','nodes.group':'nodeNot:in,out,inputs',
  'nodes.menu_item':'nodeMenu','nodes.ungroup':'nodeGroup','nodes.rename_group':'groupName','nodes.insert_group':'nodeGroup toInsert','nodes.separate':'inGroup nodeNot:in,out,inputs',
  'nodes.rename':'nodeNot:in,out,reroute','nodes.label_colour':'nodeNot:reroute','nodes.reset_width':'nodeWide','nodes.picture':'nodeNot:out,frame,reroute','nodes.time':'nodeNot:out,frame,reroute',
  'nodes.fold':'nodeNot:frame,reroute','nodes.hide_unused':'nodeNot:frame,reroute,out','nodes.swap':'nodeNot:in,out,inputs,frame,reroute',
  'nodes.copy':'nodeNot:out','nodes.cut':'nodeNot:out','nodes.paste':'graph nodesCopied',
};
// Several layers selected (Magnus 2026-12-23, the rule is in follow.js): what a command does to the active layer it does to all of them.
// Every command that needs the active layer says here that it does ('all'), or why it is for that one layer. build.py stops when a
// line is missing, and tests/wselall.js runs the commands with three layers selected.
var CMD_ACTIVE={
  'layer.rename':'all','layer.label_colour':'all','layer.replace_source':'all','layer.open_comp':'one comp is open at a time',
  'layer.reset_position':'all','layer.reset_rotation':'all','layer.reset_scale':'all','layer.center_anchor':'all','layer.remove_all_effects':'all',
  'effect_name.rename':'all','key.position':'all','key.scale':'all','key.rotation':'all','key.opacity':'all',
  'mask.new':'all','mask.gradient':'all','mask.layer':'all','mask.link':'all','mask.brush':'drawing','mask.follow':'the mask that is open',
  'shape.trim':'the shapes picked inside the layer','shape.repeat':'the shapes picked inside the layer','shape.offset':'the shapes picked inside the layer','shape.to_path':'the shapes picked inside the layer','shape.close':'the shapes picked inside the layer','shape.reverse':'the shapes picked inside the layer',
  'text.edit':'typing','text.load_font':'all','text.animate_':'all','paint.new_drawing':'all','paint.duplicate_drawing':'all',
};
const ND_ONE=['active','picture','text','paint','reset','unkeyed','effects','effectNamed','compLayer','maskable','maskOn','shape']; // the needs that look at the active layer
// the line for an id: its own, else the longest prefix ('guide._' = every id under guide.)
function kmNeedOf(id){if(Object.hasOwn(CMD_NEEDS,id))return CMD_NEEDS[id];let best=null,n=0;
  for(const k in CMD_NEEDS){if(!k.endsWith('_'))continue;const p=k.endsWith('._')?k.slice(0,-1):k;if(id.startsWith(p)&&p.length>n){best=CMD_NEEDS[k];n=p.length}}return best}
function kmNeedWhy(need){for(const part of need.split(' ')){const i=part.indexOf(':'),r=i<0?NEEDS[part]():NEEDS[part.slice(0,i)](part.slice(i+1));if(r!==true)return r||'Not now'}return ''}
function kmWhy(id,panel){const n=kmNeedOf(id);return n?kmNeedWhy(typeof n==='string'?n:n[panel]||n['*']):''}
// a found item (search): panel first, then what it needs. Effects go on the selected layer, over the Nodes panel into the graph
function kmItemWhy(it){
  if(!kmFits(it))return 'Not in '+kmPanelName(kmCtx);
  if(it.kind==='media')return kmNeedWhy('timeline');
  if(it.kind==='effect'){const def=EFFECTS[it.id];if(def&&def.disabled)return lbl(def.disabled);
    if(kmCtx==='nodes'&&NODE_TYPES[it.id])return kmNeedWhy('graph');return kmNeedWhy('active notCamera')||(def&&def.needs&&def.needs(sel))||''}
  return it.kind==='command'?kmWhy(it.id,kmCtx):''}
// a menu item {cmd:'id'}: name, key, action and grey come from the command; anything given beside it wins
function kmMenuItem(it){const c=COMMANDS.find(x=>x.id===it.cmd);if(!c)return it;
  return {label:c.name||lbl('cmd.'+c.id),kbd:c.kbd,action:c.run,...it,disabled:!!it.disabled||!!kmWhy(it.cmd,it.panel)}}
