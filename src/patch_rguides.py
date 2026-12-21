# Ruler guides (Magnus 2026-12-21, thread "Build perfect guides from rulers"): src/rguides.js + rguides.css.
# Lines pulled from the viewer's rulers, per comp (comp.rguides), drawn over the picture and marked on the rulers.
cjs=rep(cjs,"  drawCompGuides(c,ox,oy);\n  if(S.rulers)drawRulers(c,ox,oy);\n","  drawCompGuides(c,ox,oy);\n  rgDraw(c);\n  if(S.rulers)drawRulers(c,ox,oy);\n  rgRulerMarks(c);\n")
# Ctrl snapping of a moving layer also finds the guides
cjs=rep(cjs,"  const targets=[0,full/2,full];\n","  const targets=[0,full/2,full,...rgTargets(axis)];\n")
# a new comp starts with no guides (its fields are copied from the current comp)
cjs=rep(cjs,"const f={...comp,name:","const f={...comp,rguides:[],name:",2)
_k=cjs.rindex('\n}')
cjs=cjs[:_k]+'\n'+open(os.path.join(HERE,'rguides.js')).read()+cjs[_k:]
ccss+='\n'+open(os.path.join(HERE,'rguides.css')).read()
