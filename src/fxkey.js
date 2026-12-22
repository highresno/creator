// ---------- Effects: keying (Magnus 2026-12-22). Entries like in fxlook.js ----------
// Chroma Key measures how much of the screen's colour is in a pixel against how much there is in the key colour (the way
// Keylight thinks), so glass, hair and motion blur become half see-through. The key's strongest channel is the screen.
FX_FS.fx_chroma=FX_IN+`uniform vec4 u_key;uniform vec4 u_v;uniform vec4 u_c;uniform int u_p;
  float rest(vec3 c){float a=c[(u_p+1)%3],b=c[(u_p+2)%3];return mix(min(a,b),max(a,b),u_v.y);}
  void main(){vec4 c=disp(texture(u_t,uv));vec3 d=c.rgb;float full=max(u_key[u_p]-rest(u_key.rgb),.02),s=(d[u_p]-rest(d))/full;
    float a=clamp((1.-clamp(s*u_v.x,0.,1.)-u_c.x)/max(u_c.y-u_c.x,1e-4),0.,1.);
    d[u_p]=mix(d[u_p],min(d[u_p],rest(d)),u_v.z);if(u_c.z>.5){o=vec4(toLin(vec3(a))*c.a,c.a);return;}o=put(d,c.a)*a;}`;
fxAdd('chroma_key',{name:'Chroma Key',category:'key',main:'key_gain',aliases:['green screen','blue screen','keylight','key','keying','greenscreen','remove background'],
  labels:{key_color:'Key color',key_gain:'Gain',key_balance:'Balance',key_black:'Clip black',key_white:'Clip white',despill:'Despill',key_view:'View'},enums:{key_view:{result:'Result',matte:'Matte'}},
  params:[fxColor('key_color','#00B140'),fxPct('key_gain',100,0,400),fxNum('key_balance',.5,0,1),fxNum('key_black',0,0,1),fxNum('key_white',1,0,1),fxPct('despill',100),fxEnum('key_view',['result','matte'])], // tokens-ok: content (screen green)
  render:(t,e,w,h,k)=>{const v=e.values,K=fxcHex(v.key_color),p=K.indexOf(Math.max(...K));
    return fxcRun('fx_chroma',{u_key:[...K,1],u_v:[v.key_gain/100,v.key_balance,v.despill/100,0],u_c:[v.key_black,v.key_white,v.key_view==='matte'?1:0,0],u_p:{i:p}},t,e,w,h,k)}});

FX_FS.fx_luma=FX_IN+'uniform vec4 u_v;void main(){vec4 c=texture(u_t,uv);float a=clamp((lum(c)-u_v.x)/(abs(u_v.y-u_v.x)<1e-4?1e-4:u_v.y-u_v.x),0.,1.);o=c*(u_v.z>.5?1.-a:a);}';
fxAdd('luma_key',{name:'Luma Key',category:'key',main:'luma_low',aliases:['luminance key','key','brightness','black background','white background'],labels:{luma_low:'Low',luma_high:'High',luma_invert:'Invert'},
  params:[fxNum('luma_low',.1,0,1),fxNum('luma_high',.3,0,1),fxBool('luma_invert',false)],
  render:(t,e,w,h,k)=>fxcRun('fx_luma',{u_v:[e.values.luma_low,e.values.luma_high,e.values.luma_invert?1:0,0]},t,e,w,h,k)});

FX_FS.fx_spill=FX_IN+'uniform vec2 u_v;uniform int u_p;void main(){vec4 c=disp(texture(u_t,uv));vec3 d=c.rgb;float a=d[(u_p+1)%3],b=d[(u_p+2)%3],m=mix(min(a,b),max(a,b),u_v.y);d[u_p]=mix(d[u_p],min(d[u_p],m),u_v.x);o=put(d,c.a);}';
fxAdd('spill_suppressor',{name:'Spill Suppressor',category:'key',main:'spill_amount',aliases:['despill','spill','green edge','color spill'],labels:{spill_color:'Spill color',spill_amount:'Strength',key_balance:'Balance'},
  enums:{spill_color:{red:'Red',green:'Green',blue:'Blue'}},params:[fxEnum('spill_color',['red','green','blue'],'green'),fxPct('spill_amount',100),fxNum('key_balance',.5,0,1)],
  render:(t,e,w,h,k)=>fxcRun('fx_spill',{u_v:[e.values.spill_amount/100,e.values.key_balance],u_p:{i:['red','green','blue'].indexOf(e.values.spill_color)}},t,e,w,h,k)});

// the highest (or lowest) alpha along a line, four directions after each other = an eight-sided circle. A grown edge takes the colour it grew from
FX_FS.fx_reach='uniform sampler2D u_t;uniform vec2 u_d;uniform int u_n;uniform int u_min;void main(){vec4 b=texture(u_t,uv);for(int i=-u_n;i<=u_n;i++){vec4 c=texture(u_t,uv+u_d*float(i)/float(max(u_n,1)));if(u_min==1?c.a<b.a:c.a>b.a)b=c;}o=b;}';
FX_FS.fx_matte='uniform sampler2D u_t;uniform sampler2D u_m;void main(){vec4 c=texture(u_t,uv),m=texture(u_m,uv);vec3 a=c.a>1e-4?c.rgb/c.a:vec3(0),b=m.a>1e-4?m.rgb/m.a:a;o=vec4(mix(b,a,clamp(c.a,0.,1.))*m.a,m.a);}';
fxAdd('shrink_grow_matte',{name:'Shrink/Grow Matte',category:'key',kind:'neighborhood',main:'matte_size',aliases:['choke','choker','dilate','erode','matte','expand','edge','feather','alpha'],labels:{matte_size:'Size',matte_feather:'Feather'},
  params:[fxPx('matte_size',-2,-500,500,{drag:.1,snap:1}),fxPx('matte_feather',0,0,500,{drag:.1,snap:1,spatial:true})],
  grow:v=>!v.amount?[0,0]:[0,0].map(()=>Math.max(0,v.matte_size)+v.matte_feather*1.2),
  render:(t,e,w,h,k,res)=>{const v=e.values,R=Math.abs(v.matte_size)*res;if(fxOff(e)||R<.05&&v.matte_feather*res<.45)return t;let m=t;
    if(R>=.05){const a=R/(1+Math.SQRT2),lo={i:v.matte_size<0?1:0},q=Math.SQRT1_2;let i=0;const go=(d,n)=>{const r=target('fx'+(1+i++%2),w,h);pass('fx_reach',r,{u_t:m.tex,u_d:[d[0]/w,d[1]/h],u_n:{i:n},u_min:lo});m=r};
      for(const [x,y] of [[1,0],[0,1],[q,q],[q,-q]]){const near=Math.min(a,12),far=a-near;go([x*near,y*near],Math.ceil(near));if(far>0)go([x*far,y*far],Math.ceil(far/12))}} // near steps of 1 px, then steps as long as that
    if(v.matte_feather*res>=.45)m=fxBlur(m,v.matte_feather,'transparent',w,h,'gl0',res);
    const d=target('gl1',w,h);pass('fx_matte',d,{u_t:t.tex,u_m:m.tex});return fxShell(t,d,e,w,h,k)}});
