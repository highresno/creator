cjs=rep(cjs,"icon:ICON.sparkles,disabled:why","icon:cmdIcon('effect.'+id)||ICON.sparkles,disabled:why") # every effect has its own icon in search too
cjs=rep(cjs,"sel.fxShow=true;","tlRowSet(sel).add('grp:fx:'+inst.uid);")
# Nodes (Magnus 2026-12-21): effectnodes.js (graph data, renderer, Properties body, Nodes panel) + its hooks
cjs=rep(cjs,"const parts=list.map(e=>JSON.stringify([e.effect,e.values]))","const parts=list.map(e=>JSON.stringify([e.effect,e.values,e.effect==='effect_nodes'?ngKey(e):fxTimed(e.effect,e.values)?T:0]))")
cjs=rep(cjs,"  closeSearch();\n  if(it.kind==='command'||it.kind==='media'){it.run();return}\n  const inst=instFromItem(it);","  closeSearch();\n  if(it.kind==='command'||it.kind==='media'){it.run();return}\n  if(ngSearchHook(it))return; // over the Nodes panel an effect becomes a node\n  const inst=instFromItem(it);")
cjs=rep(cjs,"  pChange('add '+it.name,()=>{sel.effects.push(inst);P.selected=inst.uid},true);","  AppHistory.group('add '+it.name,()=>{ngAttach(inst);pChange('add '+it.name,()=>{sel.effects.push(inst);P.selected=inst.uid},true)}); // with the graph it may need\n  ")
cjs=rep(cjs,"function fxPick(uid,open){if(!sel)return;","function fxPick(uid,open){if(!sel)return;if(open){const f=sel.effects.find(x=>x.uid===uid);if(f&&f.effect==='effect_nodes')requestAnimationFrame(ngShow)} /* opening Nodes shows its graph in the Nodes panel */")
cjs=rep(cjs,"{const e=fxKInst(L,g);if(e)v.v=structuredClone(e.values[fxKG(g).pid])}","{const e=fxKInst(L,g);if(e)v.v=fxVal(e,fxKG(g).pid)}")
cjs = append_canvas_script(cjs, 'nodecanvas.js')
cjs = append_canvas_script(cjs, 'effectnodes.js')
cjs = append_canvas_script(cjs, 'nodeshell.js') # how every node is drawn, in one place
ccss+='\n'+open(os.path.join(HERE,'effectnodes.css')).read()+'\n'+open(os.path.join(HERE,'nodeshell.css')).read()
# colour effects (Magnus 2026-12-21): Curves, Gradient Map, Map Range + their widgets, after the nodes (they add node types)
cjs = append_canvas_script(cjs, 'fxcolor.js')
cjs = append_canvas_script(cjs, 'nodetools.js')
ccss+='\n'+open(os.path.join(HERE,'fxcolor.css')).read()
# the Nodes editor type (layouts): icon HierarchySquare04, and a way to show it from the canvas script
ljs=rep(ljs,"const EDITORS = ['viewer','properties','timeline','media'];","const EDITORS = ['viewer','properties','timeline','media','nodes'];")
ljs=ljs.replace("Shift+F1–F4","Shift+F1–F5").replace("Shift F1 – F4","Shift F1 – F5")
ljs=rep(ljs,"  'editor.media':'Media',","  'editor.media':'Media', 'editor.nodes':'Nodes',")
ljs=rep(ljs,"media:'media', scopes:'scopes',","media:'media', nodes:'nodes', scopes:'scopes',")
ljs=rep(ljs,"const ICON = {\n","const ICON = {\n  nodes:"+_json.dumps('<svg viewBox="0 0 24 24" aria-hidden="true" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">'+open(os.path.join(HERE,'nodes_icon.txt')).read().strip()+'</svg>')+", // HierarchySquare04Icon\n")
ljs=rep(ljs,"window.CreateMaximize = () => toggleMax(MAX || HOT);","""window.CreateMaximize = () => toggleMax(MAX || HOT);
// show an editor (Nodes opens the Nodes panel): an area already showing it, else a tab of an area that has it, else a new tab on the timeline's area
window.CreateShowEditor = e => { const ids = [...document.querySelectorAll('.area')].map(a => a.dataset.id), nn = ids.map(id => [id, (locate(id) || {}).n]).filter(x => x[1]);
  if (nn.some(([, n]) => n.tabs[n.ti] === e)) return true;
  const has = nn.find(([, n]) => n.tabs.includes(e)); if (has){ setEditor(has[0], e); return true; }
  const tl = nn.find(([, n]) => n.tabs[n.ti] === 'timeline'); if (!tl) return false;
  commit('add tab', () => { const n = locate(tl[0]).n; n.tabbed = true; n.tabs.push(e); n.ti = n.tabs.length - 1; }, true); return true; };""")
cjs=rep(cjs,"timeline:document.getElementById('timelineHost')}","timeline:document.getElementById('timelineHost'),nodes:document.getElementById('nodesHost')}")

# Supply context-specific results to the existing command palette.
cjs = append_canvas_script(cjs, 'nodegroups.js')
cjs = append_canvas_script(cjs, 'nodepalette.js')
cjs = append_canvas_script(cjs, 'nodeutils.js')
cjs = append_canvas_script(cjs, 'nodevalues.js')
cjs=rep(cjs,"srch.items=searchItems(inp.value,filter)","srch.items=typeof filter==='function'?filter(inp.value):searchItems(inp.value,filter)")

cjs = append_canvas_script(cjs, 'nodesections.js')
cjs = append_canvas_script(cjs, 'nodeedit.js')
cjs = append_canvas_script(cjs, 'nodeplacement.js')
cjs = append_canvas_script(cjs, 'nodekeys.js')
cjs = append_canvas_script(cjs, 'nodegroupedit.js')
cjs = append_canvas_script(cjs, 'nodetransform.js')
# more effects: each is an effect on a layer and a node (fxAdd in fxlook.js)
cjs = append_canvas_script(cjs, 'fxlook.js')
cjs = append_canvas_script(cjs, 'fxkey.js')
cjs = append_canvas_script(cjs, 'fxwarp.js')
cjs = append_canvas_script(cjs, 'fxgen.js')
cjs = append_canvas_script(cjs, 'nodenumbers.js')
cjs = append_canvas_script(cjs, 'nodemedia.js')
cjs = append_canvas_script(cjs, 'nodealpha.js')
cjs = append_canvas_script(cjs, 'nodezone.js')
