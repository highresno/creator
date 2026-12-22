// Effect rows use the same schema as Properties, including exposed node inputs.
function effectRowKeys(effect){
  return fxParams(effect).filter(param=>!param.ngHide&&['number','color','vpath'].includes(param.type)).map(param=>{
    const key='fx.'+effect.uid+'.'+param.id;
    fxKReg(key,lbl('param.'+param.id));
    return key;
  });
}
function tlFxKeyed(layer){
  return (layer.effects||[]).flatMap(effectRowKeys).filter(key=>layer.keys[key]?.length);
}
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
