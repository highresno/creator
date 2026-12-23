# 3D layers and cameras (Magnus 2026-12-23, thread "Add camera and 3D layers"): space3d.js. Runs after nested comps and the tools,
# before the check of the commands. A 3D layer goes through c3... where a 2D layer uses its flat matrix.
# --- values and geometry
cjs=rep(cjs,"color:L.color,kj:L.keys?JSON.stringify(L.keys):'',exp:L.exp||null});","color:L.color,kj:L.keys?JSON.stringify(L.keys):'',exp:L.exp||null,d3:L.d3||false,...((L.d3||L.pz!==undefined)&&{pz:L.pz,az:L.az,sz:L.sz,rx:L.rx,ry:L.ry}),...(L.kind==='Camera'&&{focal:L.focal,lookAt:L.lookAt||null,dof:!!L.dof,focus:L.focus,focusOn:L.focusOn||null,dofAmt:L.dofAmt})});")
cjs=rep(cjs,"function localToWorld(L,u,v){","function localToWorld(L,u,v){if(c3On(L))return c3To(L,u,v);")
cjs=rep(cjs,"function unrotate(L,wx,wy,t=L){","function unrotate(L,wx,wy,t=L){if(c3On(L))return c3Unrotate(L,wx,wy,t);")
cjs=rep(cjs,"function worldToLocal(L,wx,wy){","function worldToLocal(L,wx,wy){if(c3On(L))return c3From(L,wx,wy).slice(0,2);")
cjs=rep(cjs,"function setAnchorKeep(L,u,v){","function setAnchorKeep(L,u,v){if(c3On(L))return c3AnchorKeep(L,u,v);")
cjs=rep(cjs,"function aabb(L){const p=cornersOf(L),","function aabb(L){const p=c3On(L)?c3Outline(L):cornersOf(L),")
cjs=rep(cjs,"function inside(L,wx,wy){","function inside(L,wx,wy){if(c3On(L))return !!c3Inside(L,wx,wy);")
cjs=rep(cjs,"outside the comp too, so a layer moved off the comp can be grabbed again\n","outside the comp too, so a layer moved off the comp can be grabbed again\n  if(c3Ready&&c3Some())return c3Hit(wx,wy);\n")
# --- framing: the free 3D view has its own
cjs=rep(cjs,"const frameComp=()=>go(","const frameComp=()=>c3FreeNow()?c3Frame():go(")
cjs=rep(cjs,"function frameAll(){\n","function frameAll(){if(c3FreeNow())return c3Frame();\n")
cjs=rep(cjs,"  if(!list.length)return frameComp();\n","  if(!list.length)return frameComp();if(c3FreeNow())return c3Frame(list);\n")
cjs=rep(cjs,"const toggleRulers=()=>{","const toggleRulers=()=>{if(c3FreeNow()){toast('In the 3D view');return}")
# --- handles
cjs=rep(cjs,"  if(alt){","  if(alt&&!sel.giz&&!c3NoBox(sel)&&!(c3On(sel)&&c3Behind(sel))){") # what has no anchor drawn, or one that is not its own, has none to grab
cjs=rep(cjs,"  if(fit.tiny)return null; // only a frame is drawn\n","  if(fit.tiny&&!c3NoBox(sel)&&!(c3On(sel)&&c3Behind(sel)))return null; // only a frame is drawn\n")
cjs=rep(cjs,"return{op:'anchor',at:[ax,ay]}}\n  const r=","return{op:'anchor',at:[ax,ay]}}\n  {const g=c3GizmoAt(sx,sy,c,ox,oy);if(g!==undefined)return g}\n  const r=")
cjs=rep(cjs,"function hitBox(L){","function hitBox(L){if(L.audioOnly||pdIs(L)||c3NoBox(L)||c3On(L)&&c3Behind(L))return null;") # no box of its own in the picture
cjs=rep(cjs,"scr(localToWorld(sel,sel.ax,sel.ay))","scr(c3Anc(sel))")
cjs=rep(cjs,"  const halo=(path,w,color,hw=2)=>{oc.save();path();oc.lineJoin='round';oc.lineCap='round';oc.lineWidth=(w+hw)*d;oc.strokeStyle=col.halo;oc.stroke();oc.lineWidth=w*d;oc.strokeStyle=color;oc.stroke();oc.restore()};\n","  const halo=gizHalo,cut=c3On(L)&&c3Behind(L); // cut: part of it is behind the view, so its corners are not there to grab\n")
cjs=rep(cjs,"function drawGizmoPro(","function gizHalo(path,w,color,hw=2){const d=dpr;oc.save();path();oc.lineJoin='round';oc.lineCap='round';oc.lineWidth=(w+hw)*d;oc.strokeStyle=col.halo;oc.stroke();oc.lineWidth=w*d;oc.strokeStyle=color;oc.stroke();oc.restore()}\nfunction gizPill(txt,lw){if(!txt)return;const d=dpr;oc.save();oc.font=`500 ${col.textSm*d}px ${col.mono}`;const w=oc.measureText(txt).width+14*d,h=22*d,x=mouse[0]+18*d,y=mouse[1]+18*d;\n  oc.beginPath();oc.roundRect(x,y,w,h,6*d);oc.fillStyle=col.floating;oc.fill();oc.lineWidth=lw;oc.strokeStyle=col.borderCss;oc.stroke();\n  oc.fillStyle=col.text;oc.textBaseline='middle';oc.fillText(txt,x+7*d,y+h/2+.5);oc.restore()}\nfunction drawGizmoPro(")
_a=cjs.index("    oc.save();oc.font=`500 ${col.textSm*d}px ${col.mono}`;const w=oc.measureText(txt)");_b=cjs.index("oc.fillText(txt,x+7*d,y+h/2+.5);oc.restore()}\n",_a)
cjs=cjs[:_a]+"    gizPill(txt,lw)}\n"+cjs[_b+len("oc.fillText(txt,x+7*d,y+h/2+.5);oc.restore()}\n"):]
cjs=rep(cjs,"    const txt=op==='move'?","    const txt=c3Text(L,start)||(op==='move'?")
cjs=rep(cjs,"`${f(L.sx*100,1)} %  ${f(L.sy*100,1)} %`;","`${f(L.sx*100,1)} %  ${f(L.sy*100,1)} %`);")
cjs=rep(cjs,"const g=cornersOf({...L,...start}).map(scr);","const g=(c3On(L)?c3Edge({...L,...start}):cornersOf({...L,...start})).map(scr);")
cjs=rep(cjs,"  halo(poly(cs.map(([x,y])","  halo(poly((cut?c3Edge(L).map(scr):cs).map(([x,y])")
cjs=rep(cjs,"  if((!mv||mv.op!=='move')&&!adrag){","  if((!mv||mv.op!=='move')&&!adrag&&!cut){")
cjs=rep(cjs,"const aw=localToWorld(L,L.ax,L.ay),a=scr(aw);","const aw=c3Anc(L),a=scr(aw);")
cjs=rep(cjs,"a1=a0+(L.rot-t.rot)*Math.PI/180","a1=a0+(c3On(L)?mv.turn||0:L.rot-t.rot)*Math.PI/180")
cjs=rep(cjs,"  if(fit.tiny&&!adrag","  if(fit.tiny&&!cut&&!adrag")
cjs=rep(cjs,"  if(on)for(const [v,colr] of[[dir(ux),col.sel],[dir(uy),col.line]])","  if(c3On(L)){if(!cut)c3DrawArrows(c,ox,oy)}else if(on)for(const [v,colr] of[[dir(ux),col.sel],[dir(uy),col.line]])")
# --- outlines
cjs=rep(cjs,"  oc.strokeStyle=col.edge;box(-1/c.zoom,","  const free=!!c3FreeNow();oc.strokeStyle=col.edge;if(!free)box(-1/c.zoom,")
cjs=rep(cjs,"  const poly=L=>{const p=cornersOf(L).map(scr);oc.beginPath();","  if(free)c3Overlay(scr,lw);\n  const poly=L=>{if(c3NoBox(L))return;const p=(c3On(L)?c3Edge(L):cornersOf(L)).map(scr);oc.beginPath();")
cjs=rep(cjs,"if(L===sel||L===hover||selSet.has(L))continue;const b=aabb(L);","if(free||c3IsCam(L)||L===sel||L===hover||selSet.has(L))continue;const b=aabb(L);")
cjs=rep(cjs,"    drawGizmoPro(c,ox,oy,scr,lw);\n","    if(c3IsCam(sel))c3CamGizmo(c,ox,oy,scr,lw);else if(!c3NoBox(sel))drawGizmoPro(c,ox,oy,scr,lw);\n")
cjs=rep(cjs,"  drawCompGuides(c,ox,oy);\n","  if(free)return;\n  drawCompGuides(c,ox,oy);\n")
cjs=rep(cjs,"  if(!g||spaceDown||g.op==='anchor'){cv.style.cursor='';return}","  if(!g||spaceDown||g.op==='anchor'||g.op==='move'){cv.style.cursor='';return}")
# --- move, rotate, scale
cjs=rep(cjs,"n=typedNum();\n  guides=[];\n","n=typedNum();\n  guides=[];\n  if(c3Op(wx,wy,e,n)){showReadout(L);dirty=true;return}\n")
cjs=rep(cjs,"if(mv.kind==='modal'){const r=Math.hypot(dx,dy)/Math.max(1e-6,Math.hypot(d0x,d0y));fx=fy=r}","if(mv.kind==='modal'){const r=c3On(L)?c3ScaleBy(L,wx,wy):Math.hypot(dx,dy)/Math.max(1e-6,Math.hypot(d0x,d0y));fx=fy=r}")
cjs=rep(cjs,"    if(mv.axis==='x')fy=1;if(mv.axis==='y')fx=1;\n","    const tz=t.sz??1,deep=c3On(L)&&c3Deep(L);let fz=deep&&!mv.axis&&fx===fy?fx:1;if(mv.axis==='z'){fz=n!==null?n/100/(tz||1):fx;fx=fy=1;if(ctrl&&n===null)fz=Math.round(fz*tz*20)/20/(tz||1)}\n    if(mv.axis==='x')fy=1;if(mv.axis==='y')fx=1;\n")
cjs=rep(cjs,"L.sy=Math.round(t.sy*fy*1000)/1000;\n","L.sy=Math.round(t.sy*fy*1000)/1000;if(L.d3)L.sz=Math.round(tz*fz*1000)/1000;\n")
cjs=rep(cjs,"others:op==='move'&&kind==='modal'&&!L.giz?[...selSet].filter(o=>o!==L)","others:op==='move'&&!L.giz?[...selSet].filter(o=>o!==L&&!(c3FreeNow()&&!c3On(o)))")
cjs=rep(cjs,"sel=L;cv.classList.add('moving');updateProps()}","sel=L;c3Begin();cv.classList.add('moving');updateProps()}")
cjs=rep(cjs,"begin(gizSel(),g.op,'drag',wx,wy,g.handle);","begin(gizSel(),g.op,'drag',wx,wy,g.handle);if(g.axis)mv.axis=g.axis;")
cjs=rep(cjs,"if((e.code==='KeyX'||e.code==='KeyY')&&plain&&mv.op!=='rotate'){e.preventDefault();const a=e.code==='KeyX'?'x':'y';","if(['KeyX','KeyY','KeyZ'].includes(e.code)&&plain){e.preventDefault();const a=e.code[3].toLowerCase(),why=c3AxisWhy(a);if(why){if(why.trim())toast(why);return}")
cjs=rep(cjs,"&&['KeyG','KeyR','KeyS'].includes(e.code)){e.preventDefault();\n","&&['KeyG','KeyR','KeyS'].includes(e.code)){e.preventDefault();if(e.code==='KeyS'&&c3IsCam(mv.L))return;\n      for(const o of mv.others)Object.assign(o.L,o.start); // only G takes the others along\n")
cjs=rep(cjs,"if(e.altKey){commitSet(sel,op==='move'?{px:comp.w/2,py:comp.h/2}:op==='rotate'?{rot:0}:{sx:1,sy:1});return}","if(e.altKey){commitSet(sel,c3Reset(sel,{move:'position',rotate:'rotation',scale:'scale'}[op]));return}\n    if(op==='scale'&&c3IsCam(sel)){toast('A camera has no size');return}if(c3FreeNow()&&!c3On(sel)){toast('Not in the 3D view');return}")
for _o in ["{px:comp.w/2,py:comp.h/2}),'reset position'","{rot:0}),'reset rotation'","{sx:1,sy:1}),'reset scale'"]:
    cjs=rep(cjs,"reset(()=>("+_o,"reset(L=>c3Reset(L,'"+_o.split("'reset ")[1][:-1]+"'),'reset "+_o.split("'reset ")[1])
cjs=rep(cjs,"setAnchorKeep(sel,(b[0]+b[2])/2,(b[1]+b[3])/2);stepPush(","c3On(sel)?c3AnchorKeep(sel,(b[0]+b[2])/2,(b[1]+b[3])/2,0):setAnchorKeep(sel,(b[0]+b[2])/2,(b[1]+b[3])/2);stepPush(")
# --- the pointer: Shift + middle drag orbits; Alt + drag has nothing to move on a camera
cjs=rep(cjs,"    if(mid&&e.ctrlKey){drag={kind:'zoom'","    if(mid&&e.shiftKey&&!e.ctrlKey){c3OrbitStart(sx,sy);return}\n    if(mid&&e.ctrlKey){drag={kind:'zoom'")
cjs=rep(cjs,"    else if(drag.kind==='anchor'){const L=drag.L,[wx,wy]=worldAt(sx,sy);","    else if(drag.kind==='orbit')c3Orbit(sx,sy);\n    else if(drag.kind==='anchor'){const L=drag.L,[wx,wy]=worldAt(sx,sy);")
# --- drawing: 3D layers in perspective, sorted by distance (c3Stack)
cjs=rep(cjs,"  for(const L of layers){\n    if(!inTime(L))continue; // outside","  for(const it of c3Ready?c3Stack(c.zoom):layers.map(L=>({L}))){const L=it.L;\n    if(!inTime(L))continue; // outside")
cjs=rep(cjs,"    layerQuad(L.blend);\n","    it.pts?c3Draw(it,c):layerQuad(L.blend);\n")
cjs=rep(cjs,"if(L.kind==='Empty')continue;if(L.kind==='Adjustment')","if(L.kind==='Empty'||c3IsCam(L))continue;if(L.kind==='Adjustment')")
cjs=rep(cjs,"gl.uniform1f(LP.u.outside,S.outside&&!ncFB?S.outsideOp/100:0);\n  gl.uniform1i(","gl.uniform1f(LP.u.sp,0);gl.uniform1f(LP.u.outside,c3FreeNow()?1:S.outside&&!ncFB?S.outsideOp/100:0);\n  gl.uniform1i(")
cjs=rep(cjs,"gl.uniform2f(BG.u.csize,comp.w,comp.h);","gl.uniform2f(BG.u.csize,...(c3FreeNow()?[0,0]:[comp.w,comp.h]));")
cjs=rep(cjs,"uniform float zoom, flip;","uniform float zoom, flip, sp; uniform mat3 hm; // sp 1 = a 3D layer: p is in layer px and hm puts it in the picture, in perspective (space3d.js)\nuniform")
cjs=rep(cjs,"\nuniform uniform vec2 rot;","\nuniform vec2 rot;")
cjs=rep(cjs,"out vec2 vUV; out vec2 vW;\nvoid main(){\n","out vec2 vUV; out vec3 vQ;\nvoid main(){\n  if(sp>.5){vec3 q=hm*vec3(p,1.);vec2 t=origin*q.z+q.xy*zoom;vUV=p;vQ=q;gl_Position=vec4(t.x/res.x*2.-q.z,(q.z-t.y/res.y*2.)*flip,0.,q.z);return;}\n")
cjs=rep(cjs,"vUV=uv;vW=w;","vUV=uv;vQ=vec3(w,1.);")
cjs=rep(cjs,"in vec2 vUV; in vec2 vW;\nout vec4 o;\nvoid main(){\n","in vec2 vUV; in vec3 vQ;\nout vec4 o;\nvoid main(){\n  vec2 vW=vQ.xy/vQ.z;\n")
cjs=rep(cjs,"'pm0','pm1','flip']);","'pm0','pm1','flip','sp','hm']);")
cjs=rep(cjs,"  const list=(L.preview||L.effects).filter(e=>e.enabled&&kmFxOn(L,e)&&RENDERERS[e.effect]);\n","  const list=c3Fx(L,(L.preview||L.effects).filter(e=>e.enabled&&kmFxOn(L,e)&&RENDERERS[e.effect])); // depth of field comes last\n")
cjs=rep(cjs,"  const ez=zoom*Math.max(Math.abs(L.sx),Math.abs(L.sy));\n","  const ez=zoom*(c3On(L)?c3Mag(L):Math.max(Math.abs(L.sx),Math.abs(L.sy)));\n")
cjs=rep(cjs,"  updatePos(c);placeLabel(","  c3Btn();updatePos(c);placeLabel(")
# --- keys and rows
cjs=rep(cjs,"openMenu(x,y,['position','scale','rotation','opacity'].map(g=>({label:KLABEL[g],checked:keyAt(L,g,T),action:()=>keyGroup(L,g,true)})))","openMenu(x,y,['position','scale','rotation','opacity'].filter(g=>c3All(L,g).length).map(g=>({label:KLABEL[g],checked:c3All(L,g).every(x=>keyAt(L,x,T)),action:()=>c3KeyAll(L,g)})))")
cjs=rep(cjs,"run:()=>sel&&keyGroup(sel,g,true)","run:()=>sel&&c3KeyAll(sel,g)")
cjs=rep(cjs,"run:()=>{for(const L of [...selSet])clearKeys(L,g)}","run:()=>AppHistory.group('clear keyframes',()=>{for(const L of [...selSet])for(const x of c3All(L,g))if(animated(L,x))clearKeys(L,x)})")
_a=cjs.index("  const rows=[makeRow(lbl('param.blend')");_b=cjs.index("  if(box)box.append(...rows);",_a);_r=cjs[_a:_b]
for _f,_t in [("const rows=[makeRow(","const R={blend:makeRow("),("makeRow(lbl('param.opacity')","opacity:makeRow(lbl('param.opacity')"),("...(L.kind==='Solid'&&typeof lySolidRow==='function'?[lySolidRow(L)]:[]),","solid:L.kind==='Solid'?lySolidRow(L):null,"),
              ("makeRow(lbl('param.anchor')","anchor:makeRow(lbl('param.anchor')"),("makeRow(lbl('param.position')","position:makeRow(lbl('param.position')"),("makeRow(lbl('param.scale')","scale:makeRow(lbl('param.scale')"),("makeRow(lbl('param.rotation')","rotation:makeRow(lbl('param.rotation')"),("{L.rot=0})})];","{L.rot=0})})},rows=c3Rows(L,R,tc,xf,isOp);")]:
    _r=rep(_r,_f,_t)
cjs=cjs[:_a]+_r+cjs[_b:]
cjs=rep(cjs,"opacity:ref('opacity')};\n","opacity:ref('opacity'),...(L.d3?{zRotation:ref('rotation'),xRotation:ref('rotation_x'),yRotation:ref('rotation_y'),positionZ:ref('position_z')}:{}),...(L.d3&&!c3IsCam(L)?{anchorPointZ:ref('anchor_z'),scaleZ:ref('scale_z')}:{}),...(c3IsCam(L)?{focalLength:ref('focal'),focusDistance:ref('focus'),blurAmount:ref('dof_amount')}:{})};\n")
cjs=rep(cjs,"[L.kind,`${L.w} × ${L.h}`]])","[L.kind,c3IsCam(L)||L.kind==='Empty'?'':`${L.w} × ${L.h}`]])") # no picture, no size
cjs = append_canvas_script(cjs, 'space3d.js')
