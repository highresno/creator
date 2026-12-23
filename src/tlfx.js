// Effect rows use the same schema as Properties, including exposed node inputs.
function effectRowKeys(effect){
  return fxParams(effect).filter(param=>!param.ngHide&&canKey(param)).map(param=>{
    const key='fx.'+effect.uid+'.'+param.id;
    fxKReg(key,lbl('param.'+param.id));
    return key;
  });
}
function tlFxKeyed(layer){
  return (layer.effects||[]).flatMap(effectRowKeys).filter(key=>layer.keys[key]?.length);
}
// a value that is no number: a colour is its swatch, a curve or a ramp a small picture of it that opens the control
function tlFxControl(L,g){const k=fxKG(g),e=k&&fxKInst(L,g),p=e&&fxParams(e).find(x=>x.id===k.pid);if(!['color','curves','ramp'].includes(p?.type))return null;let from=null;
  const ctx={p,inst:e,label:KLABEL[g],get:()=>fxVal(e,k.pid)??p.default,base:()=>p.default,begin:()=>{if(!from)from=stateOf(L)},set:v=>{e.values[k.pid]=v;dirty=true;panelRefresh()},
    commit:()=>{if(!from)return;const f0=from;from=null;if(JSON.stringify(f0)===JSON.stringify(stateOf(L)))return;if(keyAt(L,g,T))setKey(L,g,T);pushUndo(L,f0,stateOf(L),KLABEL[g]);tlRender(true)},change:v=>{ctx.begin();ctx.set(v);ctx.commit()}};
  ctx.kg=g;ctx.onKey=true;fwField(ctx,L);return tlControl(ctx,L)}
function tlControl(ctx,L=sel){const c=ctx.p.type==='color'?CONTROLS.color(ctx):fxcMini(ctx);
  c.el.addEventListener('pointerdown',ev=>ev.stopPropagation());const up=()=>{c.update();c.el.classList.toggle('idle',ctxIdle(ctx,L))};up();tlLive.push(up);return c.el}
function tlFxVals(layer,key){
  const address=fxKG(key);
  const effect=address&&fxKInst(layer,key);
  const param=effect&&fxParams(effect).find(p=>p.id===address.pid);
  if(!param||param.type==='vpath')return []; // a path has keys, but no field
  const lo=param.min??-1e5,hi=param.hardMax??1e5;
  const get=()=>fxVal(effect,param.id);
  const set=(_,value)=>{effect.values[param.id]=clamp(value,lo,hi)};
  return [[get,set,param]];
}
