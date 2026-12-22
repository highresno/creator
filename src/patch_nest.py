# A comp inside a comp + the path row (Magnus 2026-12-22, thread "Show the path of nested comps"): nestcomp.js, nestpath.js.
# Runs after text and expressions: it turns their finished paint loop into drawStack(), used for the screen and for nested comps.
_a=cjs.index("  // pass 2\n  gl.enable(gl.BLEND);");_b=cjs.index("  drawOverlay(c,ox,oy);lyOverlay",_a)
_stack=cjs[_a:_b];cjs=cjs[:_a]+"  drawStack(c,ox,oy);\n"+cjs[_b:]
_stack=rep(_stack,"  // pass 2\n","")
_stack=rep(_stack,"gl.uniform1f(LP.u.nearest,","gl.uniform1f(LP.u.flip,ncFlip);gl.uniform1f(LP.u.nearest,")
_stack=rep(_stack,"S.outside?S.outsideOp/100:0","S.outside&&!ncFB?S.outsideOp/100:0") # a nested comp is cropped at its frame
_stack=rep(_stack,"!fxOn&&L.txPre?1:0","!fxOn&&L.txPre||0")
_stack=rep(_stack,"S.grid?Math","S.grid&&!ncFB?Math")
_stack=rep(_stack,"    gl.drawArrays(gl.TRIANGLE_STRIP,0,4);\n","    ncQuad(L);\n")
cjs=rep(cjs,"function paint(now){try{","// pass 2: the layers of the comp that is in place now, on the screen or in a nested comp's texture (ncFB, nestcomp.js)\nfunction drawStack(c,ox,oy){\n"+_stack+"}\nfunction paint(now){try{")
cjs=rep(cjs,"function paintFrame(now){\n","function paintFrame(now){\n  if(ncReady)ncBefore();\n")
cjs=rep(cjs,"  if(txReady)txUpdate(c.zoom,!!anim);\n","  if(ncReady)ncPaintAll(c.zoom);\n  if(txReady)txUpdate(c.zoom,!!anim);\n")
# the layer shader: rows from the top in a texture (flip), and tpre 2 = premultiplied with one texture pixel per layer pixel
cjs=rep(cjs,"uniform vec3 pm0, pm1; uniform float zoom;","uniform vec3 pm0, pm1; uniform float zoom, flip;")
cjs=rep(cjs,"gl_Position=vec4(s.x/res.x*2.-1.,1.-s.y/res.y*2.,0.,1.);","gl_Position=vec4(s.x/res.x*2.-1.,(1.-s.y/res.y*2.)*flip,0.,1.);")
cjs=rep(cjs,"&&grow.x+grow.y==0.&&tpre<.5)","&&grow.x+grow.y==0.&&(tpre<.5||tpre>1.5))")
cjs=rep(cjs,"'pm0','pm1','tpre']);","'pm0','pm1','tpre','flip']);")
cjs=rep(cjs,"Math.min(L.txPre?4:1,","Math.min(L.txPre&&L.kind!=='Comp'?4:1,")
# adjustment layers inside a nested comp: from and to its texture, which can be see-through, so the result replaces what was there
cjs=rep(cjs,"gl.bindFramebuffer(gl.FRAMEBUFFER,null);gl.activeTexture(gl.TEXTURE0);gl.bindTexture(gl.TEXTURE_2D,lyScr.tex);","gl.bindFramebuffer(gl.FRAMEBUFFER,ncFB);gl.activeTexture(gl.TEXTURE0);gl.bindTexture(gl.TEXTURE_2D,lyScr.tex);")
cjs=rep(cjs,"gl.copyTexImage2D(gl.TEXTURE_2D,0,gl.RGB,","gl.copyTexImage2D(gl.TEXTURE_2D,0,ncFB?gl.RGBA:gl.RGB,")
cjs=rep(cjs,"sx:1,sy:-1,rot:0,effects:L.effects","sx:1,sy:ncFB?1:-1,rot:0,txPre:ncFB?1:0,effects:L.effects")
cjs=rep(cjs,"gl.bindFramebuffer(gl.FRAMEBUFFER,null);gl.viewport(0,0,W,H);gl.useProgram(LP.p);","gl.bindFramebuffer(gl.FRAMEBUFFER,ncFB);gl.viewport(0,0,W,H);gl.useProgram(LP.p);")
cjs=rep(cjs,"gl.scissor(x0,H-y1,x1-x0,y1-y0)","gl.scissor(x0,ncFB?y0:H-y1,x1-x0,y1-y0)")
cjs=rep(cjs,"gl.uniform1f(LP.u.op,L.op);layerBlend('normal');","gl.uniform1f(LP.u.op,ncFB?1:L.op);layerBlend('normal');\n  if(ncFB){gl.uniform1f(LP.u.premul,1);gl.blendColor(0,0,0,L.op);gl.blendFunc(gl.CONSTANT_ALPHA,gl.ONE_MINUS_CONSTANT_ALPHA)}")
cjs=rep(cjs,"gl.uniform2f(LP.u.scl,1,-1);gl.uniform2f(LP.u.rot,1,0);","gl.uniform2f(LP.u.scl,1,P.sy);gl.uniform2f(LP.u.rot,1,0);")
cjs = append_canvas_script(cjs, 'nestcomp.js')
cjs = append_canvas_script(cjs, 'nestpath.js')
ccss+='\n'+open(os.path.join(HERE,'nestpath.css')).read()
