# Text layer (Magnus 2026-12-21, thread "Add animated text layers"): textfont.js (fonts, shaping, lines), textanim.js
# (Text Animator), text.js (layer, picture, Properties, typing). Runs last of all (needs KEYMAP, layers.js, fxcolor.js).
# undo keeps the width the anchor belongs to; keys may hold colours
cjs=rep(cjs,"const snapT=L=>({ax:L.ax,ay:L.ay,","const snapT=L=>({ax:L.ax,ay:L.ay,tw:L.tw,")
cjs=rep(cjs,"for(const p in A.v)o[p]=A.v[p]+(B.v[p]-A.v[p])*t;kWrite","for(const p in A.v)o[p]=typeof A.v[p]==='string'?txaMix(A.v[p],B.v[p],t):A.v[p]+(B.v[p]-A.v[p])*t;kWrite")
cjs=rep(cjs,"const kg=p.type==='number'?'fx.'","const kg=p.type==='number'||p.type==='color'?'fx.'",2)
# the texture of a text layer is premultiplied, at screen size and with a margin (L.txg)
cjs=rep(cjs,"uniform float nearest, outside, grid, ezoom, op, premul;","uniform float nearest, outside, grid, ezoom, op, premul, tpre;")
cjs=rep(cjs,"tscale.x>.999&&grow.x+grow.y==0.)","tscale.x>.999&&grow.x+grow.y==0.&&tpre<.5)")
cjs=rep(cjs,"  t.a*=cov*op;","  if(tpre>.5&&t.a>0.)t.rgb/=t.a;\n  t.a*=cov*op;")
cjs=rep(cjs,"'premul','grow','pm0','pm1']);","'premul','grow','pm0','pm1','tpre']);")
cjs=rep(cjs,"gl.uniform2f(LP.u.grow,fxOn?L.fxGrow[0]:0,fxOn?L.fxGrow[1]:0);","gl.uniform2f(LP.u.grow,fxOn?L.fxGrow[0]:L.txg?L.txg[0]:0,fxOn?L.fxGrow[1]:L.txg?L.txg[1]:0);gl.uniform1f(LP.u.tpre,!fxOn&&L.txPre?1:0);")
cjs=rep(cjs,"gl.uniform1f(LP.u.op,L.op);layerBlend('normal');","gl.uniform1f(LP.u.tpre,0);gl.uniform1f(LP.u.op,L.op);layerBlend('normal');")
cjs=rep(cjs,"decode:'uniform sampler2D u_t;uniform vec4 u_rect;","decode:'uniform sampler2D u_t;uniform vec4 u_rect;uniform float u_tp;")
cjs=rep(cjs,"vec4 c=texture(u_t,p);o=vec4(toLin(c.rgb)*c.a,c.a);}',\n  copy:","vec4 c=texture(u_t,p);if(u_tp>.5&&c.a>0.)c.rgb/=c.a;o=vec4(toLin(c.rgb)*c.a,c.a);}',\n  copy:")
cjs=rep(cjs,"const GW=L.w+2*gx,GH=L.h+2*gy;","const tg=L.txg||[0,0],GW=L.w+2*tg[0]+2*gx,GH=L.h+2*tg[1]+2*gy;")
cjs=rep(cjs,"const res=Math.min(1,Math.pow(2,","const res=Math.min(L.txPre?4:1,Math.pow(2,") # curves have no pixels of their own: effects stay sharp when the text is scaled up
cjs=rep(cjs,"L.fxKey=key;L.fxGrow=[gx,gy];","L.fxKey=key;L.fxGrow=[gx+tg[0],gy+tg[1]];")
cjs=rep(cjs,"pass('decode',cur,{u_t:L.tex,","pass('decode',cur,{u_t:L.tex,u_tp:L.txPre?1:0,")
cjs=rep(cjs,"  for(const L of layers)if(L.kind!=='Adjustment'&&L.kind!=='Empty')runEffects","  if(txReady)txUpdate(c.zoom,!!anim);\n  for(const L of layers)if(L.kind!=='Adjustment'&&L.kind!=='Empty')runEffects")
cjs=rep(cjs,"lyOverlay(c,ox,oy);\n  dirty=false;","lyOverlay(c,ox,oy);if(txReady)txOverlay(c,ox,oy);\n  dirty=false;")
# typing: just the outline (and the grips of a text box); thumbnails show the whole text
cjs=rep(cjs,"col.sel,1.5);\n  if((!mv||mv.op!=='move')&&!adrag){","col.sel,1.5);\n  const typing=txEd&&txEd.L===L;if(typing&&txValues(L).box==='point')return;\n  if((!mv||mv.op!=='move')&&!adrag){")
cjs=rep(cjs,"  const aw=localToWorld(L,L.ax,L.ay),a=scr(aw);","  if(typing)return;\n  const aw=localToWorld(L,L.ax,L.ay),a=scr(aw);")
cjs=rep(cjs,"let w=tw,hh=tw/a;if(hh<th){","let w=tw,hh=tw/a;if(hh<th&&L.kind!=='Text'){")
cjs=rep(cjs,"k=Math.max(128/L.w,128/L.h);","k=Math[L.kind==='Text'?'min':'max'](128/L.w,128/L.h);")
# the two registry entries: no shared Mix/Blend shell, Text is never listed, the animator only fits text layers
cjs=rep(cjs,"const paramsOf=id=>[...EFFECTS[id].params,...SHELL_PARAMS];","const paramsOf=id=>EFFECTS[id].noShell?EFFECTS[id].params:[...EFFECTS[id].params,...SHELL_PARAMS];")
cjs=rep(cjs,"if(!def.ownShell){","if(!def.ownShell&&!def.noShell){")
cjs=rep(cjs,"Object.entries(EFFECTS)){\n","Object.entries(EFFECTS)){if(def.hidden)continue;\n")
cjs=rep(cjs,"why=def.disabled?lbl(def.disabled):noLayer;","why=def.disabled?lbl(def.disabled):noLayer||(def.needs?def.needs(sel):null);")
cjs=rep(cjs,"  fxFocus=true;\n  if(it.kind==='effect'&&it.num==null){","  fxFocus=true;if(EFFECTS[it.id]&&EFFECTS[it.id].added)EFFECTS[it.id].added(inst); // a new Text Animator asks for its first value\n  if(it.kind==='effect'&&it.num==null){")
# the text itself can't be removed, copied or moved
cjs=rep(cjs,"function removeFx(uid){const e=findFx(uid);if(!e)return;","function removeFx(uid){const e=findFx(uid);if(!e||e.effect==='text')return;")
cjs=rep(cjs,"function duplicateFx(uid){const e=findFx(uid);if(!e)return;","function duplicateFx(uid){const e=findFx(uid);if(!e||e.effect==='text')return;")
cjs=rep(cjs,"function effectMenu(e,x,y){\n","function effectMenu(e,x,y){\n  if(e.effect==='text'){openMenu(x,y,[{label:'Edit text',action:()=>txEdit(sel,{all:true})}]);return}\n")
cjs=rep(cjs,"{label:'Move up',disabled:i===0,","{label:'Move up',disabled:i===0||list[i-1].effect==='text',")
cjs=rep(cjs,"()=>{sel.effects=[];P.selected=null}","()=>{sel.effects=sel.effects.filter(e=>e.effect==='text');P.selected=null}")
cjs=rep(cjs,"    ...drvMenuItems(ctx),\n","    ...drvMenuItems(ctx),...txaMenuItems(),\n")
_k=cjs.rindex('\n}')
cjs=cjs[:_k]+'\n'+''.join(open(os.path.join(HERE,f)).read()+'\n' for f in ('textfont.js','textanim.js','text.js'))+cjs[_k:]
ccss+='\n'+open(os.path.join(HERE,'text.css')).read()
