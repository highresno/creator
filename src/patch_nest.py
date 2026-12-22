# A comp inside a comp + the path row (Magnus 2026-12-22, thread "Show the path of nested comps"): nestcomp.js, nestpath.js.
# Runs after text and expressions: it turns their finished paint loop into drawStack(), used for the screen and for nested comps.
_a=cjs.index("  // the stack\n");_b=cjs.index("  sceneShow();",_a)
_stack=cjs[_a:_b];cjs=cjs[:_a]+"  drawStack(c,ox,oy);lyAhead=null;\n"+cjs[_b:]
_stack=rep(_stack,"  // the stack\n","")
_stack=rep(_stack,"gl.uniform1f(LP.u.nearest,","gl.uniform1f(LP.u.flip,ncFlip);gl.uniform1f(LP.u.nearest,")
_stack=rep(_stack,"S.outside?S.outsideOp/100:0","S.outside&&!ncFB?S.outsideOp/100:0") # a nested comp is cropped at its frame
_stack=rep(_stack,"S.grid?Math","S.grid&&!ncFB?Math")
cjs=rep(cjs,"function paint(now){try{","// pass 2: the layers of the comp that is in place now, into SCENE: the viewer's picture or a nested comp's texture (color.js, nestcomp.js)\nfunction drawStack(c,ox,oy){\n  if(!ncFB&&lyReady)lyAdjustAhead(c,ox,oy); // Adjustment layers need the whole comp (layers.js)\n"+_stack+"}\nfunction paint(now){try{")
cjs=rep(cjs,"function paintFrame(now){\n","function paintFrame(now){\n  if(ncReady)ncBefore();\n")
cjs=rep(cjs,"  if(txReady)txUpdate(c.zoom,!!anim);\n","  if(ncReady)ncPaintAll(c.zoom);\n  if(txReady)txUpdate(c.zoom,!!anim);\n")
# the layer shader: rows from the top in a nested comp's texture (flip)
cjs=rep(cjs,"uniform vec3 pm0, pm1; uniform float zoom;","uniform vec3 pm0, pm1; uniform float zoom, flip;")
cjs=rep(cjs,"gl_Position=vec4(s.x/res.x*2.-1.,1.-s.y/res.y*2.,0.,1.);","gl_Position=vec4(s.x/res.x*2.-1.,(1.-s.y/res.y*2.)*flip,0.,1.);")
cjs=rep(cjs,"'pm0','pm1']);","'pm0','pm1','flip']);")
cjs = append_canvas_script(cjs, 'nestcomp.js')
cjs = append_canvas_script(cjs, 'nestpath.js')
ccss+='\n'+open(os.path.join(HERE,'nestpath.css')).read()
