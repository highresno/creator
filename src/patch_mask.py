# Masks (Magnus 2026-12-20 and 2026-12-22): mask.js (data, picture), maskui.js (Properties, timeline rows, commands). After vector.
cjs=rep(cjs,"const paramsOf=id=>EFFECTS[id].noShell?EFFECTS[id].params:[...EFFECTS[id].params,...SHELL_PARAMS];","const paramsOf=id=>EFFECTS[id].noShell?EFFECTS[id].params:[...EFFECTS[id].params,...SHELL_PARAMS,...(mskReady?MASK_PARAMS:[])];")
cjs=rep(cjs,"out:true,params:()=>paramsOf(id)}","out:true,params:()=>paramsOf(id).filter(p=>!p.msk)}")
cjs=rep(cjs,"shell.forEach(p=>body.append(paramRow(e,p)))}\n","shell.forEach(p=>body.append(paramRow(e,p)))}\n  if(!def.noShell&&!def.hidden)mskBody(e,body); // where the effect works\n")
# drawing: every effect of a layer goes through mskRender, and its key holds what the mask looks like
cjs=rep(cjs,"const out=RENDERERS[e.effect](cur,e,w,h,alt,w/GW);","const out=mskRender(e,cur,w,h,alt,w/GW);")
cjs=rep(cjs,"e.effect==='effect_nodes'?ngKey(e):fxTimed(e.effect,e.values)?T:0])),sig=","e.effect==='effect_nodes'?ngKey(e):fxTimed(e.effect,e.values)?T:0,mskReady?mskSig(L,e):0])),sig=")
cjs=rep(cjs,"x.effect==='effect_nodes'?ngKey(x):fxTimed(x.effect,x.values)?T:0],k=>RENDERERS[x.effect](from,x,w,h,k,res))","x.effect==='effect_nodes'?ngKey(x):fxTimed(x.effect,x.values)?T:0,mskSig(L,x)],k=>mskRender(x,from,w,h,k,res))")
cjs=rep(cjs,"  try{T=f;evalAnim(L,f);ngKeysEval(f);return fn()}","  for(const M of mskAll())for(const e of M.effects)for(const k in e.values)back.push([e.values,k,e.values[k]]);\n  try{T=f;evalAnim(L,f);ngKeysEval(f);return fn()}")
# undo: a step takes along what happened to the comp's list of masks since the last one
cjs=rep(cjs,"function stepPush(u){if(!u.struct&&!u.trk&&","function stepPush(u){if(mskReady&&!u.msk)u.msk=mskTake();if(!u.msk&&!u.struct&&!u.trk&&")
cjs=rep(cjs,"function stepRun(u,key){if(u.comp)compShow(u.comp);","function stepRun(u,key){if(u.comp)compShow(u.comp);if(u.msk)comp.masks=mskSeen=u.msk[key];")
cjs=rep(cjs,"if(!u.L?.ng&&!u.keepSel)sel=","if(!u.L?.ng&&!u.L?.mask&&!u.keepSel)sel=")
cjs=rep(cjs,"delete comp[k];Object.assign(comp,d.fields);\n  for(const layer of layers)layer.video?.pause();","delete comp[k];Object.assign(comp,d.fields);mskSeen=comp.masks;\n  for(const layer of layers)layer.video?.pause();")
cjs=rep(cjs,"if(!L.ng&&(!selSet.has(L)","if(!L.ng&&!L.mask&&(!selSet.has(L)")
# timeline
cjs=rep(cjs,"const tlKeyTargets=skipIds=>[...layers,","const tlKeyTargets=skipIds=>[...layers,...mskKeyed(),")
cjs=rep(cjs,"st.prepend(ngKeyMark(g));","st.prepend(ngKeyMark(g));{const m=g.startsWith('msk.')&&mskRowMark(g);if(m)st.prepend(m)}")
for f in ('mask.js','maskui.js'): cjs = append_canvas_script(cjs, f)
ccss+='\n'+open(os.path.join(HERE,'mask.css')).read()
