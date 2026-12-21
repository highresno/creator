# Global shortcut system (Magnus 2026-12-21, thread "Plan one global shortcut system"): keymap.js holds the ONE key list,
# the dispatcher (first in line), M mute, Num / solo for effects and nodes, F in Properties/Nodes, Shift+M markers,
# contextual search (recent + pinned per panel, greyed when it doesn't fit) and Settings > Keys.
cjs=rep(cjs,"'use strict';\n{\n","'use strict';\n{\naddEventListener('keydown',e=>kmDown(e),true); // keymap.js: every key goes through the one key list first\n")
# M = mute: a muted layer is out of the picture
cjs=rep(cjs,"const inTime=L=>T>=L.in&&T<L.out&&!tlHidden(L)&&","const inTime=L=>T>=L.in&&T<L.out&&!tlHidden(L)&&!L.muted&&")
# Num / on effects: only the soloed effects of a layer render
cjs=rep(cjs,"const list=(L.preview||L.effects).filter(e=>e.enabled&&RENDERERS[e.effect]);","const list=(L.preview||L.effects).filter(e=>e.enabled&&kmFxOn(L,e)&&RENDERERS[e.effect]);")
# nodes: a muted node (or one outside the solo) passes its first input through
cjs=rep(cjs,"    else if(n.type==='blend'){const A=ev(n.inp.a)","    else if(kmNgBypass(g,n))r=ev(n.inp[NODE_TYPES[n.type].ins[0]]);\n    else if(n.type==='blend'){const A=ev(n.inp.a)")
cjs=rep(cjs,"var ngKey=e=>{const g=ngOf(e);return g?JSON.stringify([g.nodes,g.exposed]):''};","var ngKey=e=>{const g=ngOf(e);return g?JSON.stringify([g.nodes,g.exposed,[...kmNgSolo].filter(k=>k.startsWith(g.id+':'))]):''};")
# the dashed solo frame also goes round Properties / Nodes while an effect or node is soloed
cjs=rep(cjs,"function tlSoloFrame(){const want=new Set();","function tlSoloFrame(){const want=new Set(kmSoloAreas());")
# Settings > Keys is wide
cjs=rep(cjs,"  body.append(SETTINGS_TABS.find(t=>t.id===settingsTab).body());","  settingsEl.classList.toggle('wide',settingsTab==='keys');body.append(SETTINGS_TABS.find(t=>t.id===settingsTab).body());")
# contextual search
cjs=rep(cjs,"function openSearch(filter,x,y){\n  closeMenu();closeSearch();tipHide();","function openSearch(filter,x,y){\n  closeMenu();closeSearch();tipHide();kmSearchOpen(); // the panel under the pointer, before the box covers it")
cjs=rep(cjs,"function closeSearch(){if(!srch)return;","function closeSearch(){if(!srch)return;kmSearchClose();")
cjs=rep(cjs,"  return out.sort((a,b)=>b.score-a.score).slice(0,14);\n}\nfunction instFromItem","  return kmSearchPost(out,text);\n}\nfunction instFromItem")
cjs=rep(cjs,"      b.addEventListener('click',ev=>runItem(it,ev));","      b.addEventListener('click',ev=>runItem(it,ev));b.addEventListener('contextmenu',ev=>{ev.preventDefault();ev.stopPropagation();kmPinToggle(it);update()}); // right-click = pin / unpin in this panel")
cjs=rep(cjs,"function runItem(it,ev){\n  if(it.disabled){toast(it.disabled);return}","function runItem(it,ev){\n  if(it.disabled){toast(it.disabled);return}\n  kmRecent(it);")
# one key per action: the layout menu shows Tab for maximize (Alt+Space dropped)
ljs=rep(ljs,"hint:'Alt Space', act:() => toggleMax(id)","hint:'Tab', act:() => toggleMax(id)")
_k=cjs.rindex('\n}')
cjs=cjs[:_k]+'\n'+open(os.path.join(HERE,'keymap.js')).read()+cjs[_k:]
ccss+='\n'+open(os.path.join(HERE,'keymap.css')).read()
