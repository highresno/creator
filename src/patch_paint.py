# The paint brush (Magnus 2026-12-23, thread "Build an animatable paint brush"): paintstroke.js (strokes), paintlayer.js (the layer
# and its drawings in time), brushtool.js (Brush and Eraser). Runs after text (same pattern), nested comps and the viewer's tools.
cjs=rep(cjs,"typeof A.v[p]==='string'?txaMix(","typeof A.v[p]==='string'?A.v[p][0]==='@'?A.v[p]:txaMix(") # '@…' names a drawing: held until the next key
cjs=rep(cjs,"  if(txReady)txUpdate(c.zoom,!!anim);\n","  if(txReady)txUpdate(c.zoom,!!anim);\n  if(pdReady)pdUpdate(c.zoom,!!anim);\n")
cjs=rep(cjs,"txUpdate(res,false);renderLayerEffects(res);","txUpdate(res,false);pdUpdate(res,false);renderLayerEffects(res);") # nestcomp.js
cjs=rep(cjs,"  drawStack(c,ox,oy);\n  drawOverlay","  drawStack(c,ox,oy);if(pdReady)pdPickRead();\n  drawOverlay")
cjs=rep(cjs,"if(typeof ViewTools==='object')ViewTools.draw(oc,","if(pdReady)pdOverlay(c,ox,oy);if(typeof ViewTools==='object')ViewTools.draw(oc,")
cjs=rep(cjs,"&&inside(layers[i],wx,wy))return layers[i];","&&lyHit(layers[i],wx,wy))return layers[i];")
for _f in ('paintstroke.js','paintlayer.js','brushtool.js'): cjs=append_canvas_script(cjs,_f)
ccss+='\n'+open(os.path.join(HERE,'paint.css')).read()
