// ---------- Effects: shape and distortion (Magnus 2026-12-22). Entries like in fxlook.js ----------
// where the layer itself lies in the buffer, also after a Transform node (then FXR.rect is the whole buffer)
var fxLayer=(w,h,res)=>{const L=FXR.host,x=L.w*res/w/2,y=L.h*res/h/2;return [.5-x,.5-y,.5+x,.5+y]};
const FX_WARP=FX_IN+FX_EDGE;
var fxEdges=(def='transparent')=>fxEnum('edges',['extend','mirror','transparent'],def);

// Displace: moves every pixel. By noise on a layer, or by the picture in Map in a graph: red moves sideways, green up and down, 0.5 = not moved
FX_FS.fx_displace=FX_WARP+NG_NOISE(false).replace(/uniform vec4 u_rect;/,'').split('void main()')[0]+`uniform sampler2D u_map;uniform int u_on;uniform vec4 u_v;uniform vec4 u_s;
  float fbm(vec3 p){return perlin(p)+.5*perlin(p*2.)+.25*perlin(p*4.);}
  void main(){vec2 m;if(u_on==1){vec4 c=disp(texture(u_map,clamp(uv,u_rect.xy+u_half,u_rect.zw-u_half)));m=c.rg*c.a+.5*(1.-c.a);}
    else{vec2 q=(uv-.5)*u_s.xy/max(u_v.z,1.);m=vec2(fbm(vec3(q+100.,u_v.w)),fbm(vec3(q+250.,u_v.w+37.)))*.6+.5;}
    o=edge(u_t,uv-(m-.5)*2.*u_v.xy/u_s.xy);}`;
fxAdd('displace',{name:'Displace',category:'distort',kind:'neighborhood',main:'disp_x',aliases:['displacement','turbulent displace','warp','wave','distort','heat','water','ripple'],
  labels:{disp_x:'Strength X',disp_y:'Strength Y',disp_size:'Noise size',disp_evo:'Evolution',disp_map:'Map'},
  params:[fxPx('disp_x',40,-2000,2000),fxPx('disp_y',40,-2000,2000),fxPx('disp_size',300,1,10000),fxNum('disp_evo',0,-1e5,1e5,{drag:.01}),fxEdges()],
  grow:v=>v.edges!=='transparent'||!v.amount?[0,0]:[Math.abs(v.disp_x),Math.abs(v.disp_y)],
  render:Object.assign((t,e,w,h,k,res)=>{const v=e.values,m=e.pics?.disp_map;if(fxOff(e)||!v.disp_x&&!v.disp_y)return t;const d=target('fx1',w,h);
    pass('fx_displace',d,{u_t:t.tex,u_map:(m||t).tex,u_on:{i:m?1:0},u_v:[v.disp_x,v.disp_y,v.disp_size,v.disp_evo],u_s:[w/res,h/res,0,0],...fxEdgeU(v.edges,w,h)});return fxShell(t,d,e,w,h,k)},{pics:['disp_map']})});
{const T0=NODE_TYPES.displace,p0=T0.params;T0.params=()=>[{...ngMNum('disp_map',.5),min:0,hardMax:1,free:false},...p0()];T0.off=n=>n.vin.disp_map?['disp_size','disp_evo']:['disp_map']}

// Corner Pin: how far each corner is moved, in layer pixels. The picture follows in perspective
const FX_CORNERS=[['tl','Top left'],['tr','Top right'],['bl','Bottom left'],['br','Bottom right']];
FX_FS.fx_pin='uniform sampler2D u_t;uniform vec4 u_a;uniform vec4 u_b;uniform vec4 u_c;uniform vec4 u_rect;uniform vec2 u_soft;void main(){vec2 p=(uv-u_rect.xy)/(u_rect.zw-u_rect.xy);vec3 q=vec3(dot(u_a.xyz,vec3(p,1)),dot(u_b.xyz,vec3(p,1)),dot(u_c.xyz,vec3(p,1)));if(q.z<=1e-6){o=vec4(0);return;}vec2 s=q.xy/q.z,m=u_rect.xy+s*(u_rect.zw-u_rect.xy);vec2 f=max(fwidth(m),vec2(1e-6)),e=clamp(min(m,1.-m)/f+.5,0.,1.),g=clamp(min(s,1.-s)/max(fwidth(s),vec2(1e-6))+.5,0.,1.);o=texture(u_t,m)*(u_soft.x>.5?g.x*g.y:e.x*e.y);}';
// the 3x3 that takes the unit square to the four points [tl, tr, br, bl], and the inverse of a 3x3 (rows)
function fxQuad([a,b,c,d]){const X=a[0]-b[0]+c[0]-d[0],Y=a[1]-b[1]+c[1]-d[1],x1=b[0]-c[0],x2=d[0]-c[0],y1=b[1]-c[1],y2=d[1]-c[1],D=x1*y2-x2*y1||1e-9,g=(X*y2-x2*Y)/D,h=(x1*Y-X*y1)/D;
  return [b[0]-a[0]+g*b[0],d[0]-a[0]+h*d[0],a[0],b[1]-a[1]+g*b[1],d[1]-a[1]+h*d[1],a[1],g,h,1]}
function fxInv3([a,b,c,d,e,f,g,h,i]){const A=e*i-f*h,B=f*g-d*i,C=d*h-e*g,D=a*A+b*B+c*C||1e-9;return [A,c*h-b*i,b*f-c*e,B,a*i-c*g,c*d-a*f,C,b*g-a*h,a*e-b*d].map(x=>x/D)}
fxAdd('corner_pin',{name:'Corner Pin',category:'distort',kind:'neighborhood',aliases:['perspective','pin','corners','screen replacement','skew','distort'],
  labels:Object.fromEntries(FX_CORNERS.flatMap(([c,n])=>[['pin_'+c+'_x',n+' X'],['pin_'+c+'_y',n+' Y']])),
  params:FX_CORNERS.flatMap(([c])=>['x','y'].map(a=>fxPx(`pin_${c}_${a}`,0,-1e5,1e5,{one:true}))),
  grow:v=>!v.amount?[0,0]:['x','y'].map((a,i)=>Math.max(0,...FX_CORNERS.map(([c])=>(c[i?0:1]===(i?'t':'l')?-1:1)*v[`pin_${c}_${a}`]))),
  render:(t,e,w,h,k,res)=>{const v=e.values,L=FXR.host;if(fxOff(e)||FX_CORNERS.every(([c])=>!v[`pin_${c}_x`]&&!v[`pin_${c}_y`]))return t;
    const at={tl:[0,0],tr:[1,0],br:[1,1],bl:[0,1]},M=fxInv3(fxQuad(['tl','tr','br','bl'].map(c=>[at[c][0]+v[`pin_${c}_x`]/L.w,at[c][1]+v[`pin_${c}_y`]/L.h]))),d=target('fx1',w,h);
    const s=M[8]<0?-1:1;pass('fx_pin',d,{u_t:t.tex,u_a:[...M.slice(0,3).map(x=>x*s),0],u_b:[...M.slice(3,6).map(x=>x*s),0],u_c:[...M.slice(6).map(x=>x*s),0],u_rect:fxLayer(w,h,res),u_soft:[FXR.rect[0]>0||FXR.rect[1]>0||L.w*res>w-1?1:0,0]});return fxShell(t,d,e,w,h,k)}});

FX_FS.fx_lensd=FX_WARP+`uniform vec4 u_v;uniform vec4 u_s;vec2 at(vec2 q,float k){float r=dot(q,q);return k<0.?q/(1.-k*r):q*(1.+k*r)/(1.+k*u_v.w);}
  void main(){vec2 q=(uv-.5)*u_s.xy/u_s.z;if(u_v.y==0.){o=edge(u_t,.5+at(q,u_v.x)*u_s.z/u_s.xy);return;}
    vec4 s=vec4(0);vec3 tw=vec3(0);for(int i=0;i<16;i++){float t=(float(i)+.5)/16.;vec3 w=max(vec3(0),1.-abs(t-vec3(0.,.5,1.))*2.);vec4 c=edge(u_t,.5+at(q,u_v.x+u_v.y*(t-.5)*.4)*u_s.z/u_s.xy);s+=vec4(c.rgb*w,c.a);tw+=w;}o=vec4(s.rgb/tw,s.a/16.);}`;
fxAdd('lens_distortion',{name:'Lens Distortion',category:'distort',kind:'neighborhood',main:'lens_bend',aliases:['barrel','pincushion','fisheye','chromatic aberration','dispersion','rgb split','bulge'],
  labels:{lens_bend:'Distort',lens_disp:'Dispersion',lens_fit:'Fill frame'},params:[fxPct('lens_bend',30,-100,100),fxPct('lens_disp',0),fxBool('lens_fit',false),fxEdges()],
  render:(t,e,w,h,k,res)=>{const v=e.values,b=v.lens_bend/100;if(fxOff(e)||!b&&!v.lens_disp)return t;const L=FXR.host,W=w/res,H=h/res,D=Math.hypot(L.w,L.h)/2,x=(L.w/2/D)**2,y=(L.h/2/D)**2,d=target('fx1',w,h);
    pass('fx_lensd',d,{u_t:t.tex,u_v:[b*.8,v.lens_disp/100,0,v.lens_fit?Math.min(x,y):0],u_s:[W,H,D,0],...fxEdgeU(v.edges,w,h)});return fxShell(t,d,e,w,h,k)}});

FX_FS.fx_tile='uniform sampler2D u_t;uniform vec4 u_rect;uniform vec4 u_v;uniform int u_m;uniform vec2 u_half;void main(){vec2 sz=u_rect.zw-u_rect.xy;if(uv.x<u_rect.x||uv.y<u_rect.y||uv.x>u_rect.z||uv.y>u_rect.w){o=vec4(0);return;}vec4 a=vec4(0);vec2 px=fwidth(uv);for(int i=0;i<16;i++){vec2 s=(vec2(i%4,i/4)+.5)/4.-.5,q=(uv+s*px-.5*(u_rect.xy+u_rect.zw))/sz*u_v.xy+.5-u_v.zw;if(u_m==1)q=1.-abs(1.-mod(q,2.));else q=fract(q);a+=texture(u_t,clamp(u_rect.xy+q*sz,u_rect.xy+u_half,u_rect.zw-u_half));}o=a/16.;}';
fxAdd('mirror_tile',{name:'Mirror/Tile',category:'distort',kind:'neighborhood',main:'tile_x',aliases:['tile','motion tile','repeat','mirror','kaleidoscope','flip','pattern'],labels:{tile_x:'Tiles X',tile_y:'Tiles Y',tile_ox:'Offset X',tile_oy:'Offset Y',tile_mirror:'Mirror'},
  params:[fxNum('tile_x',2,.01,100,{step:.01,drag:.02,snap:1,decimals:2,one:true}),fxNum('tile_y',2,.01,100,{step:.01,drag:.02,snap:1,decimals:2,one:true}),{...fxPct('tile_ox',0,-1e4,1e4),one:true},{...fxPct('tile_oy',0,-1e4,1e4),one:true},fxBool('tile_mirror',true)],
  render:(t,e,w,h,k,res)=>{const v=e.values;if(fxOff(e))return t;const d=target('fx1',w,h);pass('fx_tile',d,{u_t:t.tex,u_rect:fxLayer(w,h,res),u_v:[v.tile_x,v.tile_y,v.tile_ox/100,v.tile_oy/100],u_m:{i:v.tile_mirror?1:0},u_half:[.5/w,.5/h]});return fxShell(t,d,e,w,h,k)}});

FX_FS.fx_pixel='uniform sampler2D u_t;uniform vec4 u_s;uniform vec4 u_rect;void main(){vec2 c=u_s.zw/u_s.xy,q=.5+(floor((uv-.5)/c)+.5)*c;vec4 a=vec4(0);for(int i=0;i<64;i++)a+=texture(u_t,q+((vec2(i%8,i/8)+.5)/8.-.5)*c);o=a/64.;}';
fxAdd('pixelate',{name:'Pixelate',category:'distort',kind:'neighborhood',main:'pixel_size',aliases:['mosaic','pixels','censor','blocks','8 bit','retro'],labels:{pixel_size:'Size'},params:[fxPx('pixel_size',40,1,2000)],
  render:(t,e,w,h,k,res)=>{const v=e.values;if(fxOff(e)||v.pixel_size*res<=1)return t;const n=Math.max(0,Math.floor(Math.log2(v.pixel_size*res/8))),s=fxHalve(t,n,w,h),d=target('fx1',w,h);pass('fx_pixel',d,{u_t:s.tex,u_s:[w/res,h/res,v.pixel_size,v.pixel_size]});return fxShell(t,d,e,w,h,k)}});

FX_FS.fx_crop='uniform sampler2D u_t;uniform vec4 u_c;uniform vec4 u_s;void main(){vec2 p=uv*u_s.xy;vec4 d=vec4(p-u_c.xy,u_c.zw-p),a=u_s.z>0.?smoothstep(-u_s.z*.5,u_s.z*.5,d):clamp(d*u_s.w+.5,0.,1.);o=texture(u_t,uv)*a.x*a.y*a.z*a.w;}';
fxAdd('crop',{name:'Crop',category:'distort',main:'crop_l',aliases:['cut','trim','edges','letterbox','rectangle'],labels:{crop_l:'Left',crop_t:'Top',crop_r:'Right',crop_b:'Bottom',crop_feather:'Feather'},
  params:[...['l','t','r','b'].map(x=>fxPx('crop_'+x,0,0,1e5,{one:true})),fxPx('crop_feather',0,0,2000)],
  render:(t,e,w,h,k,res)=>{const v=e.values,s=[v.crop_l,v.crop_t,v.crop_r,v.crop_b];if(fxOff(e)||!v.crop_feather&&s.every(x=>!x))return t;const W=w/res,H=h/res,r=fxLayer(w,h,res),far=1e5,at=(x,edge,side)=>x||v.crop_feather?edge+side*x:edge-side*far; // a side at 0 cuts nothing
    return fxcRun('fx_crop',{u_c:[at(s[0],r[0]*W,1),at(s[1],r[1]*H,1),at(s[2],r[2]*W,-1),at(s[3],r[3]*H,-1)],u_s:[W,H,v.crop_feather,res]},t,e,w,h,k)}});
