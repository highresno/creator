# Properties = the List version (Magnus 2026-12-21): propslist.js builds the layer's list + picked blocks
cjs=rep(cjs,"""  transformRows(body);
  // Magnus 2026-12-20: ALL the layer's effects, closed; double-click opens one, a click on another closes it (like the timeline rows)
  if(sel.fxExp&&!findFx(sel.fxExp))sel.fxExp=null;
  if(sel.effects.length)body.append(el('div','rowgap'),...sel.effects.map(effectBlock));""","""  propsList(body); // list + picked blocks (propslist.js)""")
cjs=rep(cjs,"const body=$('pbody'),bar=$('stackbar');body.innerHTML='';","const body=$('pbody'),bar=$('stackbar');body.innerHTML='';body.classList.remove('haslist');")
cjs=rep(cjs,"const open=sel&&sel.fxExp===e.uid,def=EFFECTS[e.effect]","const open=plForce||(sel&&sel.fxExp===e.uid),def=EFFECTS[e.effect]")
_k=cjs.rindex('\n}')
cjs=cjs[:_k]+'\n'+open(os.path.join(HERE,'propslist.js')).read()+cjs[_k:]
ccss+='\n'+open(os.path.join(HERE,'propslist.css')).read()
