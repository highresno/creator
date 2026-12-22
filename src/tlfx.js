// Effect rows use the same schema as Properties, including exposed node inputs.
function effectRowKeys(effect){
  return fxParams(effect).filter(param=>!param.ngHide&&(param.type==='number'||param.type==='color')).map(param=>{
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
  if(!param)return [];
  const lo=param.min??-1e5,hi=param.hardMax??param.softMax??1e5;
  const get=()=>fxVal(effect,param.id);
  const set=(_,value)=>{effect.values[param.id]=clamp(value,lo,hi)};
  return [[param.id,param.unit||'',get,set,lo,hi,param.drag??0.1,param.snap??1,param]];
}
