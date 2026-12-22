// ---------- Pictures from nothing: Gradient, Shape, Checker, Voronoi (Magnus 2026-12-22), and Grain ----------
// fxGen: as an effect it covers the layer (Blend mode + Mix decide how), as a node it has no picture going in, like Noise.
// draw(d, v, u) draws into d; u = the sizes every generator needs (S = buffer size in layer px, L = the layer's size).
function fxGen(id,o){const {draw,...def}=o;
  fxAdd(id,{category:'generate',...def,render:(t,e,w,h,k,res)=>{if(fxOff(e))return t;const d=target('fx1',w,h),L=FXR.host;draw(d,e.values,{u_rect:fxLayer(w,h,res),u_s:[w/res,h/res,L.w,L.h]});return fxShell(t,d,e,w,h,k)}});
  Object.assign(NODE_TYPES[id],{ins:[],gen:true,params:()=>EFFECTS[id].params})}
Object.assign(LABELS,{'category.generate':'Generate','param.gen_x':'Center X','param.gen_y':'Center Y','param.gen_rot':'Rotation','param.gen_a':'Color A','param.gen_b':'Color B'});
// q = layer pixels from the centre, turned by Rotation. aa = how much of the edge at distance x lies in this pixel
const FX_GEN=NG_DISP+`uniform vec4 u_rect;uniform vec4 u_s;uniform vec4 u_c;
  vec2 spot(){vec2 q=(uv-.5)*u_s.xy-u_c.xy;return vec2(q.x*u_c.z+q.y*u_c.w,q.y*u_c.z-q.x*u_c.w);}
  bool out_(){return uv.x<u_rect.x||uv.y<u_rect.y||uv.x>u_rect.z||uv.y>u_rect.w;}
  float aa(float x){return clamp(.5-x/max(fwidth(x),1e-6),0.,1.);}
  vec4 col(vec3 c,float a){return vec4(toLin(c)*a,a);}\n`;
var fxSpot=v=>{const a=(v.gen_rot||0)*Math.PI/180;return [v.gen_x||0,v.gen_y||0,Math.cos(a),Math.sin(a)]};
var fxPlace=()=>[fxPx('gen_x',0,-1e5,1e5),fxPx('gen_y',0,-1e5,1e5),fxDeg('gen_rot')];

FX_FS.fx_gradient=FX_GEN+FXC_LUT.split('vec4 disp(')[0]+`uniform vec2 u_v;uniform int u_k;void main(){if(out_()){o=vec4(0);return;}vec2 q=spot();float t;
  if(u_k==0)t=q.x/u_v.x+.5;else if(u_k==1)t=length(q)/u_v.x*2.;else t=fract(atan(q.y,q.x)/6.28318531);o=col(lut(t).rgb,1.);}`;
fxGen('gradient',{name:'Gradient',main:'grad_size',aliases:['ramp','linear','radial','angular','vignette','fade'],labels:{grad_type:'Type',grad_size:'Size'},enums:{grad_type:{linear:'Linear',radial:'Radial',angular:'Angular'}},
  params:[fxEnum('grad_type',['linear','radial','angular']),{id:'ramp',type:'ramp',default:FXC_RAMP_ID()},fxEnum('ramp_interp',['linear','smooth','constant']),{...fxPct('grad_size',100,.1,1e4)},...fxPlace()],
  draw:(d,v,u)=>{const a=v.gen_rot*Math.PI/180,[,,W,H]=u.u_s,size=v.grad_type==='linear'?Math.abs(Math.cos(a))*W+Math.abs(Math.sin(a))*H:Math.min(W,H),r=v.ramp||{stops:[]}; // 100 % = from edge to edge
    pass('fx_gradient',d,{...u,u_c:fxSpot(v),u_v:[Math.max(size*v.grad_size/100,.01),0],u_k:{i:['linear','radial','angular'].indexOf(v.grad_type)},u_lut:fxcLut('g'+v.ramp_interp+JSON.stringify(r.stops),x=>[...fxcRampAt(r.stops,v.ramp_interp,x),1])})}});

FX_FS.fx_shape=FX_GEN+`uniform vec4 u_v;uniform vec4 u_w;uniform vec4 u_col;uniform int u_k;
  float ngon(vec2 p,float n,float depth){float an=3.14159265/n,bn=mod(atan(p.x,-p.y),2.*an)-an;vec2 a=vec2(cos(an),sin(an)),e=normalize(vec2(a.x*depth,a.y));p=length(p)*vec2(cos(bn),abs(sin(bn)))-a;p+=e*clamp(-dot(p,e),0.,a.y/e.y);return length(p)*sign(p.x);} // depth 0 = polygon, 1 = the inner corners meet in the middle
  void main(){vec2 p=spot(),b=max(u_v.xy*.5,vec2(.01));float r=min(u_v.z,min(b.x,b.y)),x;
    if(u_k==0){vec2 q=abs(p)-b+r;x=length(max(q,0.))+min(max(q.x,q.y),0.)-r;}
    else if(u_k==1){vec2 q=p/b;float l=length(q);x=l*(l-1.)/max(length(q/b),1e-6);if(l<1e-4)x=-min(b.x,b.y);}
    else{float m=min(b.x,b.y),n=max(floor(u_w.x+.5),3.);x=ngon(p/b,n,u_k==2?0.:u_w.y)*m;}
    float a=u_v.w>0.?smoothstep(u_v.w*.5,-u_v.w*.5,x):aa(x);if(out_())a=0.;o=col(u_col.rgb,a);}`;
fxGen('shape',{name:'Shape',main:'shape_w',aliases:['rectangle','ellipse','circle','box','star','polygon','mask','round','square'],labels:{shape_type:'Type',shape_w:'Width',shape_h:'Height',shape_round:'Roundness',shape_feather:'Feather',shape_sides:'Sides',shape_star:'Star depth',shape_color:'Color'},
  enums:{shape_type:{rectangle:'Rectangle',ellipse:'Ellipse',polygon:'Polygon',star:'Star'}},
  params:[fxEnum('shape_type',['rectangle','ellipse','polygon','star']),fxPx('shape_w',500,0,1e5),fxPx('shape_h',500,0,1e5),fxPx('shape_round',0,0,1e5),fxPx('shape_feather',0,0,1e5),{...fxNum('shape_sides',5,3,64),step:1,snap:1,drag:.05,decimals:0},fxNum('shape_star',.5,0,1),fxColor('shape_color','#FFFFFF'),...fxPlace()], // tokens-ok: content colour
  draw:(d,v,u)=>pass('fx_shape',d,{...u,u_c:fxSpot(v),u_v:[v.shape_w,v.shape_h,v.shape_round,v.shape_feather],u_w:[v.shape_sides,v.shape_star,0,0],u_col:fxRgb(v.shape_color),u_k:{i:['rectangle','ellipse','polygon','star'].indexOf(v.shape_type)}})});

FX_FS.fx_checker=FX_GEN+`uniform vec4 u_a;uniform vec4 u_b;uniform vec2 u_v;void main(){if(out_()){o=vec4(0);return;}vec2 p=spot()/u_v,w=max(fwidth(p),1e-6),t=2.*(abs(fract((p-.5*w)*.5)-.5)-abs(fract((p+.5*w)*.5)-.5))/w;float k=clamp(.5-.5*t.x*t.y,0.,1.);o=mix(col(u_a.rgb,1.),col(u_b.rgb,1.),k);}`;
fxGen('checker',{name:'Checker',main:'check_w',aliases:['checkerboard','chess','squares','grid','stripes','lines','pattern'],labels:{check_w:'Width',check_h:'Height'},
  params:[fxPx('check_w',100,1,1e5),fxPx('check_h',100,1,1e5),fxColor('gen_a','#FFFFFF'),fxColor('gen_b','#000000'),...fxPlace()], // tokens-ok: content colours
  draw:(d,v,u)=>pass('fx_checker',d,{...u,u_c:fxSpot(v),u_a:fxRgb(v.gen_a),u_b:fxRgb(v.gen_b),u_v:[v.check_w,v.check_h]})});

FX_FS.fx_voronoi=FX_GEN+`uniform vec4 u_v;uniform int u_k;
  vec3 h3(vec3 p){uvec3 q=uvec3(ivec3(p))*uvec3(1597334673u,3812015801u,2798796415u);uint n=q.x^q.y^q.z;uvec3 r=n*uvec3(1597334673u,3812015801u,2798796415u);r^=r>>15u;return vec3(r&0xffffu)/65535.;}
  void main(){if(out_()){o=vec4(0);return;}vec2 p=spot()/min(u_s.z,u_s.w)*u_v.x;vec2 c=floor(p),f=p-c;float a=9.,b=9.;vec3 id=vec3(0);
    for(int y=-2;y<=2;y++)for(int x=-2;x<=2;x++){vec2 g=vec2(x,y);vec3 h=h3(vec3(c+g,u_v.w));vec2 s=.5+(.5+.5*sin(u_v.z*6.2831853*(.5+h.z)+6.2831853*h.xy)-.5)*u_v.y;float l=length(g+s-f);if(l<a){b=a;a=l;id=h3(vec3(c+g,u_v.w+71.));}else if(l<b)b=l;}
    o=col(u_k==0?vec3(a):u_k==1?id:vec3(clamp((b-a)*4.,0.,1.)),1.);}`;
fxGen('voronoi',{name:'Voronoi',main:'vor_scale',aliases:['cells','worley','cellular','cracks','texture','mosaic'],labels:{vor_out:'Output',vor_scale:'Scale',vor_random:'Randomness',vor_evo:'Evolution',vor_seed:'Seed'},enums:{vor_out:{distance:'Distance',color:'Color',edges:'Edges'}},
  params:[fxEnum('vor_out',['distance','color','edges']),fxNum('vor_scale',8,0,1000,{drag:.03,step:.01,snap:1,decimals:2}),fxNum('vor_random',1,0,1),fxNum('vor_evo',0,-1e5,1e5,{drag:.01}),{...fxNum('vor_seed',0,-1e5,1e5),step:1,snap:1,drag:.1,decimals:0},...fxPlace()],
  draw:(d,v,u)=>pass('fx_voronoi',d,{...u,u_c:fxSpot(v),u_v:[v.vor_scale,v.vor_random,v.vor_evo,v.vor_seed],u_k:{i:['distance','color','edges'].indexOf(v.vor_out)}})});

// film grain on the picture itself. timed: with Animate on it is new on every frame
FX_FS.fx_grain=FX_IN+`uniform vec4 u_v;uniform vec4 u_s;
  vec3 h3(vec3 p){uvec3 q=uvec3(ivec3(p))*uvec3(1597334673u,3812015801u,2798796415u);uint n=q.x^q.y^q.z;uvec3 r=n*uvec3(1597334673u,3812015801u,2798796415u);r^=r>>15u;return vec3(r&0xffffu)/65535.-.5;}
  void main(){vec4 c=disp(texture(u_t,uv));vec2 p=(uv-.5)*u_s.xy/u_v.y+4096.,i=floor(p),f=p-i;f=f*f*(3.-2.*f);
    vec3 n=mix(mix(h3(vec3(i,u_v.z)),h3(vec3(i+vec2(1,0),u_v.z)),f.x),mix(h3(vec3(i+vec2(0,1),u_v.z)),h3(vec3(i+1.,u_v.z)),f.x),f.y);if(u_v.w<.5)n=vec3(n.r);
    float l=clamp(dot(c.rgb,vec3(.2126,.7152,.0722)),0.,1.);o=put(c.rgb+n*u_v.x*mix(1.,4.*l*(1.-l)+.2,u_s.z),c.a);}`;
fxAdd('grain',{name:'Grain',category:'generate',main:'grain_amount',timed:v=>v.grain_anim,aliases:['noise','film grain','static','texture','dust','dither'],labels:{grain_amount:'Strength',grain_size:'Size',grain_color:'Color',grain_mid:'Midtones only',grain_anim:'Animate',grain_seed:'Seed'},
  params:[fxPct('grain_amount',20,0,400),fxPx('grain_size',3,.5,200,{drag:.02,snap:1}),fxBool('grain_color',false),fxPct('grain_mid',50),fxBool('grain_anim',true),{...fxNum('grain_seed',0,-1e5,1e5),step:1,snap:1,drag:.1,decimals:0}],
  render:(t,e,w,h,k,res)=>{const v=e.values;return fxcRun('fx_grain',{u_v:[v.grain_amount/100,v.grain_size,(v.grain_anim?Math.floor(T):0)*7+Math.round(v.grain_seed)*7919,v.grain_color?1:0],u_s:[w/res,h/res,v.grain_mid/100,0]},t,e,w,h,k)}});
