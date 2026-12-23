# Same action on every selected layer (Magnus 2026-12-23, thread "Make edits apply to all selected layers"): follow.js. Runs after every
# feature that edits layers, right before the check of the commands.
# --- every step and every field
cjs=rep(cjs,"u.msk=mskTake();if(","u.msk=mskTake();u=fwStep(u);if(")
cjs=rep(cjs,"function pushUndo(L,from,to,label){to=autoKey(L,from,to);if(JSON.stringify(from)===JSON.stringify(to))return;stepPush({L,from,to,label})}",
  "function pushUndo(L,from,to,label,one){to=autoKey(L,from,to);if(JSON.stringify(from)===JSON.stringify(to))return;stepPush({L,from,to,label,one})} // one: why it is for this layer only (follow.js)")
cjs=rep(cjs,"function pCommit(label){if(!pend)return;const {L,s}=pend;pend=null;pushUndo(L,s,stateOf(L),label);","function pCommit(label,one){if(!pend)return;const {L,s}=pend;pend=null;pushUndo(L,s,stateOf(L),label,one);")
cjs=rep(cjs,"  let ctl=cs[0].el;\n  if(cs.length>1){ctl=el('div','pair')","  ctxs.forEach(c=>fwField(c,L));\n  let ctl=cs[0].el;\n  if(cs.length>1){ctl=el('div','pair')")
cjs=rep(cjs,"if(!eq(v,raw()))ctx.change(v)}catch","if(!eq(v,raw())||ctx.others&&ctx.others(v))ctx.change(v)}catch")
cjs=rep(cjs,"+d*st).toFixed(4),p.min,p.hardMax))}","+d*st).toFixed(4),p.min,p.hardMax),'add')}")
cjs=rep(cjs,"pushMulti([{L,from,to:{[key]:L[key]}}],(L[key]?'link ':'unlink ')+what);","pushMulti([{L,from,to:{[key]:L[key]}},...fwOthers(L).map(o=>{const from={[key]:!!o[key]};o[key]=L[key];return {L:o,from,to:{[key]:L[key]}}})],(L[key]?'link ':'unlink ')+what);")
for g,fn in [('anchor',"setAnchorKeep(L,L.w/2,L.h/2)"),('position',"{L.px=comp.w/2;L.py=comp.h/2}"),('scale',"{L.sx=L.sy=1}"),('rotation',"{L.rot=0}")]:
    cjs=rep(cjs,"resetAll:()=>pChange('reset "+g+"',()=>"+fn+")","resetAll:()=>fwEach(L,'reset "+g+"',L=>c3Has(L,'"+g+"')&&pChange('reset "+g+"',()=>"+fn+"))")
# --- keyframes
cjs=rep(cjs,"function keyGroup(L,g,on){const name=KLABEL[g];[L,g]=kOwn(L,g);if(!L)return;const from=stateOf(L);if(on)setKey(L,g,T);else delKey(L,g,T);pushUndo(L,from,stateOf(L),(on?'key ':'remove key ')+name);evalAll()}",
  "function keyGroup(L,g,on){keyEach(L,[g],(on?'key ':'remove key ')+KLABEL[g],on?(O,k)=>setKey(O,k,T):(O,k)=>delKey(O,k,T))}\n"
  "// fn(who holds the keys, their group) for these groups on every selected layer: all of them first, then evaluated, as one step\n"
  "function keyEach(L,gs,label,fn){const by=new Map();for(const g of gs)for(const [o,h] of fwKeys(L,g)){const [O,k]=kOwn(o,h);if(!O)continue;if(!by.has(O))by.set(O,stateOf(O));fn(O,k)}\n"
  "  pushMulti([...by].map(([L,from])=>({L,from,to:stateOf(L)})),label);evalAll()}")
cjs=rep(cjs,"function clearKeys(L,g){[L,g]=kOwn(L,g);if(!L||!L.keys)return;const from=stateOf(L);if(g){delete L.keys[g];if(L.keys&&!Object.keys(L.keys).length)L.keys=null}else L.keys=null;\n  stepPush({L,from,to:stateOf(L),label:'clear keyframes'});",
  "function clearKeys(L,g){const drop=(O,k)=>{if(!O.keys)return;if(k)delete O.keys[k];if(!k||!Object.keys(O.keys).length)O.keys=null};\n  if(g)keyEach(L,[g],'clear keyframes',drop);else pushMulti(fwAll(L).map(o=>{const from=stateOf(o);drop(o);return {L:o,from,to:stateOf(o)}}),'clear keyframes');")
# --- an effect as a whole
cjs=rep(cjs,"action:()=>pChange('reset '+n,()=>resetValues(e),true)}","action:()=>fwFx(sel,e,'reset '+n,resetValues,true)}")
cjs=rep(cjs,"if(sel&&it&&!it.disabled&&it.kind!=='command'&&it.kind!=='media')sel.preview=[...sel.effects,instFromItem(it)];","if(sel&&it&&!it.disabled&&it.kind!=='command'&&it.kind!=='media')for(const L of fwAll(sel)){const def=EFFECTS[it.id];if(!c3IsCam(L)&&!(def&&def.needs&&def.needs(L)))L.preview=[...L.effects,instFromItem(it)]}")
cjs=rep(cjs,"disabled:!isModified(e),action","disabled:!fwAll(sel).some(o=>{const x=o===sel?e:fwTwin(sel.effects,e,o);return x&&isModified(x)}),action")
cjs=rep(cjs,"if(sel&&sel.effects.length)pChange('remove all effects',()=>{sel.effects=sel.effects.filter(vcFixed);P.selected=null},true)}","if(sel)fwEach(sel,'remove all effects',()=>{if(sel.effects.length)pChange('remove all effects',()=>{sel.effects=sel.effects.filter(vcFixed);P.selected=null},true)})}")
# --- the value menu: a line is grey only when it would do nothing on any of the layers
cjs=rep(cjs,"disabled:eq(ctx.get(),ctx.base()),action:ctx.reset}","disabled:eq(ctx.get(),ctx.base())&&!(ctx.othersOff&&ctx.othersOff()),action:ctx.reset}")
cjs=rep(cjs,"disabled:!ctx.kg||keyAt(sel,ctx.kg,T),","disabled:!ctx.kg||fwKeys(sel,ctx.kg).every(([o,g])=>keyAt(o,g,T)),")
cjs=rep(cjs,"disabled:!ctx.kg||!keyAt(sel,ctx.kg,T),","disabled:!ctx.kg||!fwKeys(sel,ctx.kg).some(([o,g])=>keyAt(o,g,T)),")
cjs=rep(cjs,"disabled:!ctx.kg||!animated(sel,ctx.kg),","disabled:!ctx.kg||!fwKeys(sel,ctx.kg).some(([o,g])=>animated(o,g)),")
# --- the viewer
cjs=rep(cjs,"others:op==='move'&&!L.giz?[...selSet].filter(o=>o!==L&&!(c3FreeNow()&&!c3On(o))).map(","others:!L.giz?fwOthers(L).filter(o=>!(c3FreeNow()&&!c3On(o))).map(")
cjs=rep(cjs,"if(c3Op(wx,wy,e,n)){showReadout(L);","if(c3Op(wx,wy,e,n)){fwTurn(n);showReadout(L);")
cjs=rep(cjs,"if(L.d3)L.sz=Math.round(tz*fz*1000)/1000;\n  }\n","if(L.d3)L.sz=Math.round(tz*fz*1000)/1000;\n  }\n  fwTurn(n);\n")
cjs=rep(cjs,"],'move '+(others.length+1)+' layers');","],mv.op+' '+(others.length+1)+' layers');")
cjs=rep(cjs," // only G takes the others along","")
cjs=rep(cjs,"function commitSet(L,patch,label){const from=snapT(L);Object.assign(L,patch);","function commitSet(L,patch,label){if(typeof patch==='function'){fwEach(L,label,o=>commitSet(o,patch(o),label));return} /* worked out for each layer */const from=snapT(L);Object.assign(L,patch);")
cjs=rep(cjs,"commitSet(sel,c3Reset(sel,{move:'position',rotate:'rotation',scale:'scale'}[op]));return}","commitSet(sel,L=>c3Reset(L,{move:'position',rotate:'rotation',scale:'scale'}[op]),'reset '+{move:'position',rotate:'rotation',scale:'scale'}[op]);return}")
cjs=rep(cjs,"{if(sel)commitSet(sel,p(sel),label)}","{if(sel)commitSet(sel,p,label)}")
cjs=rep(cjs,"drag={kind:'anchor',L:T,from:snapT(T)};opCancel=()=>{if(drag&&drag.kind==='anchor'){applyState(drag.L,drag.from);","drag={kind:'anchor',L:T,from:snapT(T)};fwOpen(T);opCancel=()=>{if(drag&&drag.kind==='anchor'){applyState(drag.L,drag.from);fwUndo();")
cjs=rep(cjs,"setAnchorKeep(T,Math.round(u),Math.round(v));updateProps();","setAnchorKeep(T,Math.round(u),Math.round(v));fwLive();updateProps();")
cjs=rep(cjs,"      setAnchorKeep(L,Math.round(u),Math.round(v));updateProps();dirty=true}","      setAnchorKeep(L,Math.round(u),Math.round(v));fwLive();updateProps();dirty=true}")
cjs=rep(cjs,"to,label:'move anchor'})}}","to,label:'move anchor'})}fwSes=null}")
cjs = append_canvas_script(cjs, 'follow.js')
