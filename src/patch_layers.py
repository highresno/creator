# New layer types (Adjustment, Empty, Solid), parenting and copy drivers (Magnus 2026-12-21): src/layers.js + layers.css.
# Parenting: the layer shader gets the parent chain's matrix (pm0, pm1); localToWorld / unrotate go through it.
cjs=rep(cjs,"uniform vec2 res, origin, size, pos, scl, pad, anc, grow; uniform float zoom;","uniform vec2 res, origin, size, pos, scl, pad, anc, grow; uniform vec3 pm0, pm1; uniform float zoom;")
cjs=rep(cjs,"  vec2 w=pos+vec2(l.x*rot.x-l.y*rot.y,l.x*rot.y+l.y*rot.x);\n","  vec2 w=pos+vec2(l.x*rot.x-l.y*rot.y,l.x*rot.y+l.y*rot.x);\n  w=vec2(dot(pm0,vec3(w,1.)),dot(pm1,vec3(w,1.))); // the parent chain (identity without a parent)\n")
cjs=rep(cjs,"'premul','grow']);","'premul','grow','pm0','pm1']);")
cjs=rep(cjs,"function localToWorld(L,u,v){\n  const c=Math.cos(L.rot*D2R),s=Math.sin(L.rot*D2R),x=(u-L.ax)*L.sx,y=(v-L.ay)*L.sy;\n  return[L.px+x*c-y*s,L.py+x*s+y*c];\n}",
"function localToParent(L,u,v){\n  const c=Math.cos(L.rot*D2R),s=Math.sin(L.rot*D2R),x=(u-L.ax)*L.sx,y=(v-L.ay)*L.sy;\n  return[L.px+x*c-y*s,L.py+x*s+y*c];\n}\nfunction localToWorld(L,u,v){const [x,y]=localToParent(L,u,v);return lyReady?lyToWorld(L,x,y):[x,y]}")
cjs=rep(cjs,"function unrotate(L,wx,wy,t=L){","function unrotate(L,wx,wy,t=L){if(lyReady)[wx,wy]=lyFromWorld(L,wx,wy);")
cjs=rep(cjs,"function setAnchorKeep(L,u,v){const [wx,wy]=localToWorld(L,u,v);","function setAnchorKeep(L,u,v){const [wx,wy]=localToParent(L,u,v);")
cjs=rep(cjs,"scr([sel.px,sel.py])","scr(localToWorld(sel,sel.ax,sel.ay))",1)
cjs=rep(cjs,"    L.px=Math.round(nx);L.py=Math.round(ny);\n    for(const o of mv.others){o.L.px=o.start.px+(L.px-t.px);o.L.py=o.start.py+(L.py-t.py)} // G moves every selected layer",
"    {const dW=[nx-t.px,ny-t.py],d=lyDelta(L,dW);L.px=Math.round(t.px+d[0]);L.py=Math.round(t.py+d[1]); // a child moves in its parent's space\n    for(const o of mv.others){const e2=lyDelta(o.L,dW);o.L.px=Math.round(o.start.px+e2[0]);o.L.py=Math.round(o.start.py+e2[1])}} // G moves every selected layer")
cjs=rep(cjs,"    let a=(Math.atan2(wy-t.py,wx-t.px)-Math.atan2(mv.wy-t.py,mv.wx-t.px))/D2R;","    const aw=lyToWorld(L,t.px,t.py);let a=(Math.atan2(wy-aw[1],wx-aw[0])-Math.atan2(mv.wy-aw[1],mv.wx-aw[0]))/D2R;")
# draw: drivers first, Solid repaint after undo, Adjustment layers act on what is below, Empty is never drawn
cjs=rep(cjs,"  for(const L of layers)runEffects(L,c.zoom);","  drvApply();for(const L of layers)if(L.kind==='Solid'&&L.solidUp!==L.solid)lySolidPaint(L);\n  for(const L of layers)if(L.kind!=='Adjustment'&&L.kind!=='Empty')runEffects(L,c.zoom);")
cjs=rep(cjs,"    if(!inTime(L))continue; // outside its in..out on the timeline\n","    if(!inTime(L))continue; // outside its in..out on the timeline\n    if(L.kind==='Empty')continue;if(L.kind==='Adjustment'){lyAdjust(L,c,ox,oy);continue}\n    lyUniforms(L);\n")
cjs=rep(cjs,"  drawOverlay(c,ox,oy);\n  dirty=false;","  drawOverlay(c,ox,oy);lyOverlay(c,ox,oy);\n  dirty=false;")
# Properties: fields know their value's address (drivers), driven fields are locked and purple, masters get a dot
cjs=rep(cjs,"function panelRefresh(){live.forEach(f=>f());dirty=true}","function panelRefresh(){drvApply();live.forEach(f=>f());dirty=true}")
cjs=rep(cjs,"  const cs=ctxs.map(c=>CONTROLS[c.p.type](c));\n","  const cs=ctxs.map(c=>CONTROLS[c.p.type](c));\n  ctxs.forEach((c,i)=>drvWire(c,sel,cs[i].el)); // copy drivers (layers.js)\n")
cjs=rep(cjs,"  const update=()=>{cs.forEach(c=>c.update());if(o.kg)","  const update=()=>{cs.forEach((c,i)=>{c.update();drvMark(c.el,ctxs[i])});if(o.kg)")
cjs=rep(cjs,"{label:'Copy value',action:()=>{clip={type:p.type,unit:p.unit,value:ctx.get()};","{label:'Copy value',action:()=>{drvCopy(ctx);clip={type:p.type,unit:p.unit,value:ctx.get()};")
cjs=rep(cjs,"    {label:'Clear keyframes',disabled:!ctx.kg||!(sel&&sel.keys&&sel.keys[ctx.kg]),action:()=>clearKeys(sel,ctx.kg)},\n  ];","    {label:'Clear keyframes',disabled:!ctx.kg||!(sel&&sel.keys&&sel.keys[ctx.kg]),action:()=>clearKeys(sel,ctx.kg)},\n    ...drvMenuItems(ctx),\n  ];")
# Solid: its colour in the Layer block
cjs=rep(cjs,"box.prepend(makeRow(lbl('param.blend'),'',[bm]),makeRow(lbl('param.opacity'),lbl('help.opacity'),[op],{kg:'opacity'}),el('div','rowgap'));",
"box.prepend(makeRow(lbl('param.blend'),'',[bm]),makeRow(lbl('param.opacity'),lbl('help.opacity'),[op],{kg:'opacity'}),...(L.kind==='Solid'?[lySolidRow(L)]:[]),el('div','rowgap'));")
# Properties head: the Parent row under the layer name
cjs=rep(cjs,"[L.kind,`${L.w} × ${L.h}`]])}","[L.kind,`${L.w} × ${L.h}`]]);lyParentRow(L)}")
_k=cjs.rindex('\n}')
cjs=cjs[:_k]+'\n'+open(os.path.join(HERE,'layers.js')).read()+cjs[_k:]
ccss+='\n'+open(os.path.join(HERE,'layers.css')).read()
