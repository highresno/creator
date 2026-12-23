// ---------- Effects: colour, blur and light (Magnus 2026-12-22). Each is an effect on a layer AND a node, from ONE entry ----------
// fxAdd(id, {name, category, aliases, params, render, grow}) says what the effect is; its rows, search entry, node, socket and
// keyframes follow from that. Its icon is in gen_cmdicons.js (FX_ICONS).
// Numbers: colours are read as display values, black 0, white 1, and are never cut at 1 (a picture may hold more, see
// nodevalues.js). Light (exposure, blurs, glow) is mixed in linear light. Sizes are in layer pixels: times res = pixels here.
function fxAdd(id,o){const {name,labels,enums,...def}=o;LABELS['effect.'+id]=name;
  for(const [k,v] of Object.entries(labels||{}))LABELS['param.'+k]=v;
  for(const [k,v] of Object.entries(enums||{}))for(const [x,t] of Object.entries(v))LABELS[`enum.${k}.${x}`]=t;
  registerEffect(id,{version:1,kind:'per_pixel',main:null,...def})}
var fxNum=(id,def,min,hardMax,o={})=>fxcNum(id,def,{min,hardMax,...o});
var fxPct=(id,def,min=0,hardMax=100)=>({id,type:'number',unit:'%',default:def,min,hardMax,step:0.1,drag:0.5,snap:5,decimals:0});
var fxPx=(id,def,min=0,hardMax=2000,o={})=>({id,type:'number',unit:'px',default:def,min,hardMax,step:0.1,drag:0.5,snap:10,decimals:1,...o});
var fxDeg=(id,def=0,min=-36000,hardMax=36000,o={})=>({id,type:'number',unit:'°',default:def,min,hardMax,step:0.1,drag:0.5,snap:15,decimals:1,...o});
var fxEnum=(id,options,def=options[0])=>({id,type:'enum',default:def,options}),fxBool=(id,def)=>({id,type:'bool',default:def}),fxColor=(id,def)=>({id,type:'color',default:def});
Object.assign(LABELS,{'category.light':'Light','category.key':'Keying','category.distort':'Distort'});

const FX_IN='uniform sampler2D u_t;'+NG_DISP+'vec4 put(vec3 d,float a){return vec4(toLin(d)*a,a);}\n';
// reads the picture at p the way Edges says: 0 extend, 1 mirror, 2 transparent, 3 repeat, 4 transparent and cut at the layer. Outside the layer it only draws when Transparent
const FX_EDGE=`uniform int u_edge;uniform vec4 u_rect;uniform vec2 u_half;
  vec4 edge(sampler2D t,vec2 p){if(u_edge==2)return p.x<0.||p.y<0.||p.x>1.||p.y>1.?vec4(0):texture(t,p);
    vec2 lo=u_rect.xy,sz=u_rect.zw-u_rect.xy;if(u_edge==1){vec2 q=(p-lo)/sz;q=1.-abs(1.-mod(q,2.));p=lo+q*sz;}if(u_edge==3)p=lo+fract((p-lo)/sz)*sz;
    if(u_edge==4&&(p.x<lo.x||p.y<lo.y||p.x>u_rect.z||p.y>u_rect.w))return vec4(0);
    return texture(t,clamp(p,lo+u_half,u_rect.zw-u_half));}
  bool past(){return u_edge!=2&&(uv.x<u_rect.x||uv.y<u_rect.y||uv.x>u_rect.z||uv.y>u_rect.w);}\n`;
const FX_EDGES={extend:0,mirror:1,transparent:2,repeat:3};
// edges = the name, or all the values of a blur that has Clip to layer
var fxEdgeU=(edges,w,h)=>({u_edge:{i:typeof edges==='object'?fxEdge(edges):FX_EDGES[edges]??2},u_rect:FXR.rect,u_half:[.5/w,.5/h]});
var fxRgb=(hex,a=1)=>[...fxcHex(hex),a];
// the finished picture d through the shared shell (Blend mode + Mix)
function fxShell(inT,d,e,w,h,k){const out=target(k,w,h);pass('shell',out,{u_in:inT.tex,u_b:d.tex,u_amount:(e.values.amount??100)/100,u_blend:{i:BLEND_INDEX[e.values.blend]||0}});return out}
var fxOff=e=>(e.values.amount??100)<=0;
// the one good blur, for an effect that needs one. edges transparent = spreads past the layer
var fxBlur=(t,radius,edges,w,h,k,res)=>gaussianBlur(t,{values:{amount:100,blend:'normal',radius,dimensions:'both',edges,blur_alpha:true,linear_light:true}},w,h,k,res);
var fxHalve=(t,n,w,h)=>{let s=t;for(let i=0;i<n;i++){const a=Math.max(1,Math.ceil(s.w/2)),b=Math.max(1,Math.ceil(s.h/2)),d=target(`d${a}x${b}`,a,b);pass('copy',d,{u_t:s.tex});s=d}return s};

// ---------- colour ----------
FX_FS.fx_huesat=FX_IN+NG_HSV_GL+`uniform vec4 u_v;void main(){vec4 c=disp(texture(u_t,uv));vec3 d=c.rgb;
  if(u_v.x!=0.){float top=max(max(d.r,d.g),max(d.b,1.));vec3 h=rgb2hsv(max(d,0.)/top);h.x=fract(h.x+u_v.x);vec3 r=hsv2rgb(h)*top;d=r;}
  float l=dot(d,vec3(.2126,.7152,.0722)),s=max(d.r,max(d.g,d.b))-min(d.r,min(d.g,d.b));
  d=mix(vec3(l),d,u_v.y*(1.+u_v.z*(1.-clamp(s,0.,1.))));
  d=u_v.w<0.?d*(1.+u_v.w):d+(1.-min(d,1.))*u_v.w;o=put(max(d,min(c.rgb,0.)),c.a);}`;
fxAdd('hue_saturation',{name:'Hue/Saturation',category:'color',main:'hue',aliases:['hue','saturation','vibrance','lightness','hsl','hsv','desaturate','black and white','grade','colour'],
  labels:{hue:'Hue',saturation:'Saturation',vibrance:'Vibrance',lightness:'Lightness'},
  params:[fxDeg('hue',0,-180,180,{snap:15}),fxPct('saturation',100,0,400),fxPct('vibrance',0,-100,100),fxPct('lightness',0,-100,100)],
  render:(t,e,w,h,k)=>{const v=e.values;return fxcRun('fx_huesat',{u_v:[v.hue/360,v.saturation/100,v.vibrance/100,v.lightness/100]},t,e,w,h,k)}});

FX_FS.fx_exposure='uniform sampler2D u_t;uniform vec4 u_v;void main(){vec4 c=texture(u_t,uv);vec3 d=c.a>0.?c.rgb/c.a:vec3(0);d=d*u_v.x+u_v.y;d=sign(d)*pow(abs(d),vec3(u_v.z));o=vec4(d*c.a,c.a);}';
fxAdd('exposure',{name:'Exposure',category:'color',main:'exposure',aliases:['stops','brightness','gain','offset','gamma','light','hdr'],
  labels:{exposure:'Exposure',exp_offset:'Offset',exp_gamma:'Gamma'},
  params:[fxNum('exposure',0,-20,20,{step:.01,drag:.02,snap:.5,decimals:2}),fxNum('exp_offset',0,-1,1),fxNum('exp_gamma',1,.01,10,{step:.01,drag:.01,snap:.1,decimals:2})],
  render:(t,e,w,h,k)=>{const v=e.values;return fxcRun('fx_exposure',{u_v:[2**v.exposure,v.exp_offset,1/Math.max(.01,v.exp_gamma),0]},t,e,w,h,k)}});

FX_FS.fx_bricon=FX_IN+'uniform vec2 u_v;void main(){vec4 c=disp(texture(u_t,uv));o=put((c.rgb-.5)*u_v.y+.5+u_v.x,c.a);}';
fxAdd('brightness_contrast',{name:'Brightness/Contrast',category:'color',main:'brightness',aliases:['brightness','contrast','levels','light','dark'],
  labels:{brightness:'Brightness',contrast:'Contrast'},params:[fxPct('brightness',0,-100,100),fxPct('contrast',0,-100,100)],
  render:(t,e,w,h,k)=>{const c=e.values.contrast/100;return fxcRun('fx_bricon',{u_v:[e.values.brightness/100,c<0?1+c:1/Math.max(.004,1-c)]},t,e,w,h,k)}});

// Lift moves the dark end, Gamma the middle, Gain the bright end (Blender's Color Balance). A colour tints only: grey = no tint
FX_FS.fx_balance=FX_IN+'uniform vec4 u_l;uniform vec4 u_g;uniform vec4 u_h;void main(){vec4 c=disp(texture(u_t,uv));vec3 d=c.rgb;d=(d+u_l.rgb*(1.-d))*u_h.rgb;d=sign(d)*pow(abs(d),1./max(u_g.rgb,vec3(.01)));o=put(d,c.a);}';
fxAdd('color_balance',{name:'Color Balance',category:'color',aliases:['colour balance','lift','gamma','gain','shadows','midtones','highlights','grade','tint','wheels'],
  labels:{lift:'Lift',lift_color:'Lift color',gamma:'Gamma',gamma_color:'Gamma color',gain:'Gain',gain_color:'Gain color'},
  params:[fxNum('lift',0,-1,1),fxColor('lift_color','#808080'),fxNum('gamma',1,.01,4,{step:.01,snap:.1,decimals:2}),fxColor('gamma_color','#808080'),fxNum('gain',1,0,4,{step:.01,snap:.1,decimals:2}),fxColor('gain_color','#808080')], // tokens-ok: content (neutral grey)
  render:(t,e,w,h,k)=>{const v=e.values,tint=c=>{const a=fxcHex(c),l=.2126*a[0]+.7152*a[1]+.0722*a[2];return a.map(x=>x-l)},L=tint(v.lift_color),G=tint(v.gamma_color),H=tint(v.gain_color);
    return fxcRun('fx_balance',{u_l:[...L.map(x=>v.lift+x*.5),0],u_g:[...G.map(x=>v.gamma*(1+x)),0],u_h:[...H.map(x=>v.gain*(1+x)),0]},t,e,w,h,k)}});

FX_FS.fx_white='uniform sampler2D u_t;uniform vec4 u_v;void main(){vec4 c=texture(u_t,uv);o=vec4(c.rgb*u_v.rgb,c.a);}';
fxAdd('white_balance',{name:'White Balance',category:'color',main:'temperature',aliases:['temperature','tint','warm','cold','kelvin','warmer','cooler'],
  labels:{temperature:'Temperature',tint:'Tint'},params:[fxPct('temperature',0,-100,100),fxPct('tint',0,-100,100)],
  render:(t,e,w,h,k)=>{const a=e.values.temperature/100,b=e.values.tint/100,g=[2**(a*.6+b*.2),2**(-b*.4),2**(-a*.9+b*.2)],l=.2126*g[0]+.7152*g[1]+.0722*g[2]; // same brightness
    return fxcRun('fx_white',{u_v:[...g.map(x=>x/l),0]},t,e,w,h,k)}});

FX_FS.fx_invert=FX_IN+'uniform vec2 u_v;uniform vec4 u_rect;void main(){vec4 c=disp(texture(u_t,uv));bool inn=uv.x>=u_rect.x&&uv.y>=u_rect.y&&uv.x<=u_rect.z&&uv.y<=u_rect.w;o=put(u_v.x>.5?1.-c.rgb:c.rgb,u_v.y>.5&&inn?1.-c.a:c.a);}';
fxAdd('invert',{name:'Invert',category:'color',aliases:['negative','inverse','opposite'],labels:{inv_color:'Color',inv_alpha:'Alpha'},params:[fxBool('inv_color',true),fxBool('inv_alpha',false)],
  render:(t,e,w,h,k)=>fxcRun('fx_invert',{u_v:[e.values.inv_color?1:0,e.values.inv_alpha?1:0],u_rect:FXR.rect},t,e,w,h,k)});

FX_FS.fx_poster=FX_IN+'uniform float u_n;void main(){vec4 c=disp(texture(u_t,uv));float n=max(floor(u_n+.5),2.);o=put(min(floor(c.rgb*n),max(vec3(n-1.),floor(c.rgb)*n))/(n-1.),c.a);}';
fxAdd('posterize',{name:'Posterize',category:'color',main:'steps',aliases:['steps','bands','levels','flat','cartoon'],params:[{id:'steps',type:'number',unit:'',default:6,min:2,hardMax:256,step:1,drag:.1,snap:1,decimals:0}],
  render:(t,e,w,h,k)=>fxcRun('fx_poster',{u_n:e.values.steps},t,e,w,h,k)});

// ---------- blur and light ----------
// A blur along a line or an arc is done twice: 48 steps along all of it, then 16 along one of those steps, so 768 steps in all
FX_FS.fx_dirblur=FX_IN+FX_EDGE+'uniform vec2 u_d;uniform int u_n;void main(){if(past()){o=texture(u_t,uv);return;}vec4 a=vec4(0);for(int i=0;i<u_n;i++)a+=edge(u_t,uv+u_d*((float(i)+.5)/float(u_n)-.5));o=a/float(u_n);}';
const FX_EDGE_P=(def='extend')=>fxEnum('edges',['extend','mirror','transparent'],def);
fxAdd('directional_blur',{name:'Directional Blur',category:'blur',kind:'neighborhood',idle:fxClipIdle,main:'length',aliases:['motion blur','blur','direction','speed','smear','streak'],labels:{length:'Length',angle:'Angle'},
  params:[fxPx('length',50,0,2000,{spatial:true}),fxDeg('angle'),FX_EDGE_P(),fxBool('clip',true)],
  grow:v=>fxClipped(v)||!v.amount?[0,0]:[Math.abs(Math.cos(v.angle*Math.PI/180))*v.length/2,Math.abs(Math.sin(v.angle*Math.PI/180))*v.length/2],
  render:(t,e,w,h,k,res)=>{const v=e.values,n=v.length*res;if(fxOff(e)||n<.5)return t;const a=v.angle*Math.PI/180,d=[Math.cos(a)*n/w,Math.sin(a)*n/h],U=fxEdgeU(v,w,h);
    const m=target('fx1',w,h);pass('fx_dirblur',m,{u_t:t.tex,u_d:d,u_n:{i:48},...U});let r=m;
    if(n>48){r=target('fx2',w,h);pass('fx_dirblur',r,{u_t:m.tex,u_d:d.map(x=>x/48),u_n:{i:16},...U})}
    return fxShell(t,r,e,w,h,k)}});

FX_FS.fx_radblur=FX_IN+FX_EDGE+`uniform vec4 u_c;uniform float u_a;uniform int u_spin;uniform int u_n;void main(){if(past()){o=texture(u_t,uv);return;}vec2 q=(uv-u_c.xy)*u_c.zw;vec4 a=vec4(0);
  for(int i=0;i<u_n;i++){float s=((float(i)+.5)/float(u_n)-.5)*u_a;vec2 p;if(u_spin==1){float c=cos(s),n=sin(s);p=vec2(q.x*c-q.y*n,q.x*n+q.y*c);}else p=q*exp(s);a+=edge(u_t,u_c.xy+p/u_c.zw);}o=a/float(u_n);}`;
// it never ran on past the layer before Clip to layer: not said = clipped
var fxRadV=v=>v.clip===undefined?{...v,clip:true}:v;
// how far the layer's corners are smeared, at most twice its size (a centre far away would ask for an endless picture)
function fxRadGrow(v,e,had=[0,0]){const L=FXR.host,s=v.strength/100;if(fxClipped(fxRadV(v))||!v.amount||s<=0||!L)return [0,0];
  const X=L.w/2+had[0],Y=L.h/2+had[1],far=[X,Y],most=2*Math.max(L.w,L.h);
  for(const x of [-X,X])for(const y of [-Y,Y])for(let i=-16;i<=16;i++){const t=i/32,dx=x-v.center_x,dy=y-v.center_y,a=t*s*Math.PI/2,c=Math.cos(a),n=Math.sin(a),k=Math.exp(t*s);
    const p=v.radial_type==='spin'?[dx*c-dy*n,dx*n+dy*c]:[dx*k,dy*k];far[0]=Math.max(far[0],Math.abs(p[0]+v.center_x));far[1]=Math.max(far[1],Math.abs(p[1]+v.center_y))}
  return [Math.min(most,far[0]-X),Math.min(most,far[1]-Y)]}
fxAdd('radial_blur',{name:'Radial Blur',category:'blur',kind:'neighborhood',idle:fxClipIdle,main:'strength',aliases:['zoom blur','spin blur','blur','rotate','rays'],
  labels:{radial_type:'Type',strength:'Strength',center_x:'Center X',center_y:'Center Y'},enums:{radial_type:{zoom:'Zoom',spin:'Spin'}},
  params:[fxEnum('radial_type',['zoom','spin']),fxPct('strength',20),fxPx('center_x',0,-1e5,1e5,{one:true}),fxPx('center_y',0,-1e5,1e5,{one:true}),FX_EDGE_P(),fxBool('clip',true)],
  grow:fxRadGrow,
  render:(t,e,w,h,k,res)=>{const v=fxRadV(e.values),s=v.strength/100;if(fxOff(e)||s<=0)return t;const W=w/res,H=h/res,a=v.radial_type==='spin'?s*Math.PI/2:s,c=[.5+v.center_x/W,.5+v.center_y/H,W,H],U=fxEdgeU(v,w,h),spin={i:v.radial_type==='spin'?1:0};
    const m=target('fx1',w,h),r=target('fx2',w,h);pass('fx_radblur',m,{u_t:t.tex,u_c:c,u_a:a,u_spin:spin,u_n:{i:48},...U});pass('fx_radblur',r,{u_t:m.tex,u_c:c,u_a:a/48,u_spin:spin,u_n:{i:16},...U});
    return fxShell(t,r,e,w,h,k)}});

// out of focus: every point becomes the shape of the opening (round or with blades). Highlights makes bright points count more
FX_FS.fx_lens=FX_IN+FX_EDGE+`uniform vec4 u_v;uniform vec2 u_px;void main(){if(past()){o=texture(u_t,uv);return;}float R=u_v.x,n=u_v.y,tw=0.;int r=int(ceil(R));vec4 a=vec4(0);
  for(int y=-r;y<=r;y++)for(int x=-r;x<=r;x++){vec2 d=vec2(x,y);float l=length(d);if(n>2.5&&l>0.){float s=6.2831853/n,t=mod(atan(d.y,d.x)-u_v.z,s)-s*.5;l*=cos(t)/cos(s*.5);}
    float k=clamp(R+.5-l,0.,1.);if(k<=0.)continue;vec4 c=edge(u_t,uv+d*u_px);k*=1.+u_v.w*smoothstep(.6,1.,lum(c));a+=c*k;tw+=k;}o=a/max(tw,1e-5);}`;
fxAdd('lens_blur',{name:'Lens Blur',category:'blur',kind:'neighborhood',idle:fxClipIdle,main:'radius',aliases:['bokeh','blur','defocus','depth of field','camera','out of focus'],
  labels:{blades:'Blades',lens_rot:'Rotation',highlights:'Highlights'},
  params:[fxPx('radius',20,0,500,{spatial:true}),{...fxNum('blades',0,0,12),step:1,snap:1,drag:.05,decimals:0},fxDeg('lens_rot'),fxNum('highlights',0,0,20,{step:.1,drag:.05,snap:1,decimals:1}),FX_EDGE_P(),fxBool('clip',true)],
  grow:v=>fxClipped(v)||!v.amount?[0,0]:[v.radius+2,v.radius+2],
  render:(t,e,w,h,k,res)=>{const v=e.values,R=v.radius*res;if(fxOff(e)||R<.5)return t;const n=Math.max(0,Math.ceil(Math.log2(R/14))),s=fxHalve(t,n,w,h),f=2**n,d=target('fxl',s.w,s.h);
    pass('fx_lens',d,{u_t:s.tex,u_v:[R/f,v.blades<2.5?0:Math.round(v.blades),v.lens_rot*Math.PI/180,v.highlights],u_px:[1/s.w,1/s.h],...fxEdgeU(v,s.w,s.h)});return fxShell(t,d,e,w,h,k)}});

FX_FS.fx_bright=FX_IN+'uniform vec2 u_v;void main(){vec4 c=texture(u_t,uv);o=c*smoothstep(u_v.x-u_v.y-1e-4,u_v.x+u_v.y+1e-4,lum(c));}';
FX_FS.fx_glow=FX_IN+'uniform sampler2D u_a;uniform sampler2D u_b;uniform sampler2D u_c;uniform vec4 u_v;void main(){vec4 c=texture(u_t,uv),g=(texture(u_a,uv)+texture(u_b,uv)+texture(u_c,uv))/3.;vec3 q=g.rgb*toLin(u_v.rgb)*u_v.w;o=vec4(c.rgb+q,c.a+(1.-c.a)*clamp(max(q.r,max(q.g,q.b)),0.,1.));}';
fxAdd('glow',{name:'Glow',category:'light',kind:'neighborhood',main:'radius',aliases:['bloom','light','shine','neon','halo','glare'],
  labels:{threshold:'Threshold',softness:'Softness',intensity:'Intensity',glow_color:'Color'},
  params:[fxNum('threshold',.7,0,1),fxNum('softness',.1,0,1),fxPx('radius',80,0,2000,{spatial:true}),fxNum('intensity',1,0,20,{step:.01,drag:.02,snap:.5,decimals:2}),fxColor('glow_color','#FFFFFF')], // tokens-ok: content colour
  grow:v=>!v.amount?[0,0]:[v.radius*3.5/3,v.radius*3.5/3],
  render:(t,e,w,h,k,res)=>{const v=e.values;if(fxOff(e)||v.intensity<=0)return t;const b=target('fx1',w,h);pass('fx_bright',b,{u_t:t.tex,u_v:[v.threshold,v.softness]});
    const [A,B,C]=[1,.45,.18].map((f,i)=>fxBlur(b,v.radius*f,'transparent',w,h,'gl'+i,res)),d=target('fx2',w,h);
    pass('fx_glow',d,{u_t:t.tex,u_a:A.tex,u_b:B.tex,u_c:C.tex,u_v:fxRgb(v.glow_color,v.intensity)});return fxShell(t,d,e,w,h,k)}});

FX_FS.fx_sharp=FX_IN+'uniform sampler2D u_b;uniform vec2 u_v;void main(){vec4 c=disp(texture(u_t,uv)),b=disp(texture(u_b,uv));vec3 d=c.rgb-b.rgb;d*=smoothstep(u_v.y*.5,u_v.y*1.5+1e-5,abs(d));o=b.a>0.?put(c.rgb+d*u_v.x,c.a):texture(u_t,uv);}';
fxAdd('sharpen',{name:'Sharpen',category:'blur',kind:'neighborhood',main:'sharp_amount',aliases:['unsharp mask','sharp','detail','clarity','crisp'],labels:{sharp_amount:'Strength',sharp_min:'Threshold'},
  params:[fxPct('sharp_amount',100,0,1000),fxPx('radius',2,0,500,{spatial:true}),fxNum('sharp_min',0,0,1)],
  render:(t,e,w,h,k,res)=>{const v=e.values;if(fxOff(e)||!v.sharp_amount||v.radius*res<.45)return t;const b=fxBlur(t,v.radius,'extend',w,h,'gl0',res),d=target('fx1',w,h);pass('fx_sharp',d,{u_t:t.tex,u_b:b.tex,u_v:[v.sharp_amount/100,v.sharp_min]});return fxShell(t,d,e,w,h,k)}});

// ---------- projects from before Clip to layer (2026-12-23): the same picture as then ----------
// Transparent ran on past a layer, so there it is off. Everywhere else it is on. Keys on Edges give the same keys on Clip;
// a linked or computed Edges says nothing here, and the blur then goes by Edges itself (fxClipped)
var fxHasClip=id=>!!EFFECTS[id]?.params.some(p=>p.id==='clip');
var fxClipWas=(id,edges,adj)=>adj||id==='radial_blur'||edges!=='transparent';
function fxClipOld(L){for(const e of L.effects||[]){if(!e.values||'clip' in e.values||!fxHasClip(e.effect))continue;const at='fx.'+e.uid+'.',was=v=>fxClipWas(e.effect,v,L.kind==='Adjustment'),ks=L.keys?.[at+'edges'];
  if(L.exp?.[at+'edges']||L.drv?.[at+'edges'])continue;e.values.clip=was(e.values.edges);
  if(ks?.some(k=>!was(k.v.v)))L.keys[at+'clip']=ks.map(k=>({...structuredClone(k),v:{...k.v,v:was(k.v.v)}}))}}
function fxClipOldNodes(g){for(const n of g.nodes){if(!n.values||'clip' in n.values||!fxHasClip(n.type)||n.vin?.edges||n.exp?.edges)continue;const was=v=>fxClipWas(n.type,v,false),ks=n.keys?.edges;
  n.values.clip=was(n.values.edges);if(ks?.some(k=>!was(k.v.v)))n.keys.clip=ks.map(k=>({...structuredClone(k),v:{...k.v,v:was(k.v.v)}}))}}
