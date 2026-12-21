# Expressions (Magnus 2026-12-21, thread "Choose expression language for animation"): exprlang.js (the language) + expr.js
# (values, editor, timeline) + expr.css. Runs last: it wraps functions other patches made.
cjs=rep(cjs,"color:L.color,kj:L.keys?JSON.stringify(L.keys):''});","color:L.color,kj:L.keys?JSON.stringify(L.keys):'',exp:L.exp||null});") # undo: L.exp is never changed in place
# drawing: results on the layers for this frame only
cjs=rep(cjs,"  drvApply();for(const L of layers)if(L.kind==='Solid'","  if(exReady)exMemo.clear();drvApply();if(exReady)exSwapIn();for(const L of layers)if(L.kind==='Solid'")
cjs=rep(cjs,"function paint(now){","function paint(now){try{paintFrame(now)}finally{if(exIn)exSwapOut()}}\nfunction paintFrame(now){")
# handles, hit test, parents: where the layer is SEEN
cjs=rep(cjs,"function localToWorld(L,u,v){const [x,y]=localToParent(L,u,v);","function localToWorld(L,u,v){const [x,y]=localToParent(exReady?exView(L):L,u,v);")
cjs=rep(cjs,"function unrotate(L,wx,wy,t=L){if(lyReady)[wx,wy]=lyFromWorld(L,wx,wy);","function unrotate(L,wx,wy,t=L){if(lyReady)[wx,wy]=lyFromWorld(L,wx,wy);if(exReady&&L.exp){const V=exView(L);t=t===L?V:{px:t.px+V.px-L.px,py:t.py+V.py-L.py,rot:t.rot+V.rot-L.rot}}")
cjs=rep(cjs,"function worldToLocal(L,wx,wy){const [x,y]=unrotate(L,wx,wy);return","function worldToLocal(L,wx,wy){const [x,y]=unrotate(L,wx,wy);if(exReady)L=exView(L);return")
cjs=rep(cjs,"const aw=lyToWorld(L,t.px,t.py);let a=","const V=exReady?exView(L):L,aw=lyToWorld(L,t.px+V.px-L.px,t.py+V.py-L.py);let a=")
cjs=rep(cjs,"return lyMul(lyPM(P,depth+1),lyLocal(P))","return lyMul(lyPM(P,depth+1),lyLocal(exReady?exView(P):P))")
# drivers follow the result; one owner per value
cjs=rep(cjs,"const v=drvGet(L.drv[k]);if(v!==undefined)drvSet(L,k,v)","const v=(exReady?exGet:drvGet)(L.drv[k]);if(v!==undefined)drvSet(L,k,v)")
cjs=rep(cjs,"kj:L.keys?JSON.stringify(L.keys):''});\n// Paste as driver","kj:L.keys?JSON.stringify(L.keys):'',exp:L.exp||null});\n// Paste as driver")
cjs=rep(cjs,"  T0.drv=T0.drv||{};T0.drv[t.k]=","  {const g=exGroupOf(t.k);if(exOf(T0,g))exPut(T0,g,null)}\n  T0.drv=T0.drv||{};T0.drv[t.k]=")
# fields
cjs=rep(cjs,"function panelRefresh(){drvApply();","function panelRefresh(){if(exReady)exMemo.clear();drvApply();")
cjs=rep(cjs,"ctxs.forEach((c,i)=>drvWire(c,sel,cs[i].el));","ctxs.forEach((c,i)=>{drvWire(c,sel,cs[i].el);exWire(c,cs[i].el)});row._ctx=ctxs[0];")
cjs=rep(cjs,"c.update();drvMark(c.el,ctxs[i])","c.update();drvMark(c.el,ctxs[i]);if(exReady)exMark(c.el,ctxs[i])")
cjs=rep(cjs,"    drvWire(ctx,L,c.el);c.el.addEventListener('contextmenu'","    drvWire(ctx,L,c.el);exWire(ctx,c.el);c.el.addEventListener('contextmenu'")
cjs=rep(cjs,"const up=()=>{c.update();drvMark(c.el,ctx)};","const up=()=>{c.update();drvMark(c.el,ctx);if(exReady)exMark(c.el,ctx)};")
cjs=rep(cjs,"st0={x:e.clientX};moved=false;v=ctx.get();","st0={x:e.clientX};moved=false;v=(ctx.raw||ctx.get)();")
cjs=rep(cjs,"const inp=el('input');inp.value=fmtNum(ctx.get(),p);","const raw=ctx.raw||ctx.get,inp=el('input');inp.value=fmtNum(raw(),p); // typing edits the value without the expression")
cjs=rep(cjs,"if(/^[+*/]/.test(s2))s2=ctx.get()+s2;","if(/^[+*/]/.test(s2))s2=raw()+s2;")
cjs=rep(cjs,"if(!eq(v,ctx.get()))ctx.change(v)}catch(e){toast('Type a number","if(!eq(v,raw()))ctx.change(v)}catch(e){toast('Type a number")
cjs=rep(cjs,"      inp.addEventListener('blur',()=>finish(true));\n    };\n    attachDrag(f,ctx,edit);","      inp.addEventListener('input',()=>{if(ctx.addr&&inp.value[0]==='='&&exCan(ctx)){const t=inp.value.slice(1);finish(false);exOpen(ctx,t||undefined)}}); // = starts an expression\n      inp.addEventListener('blur',()=>finish(true));\n    };\n    attachDrag(f,ctx,edit);")
cjs=rep(cjs,"ctx.change(clamp(+(ctx.get()+d*st).toFixed(4),p.min,p.hardMax))","ctx.change(clamp(+((ctx.raw||ctx.get)()+d*st).toFixed(4),p.min,p.hardMax))")
cjs=rep(cjs,"    ...drvMenuItems(ctx),\n","    ...drvMenuItems(ctx),...exMenu(ctx),\n")
cjs=rep(cjs,"function panelBuild(){","function panelBuild(){panelBuildAll();if(exReady)exRows()}\nfunction panelBuildAll(){")
# effects take their expressions along
cjs=rep(cjs,"function fxKeysDrop(L,uid){","function fxKeysDrop(L,uid){exFxDrop(L,uid);")
cjs=rep(cjs,"function fxKeysCopy(L,from,to){","function fxKeysCopy(L,from,to){exFxCopy(L,from,to);")
# timeline: = on the row, the curve, double-click opens values with an expression too
cjs=rep(cjs,"  f.append(sw,label,...tlValFields(L,g),nav);return f}","  f.append(sw,label,...[exReady&&exTlBtn(L,g)].filter(Boolean),...tlValFields(L,g),nav);return f}")
cjs=rep(cjs,"    for(const k of (L.keys&&L.keys[g])||[]){const d=el('i','tl-key'","    {const cu=exReady&&exCurve(L,g);if(cu)sr.append(cu)}\n    for(const k of (L.keys&&L.keys[g])||[]){const d=el('i','tl-key'")
cjs=rep(cjs,"filter(g=>L.keys&&L.keys[g]&&L.keys[g].length);\n// search: terms","filter(g=>L.exp&&L.exp[g]||L.keys&&L.keys[g]&&L.keys[g].length);\n// search: terms")
cjs=rep(cjs,"tlSoloView,tlRowsSig(),","tlSoloView,tlRowsSig(),exReady&&exSig(),")
_k=cjs.rindex('\n}')
cjs=cjs[:_k]+'\n'+open(os.path.join(HERE,'exprlang.js')).read()+open(os.path.join(HERE,'expr.js')).read()+cjs[_k:]
ccss+='\n'+open(os.path.join(HERE,'expr.css')).read()
