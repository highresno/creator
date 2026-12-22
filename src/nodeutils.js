// ---------- Utility nodes, per-pixel values, and a node shown in the viewer (Magnus 2026-12-22, like Geometry Nodes / the compositor) ----------
// A node type can say: outs [{id,name}] (several outputs), kind(g,n,sock) (what flows out), value(val,sock,e) (a number, on/off
// or colour) and draw(c) (a picture). A picture on any of its numbers makes the node draw a picture, per pixel: c.px(pid) is
// that picture or the plain number. How values turn into each other: nodevalues.js. A value in an image socket fills the picture.
var ngColor=(id,def)=>({id,type:'color',default:def}),ngBool=(id,def)=>({id,type:'bool',default:def});
var NG_CMP=['less_than','less_equal','greater_than','greater_equal','equal','not_equal'];
var NG_CH=[{id:'r',name:'Red'},{id:'g',name:'Green'},{id:'b',name:'Blue'}],NG_HSV=['Hue','Saturation','Value'];
function ngRgbHsv([r,g,b]){const v=Math.max(r,g,b),d=v-Math.min(r,g,b);
  const h=!d?0:v===r?((g-b)/d+6)%6:v===g?(b-r)/d+2:(r-g)/d+4;return [h/6,v?d/v:0,v]}
function ngHsvRgb([h,s,v]){return [5,3,1].map(n=>{const k=(n+h*6)%6;return v-v*s*Math.max(0,Math.min(k,4-k,1))})}
// Map Range on one number, the same steps as the shader (fxcolor.js)
function ngMapRange(v,p){const d=p.from_max-p.from_min;let f=(v-p.from_min)/(Math.abs(d)<1e-5?1e-5:d);const c=x=>Math.min(1,Math.max(0,x));
  if(p.mr_interp==='stepped')f=Math.floor(f*(p.steps+1))/Math.max(p.steps,1);
  else if(p.mr_interp==='smooth'){f=c(f);f=f*f*(3-2*f)}else if(p.mr_interp==='smoother'){f=c(f);f=f*f*f*(f*(f*6-15)+10)}
  const r=p.to_min+f*(p.to_max-p.to_min);return p.clamp?Math.min(Math.max(p.to_min,p.to_max),Math.max(Math.min(p.to_min,p.to_max),r)):r}
FX_FS.ng_solid='uniform vec4 u_c;uniform vec4 u_rect;void main(){o=uv.x<u_rect.x||uv.y<u_rect.y||uv.x>u_rect.z||uv.y>u_rect.w?vec4(0):vec4(toLin(u_c.rgb)*u_c.a,u_c.a);}';
const NG_DISP='vec4 disp(vec4 c){return vec4(c.a>0.?toSrgb(c.rgb/c.a):vec3(0),c.a);} float lum(vec4 c){return dot(disp(c).rgb,vec3(.2126,.7152,.0722));}\n';
// Mix from a picture: the mask is read from the layer's own edge outwards, so a blur's glow outside the layer keeps its mask
FX_FS.ng_mask='uniform sampler2D u_in;uniform sampler2D u_b;uniform sampler2D u_m;uniform vec4 u_rect;'+NG_DISP+
  'void main(){vec2 h=.5/vec2(textureSize(u_m,0));o=mix(texture(u_in,uv),texture(u_b,uv),clamp(lum(texture(u_m,clamp(uv,u_rect.xy+h,u_rect.zw-h))),0.,1.));}';
FX_FS.ng_compare='uniform sampler2D u_a;uniform sampler2D u_b;uniform vec4 u_v;uniform sampler2D u_et;uniform float u_eon;uniform float u_e;uniform int u_op;'+NG_DISP+
  `void main(){vec4 A=texture(u_a,uv),B=texture(u_b,uv);float a=u_v.x>.5?lum(A):u_v.y,b=u_v.z>.5?lum(B):u_v.w,al=u_v.x>.5?A.a:B.a,e=u_eon>.5?lum(texture(u_et,uv)):u_e;
    bool r=u_op==0?a<b:u_op==1?a<=b:u_op==2?a>b:u_op==3?a>=b:u_op==4?abs(a-b)<=e:abs(a-b)>e;o=vec4(vec3(r?1.:0.)*al,al);}`;
const NG_HSV_GL=`vec3 rgb2hsv(vec3 c){float v=max(c.r,max(c.g,c.b)),d=v-min(c.r,min(c.g,c.b)),h=0.;
    if(d>0.)h=v==c.r?mod((c.g-c.b)/d+6.,6.):v==c.g?(c.b-c.r)/d+2.:(c.r-c.g)/d+4.;return vec3(h/6.,v>0.?d/v:0.,v);}
  vec3 hsv2rgb(vec3 c){vec3 k=mod(vec3(5,3,1)+c.x*6.,6.);return c.z-c.z*c.y*max(vec3(0),min(min(k,4.-k),vec3(1)));}\n`;
FX_FS.ng_split='uniform sampler2D u_t;uniform int u_ch;uniform int u_hsv;'+NG_DISP+NG_HSV_GL+
  'void main(){vec4 c=disp(texture(u_t,uv));vec3 v=u_hsv==1?rgb2hsv(c.rgb):c.rgb;if(u_ch==3){o=vec4(toLin(vec3(c.a)),1);return;}o=vec4(toLin(vec3(v[u_ch]))*c.a,c.a);}';
FX_FS.ng_join='uniform sampler2D u_x;uniform sampler2D u_y;uniform sampler2D u_z;uniform vec4 u_c;uniform vec4 u_on;uniform int u_hsv;uniform sampler2D u_w;'+NG_DISP+NG_HSV_GL+
  `void main(){vec4 x=texture(u_x,uv),y=texture(u_y,uv),z=texture(u_z,uv);vec3 c=vec3(u_on.x>.5?lum(x):u_c.x,u_on.y>.5?lum(y):u_c.y,u_on.z>.5?lum(z):u_c.z);
    float a=max(max(x.a*u_on.x,y.a*u_on.y),z.a*u_on.z);if(a==0.&&u_on.x+u_on.y+u_on.z==0.)a=1.;a=u_on.w>.5?clamp(lum(texture(u_w,uv)),0.,1.):a*clamp(u_c.w,0.,1.);if(u_hsv==1)c=hsv2rgb(c);o=vec4(toLin(c)*a,a);}`;
// Perlin noise in three dimensions, layered (fractal), 0..1 around 0.5. The third dimension is Evolution
// px = the variant whose five numbers may come from pictures (u_on), read inside the layer
const NG_NOISE=px=>`uniform vec4 u_rect;uniform vec2 u_size;uniform vec4 u_n;uniform float u_seed;
  vec3 hash(vec3 p){uvec3 q=uvec3(ivec3(p))*uvec3(1597334673u,3812015801u,2798796415u);uint n=(q.x^q.y^q.z);uvec3 r=n*uvec3(1597334673u,3812015801u,2798796415u);r^=r>>15u;return normalize(vec3(r&0xffffu)/32767.5-1.+1e-4);}
  float perlin(vec3 p){vec3 i=floor(p),f=p-i,w=f*f*f*(f*(f*6.-15.)+10.);float r[8];for(int k=0;k<8;k++){vec3 c=vec3(k&1,(k>>1)&1,(k>>2)&1);r[k]=dot(hash(i+c),f-c);}
    return mix(mix(mix(r[0],r[1],w.x),mix(r[2],r[3],w.x),w.y),mix(mix(r[4],r[5],w.x),mix(r[6],r[7],w.x),w.y),w.z);}
  ${px?'uniform sampler2D u_p0;uniform sampler2D u_p1;uniform sampler2D u_p2;uniform sampler2D u_p3;uniform sampler2D u_p4;uniform vec4 u_on;uniform float u_on4;'+NG_DISP:''}
  void main(){vec2 q=(uv-u_rect.xy)/(u_rect.zw-u_rect.xy);if(q.x<0.||q.y<0.||q.x>1.||q.y>1.){o=vec4(0);return;}
    vec4 N=u_n;float S=u_seed;
    ${px?'if(u_on.x>.5)N.x=lum(texture(u_p0,uv));if(u_on.y>.5)N.y=clamp(lum(texture(u_p1,uv)),0.,12.);if(u_on.z>.5)N.z=clamp(lum(texture(u_p2,uv)),0.,1.);if(u_on.w>.5)N.w=lum(texture(u_p3,uv));if(u_on4>.5)S=lum(texture(u_p4,uv));':''}
    vec3 p=vec3((q-.5)*u_size/min(u_size.x,u_size.y)*N.x,N.w)+vec3(S*17.13+100.,S*31.7+100.,S*7.9);
    float s=0.,a=1.,t=0.,f=1.;int n=int(N.y);for(int i=0;i<=n;i++){s+=perlin(p*f)*a;t+=a;a*=N.z;f*=2.;}
    float r=fract(N.y);if(r>0.){s+=perlin(p*f)*a*r;t+=a*r;}
    o=vec4(toLin(vec3(clamp(s/t*1.1+.5,0.,1.))),1);}`;
FX_FS.ng_noise=NG_NOISE(false);FX_FS.ng_noise_px=NG_NOISE(true);
var ngHsvOn=(n,v)=>(v??n.values.cc_mode)==='hsv';
Object.assign(NODE_TYPES,{
  value:{label:'Value',ins:[],out:true,icon:'nodes.add_value',params:()=>[ngMNum('value',0.5)],kind:()=>'value:number',value:v=>v('value'),draw:c=>c.px('value').t},
  color:{label:'Color',ins:[],out:true,icon:'nodes.add_color',params:()=>[ngColor('color_v','#FFFFFF')],kind:()=>'value:color',value:v=>v('color_v')}, // tokens-ok: content colour
  switch:{label:'Switch',ins:['a','b'],inLabel:{a:'Off',b:'On'},out:true,icon:'nodes.add_switch',
    params:()=>[ngBool('sw_on',true),ngMNum('sw_a',0),ngMNum('sw_b',1)],
    kind:(g,n)=>n.inp?.a||n.inp?.b?'image':'value:number',value:v=>v('sw_on')?v('sw_b'):v('sw_a'),
    off:n=>n.inp.a||n.inp.b?['sw_a','sw_b']:[],draw:c=>{const on=c.val('sw_on'),pid=on?'sw_b':'sw_a',t=c.img(on?'b':'a');if(t)return t;
      const x=c.n.vin[pid]||!c.n.inp.a&&!c.n.inp.b?c.px(pid):null;return x?x.t||c.solid('num',ngFillColor(x.v)):c.solid('none',[0,0,0,0])}},
  compare:{label:'Compare',ins:[],out:true,icon:'nodes.add_compare',
    params:n=>[{id:'cmp_op',type:'enum',default:'greater_than',options:NG_CMP},ngMNum('cmp_a',0),ngMNum('cmp_b',0),
      ...(['equal','not_equal'].includes(n?.values?.cmp_op)?[{...ngMNum('cmp_e',0.001),min:0}]:[])],
    kind:()=>'value:bool',
    value:v=>{const a=v('cmp_a'),b=v('cmp_b'),e=v('cmp_e')??0.001;return {less_than:a<b,less_equal:a<=b,greater_than:a>b,greater_equal:a>=b,equal:Math.abs(a-b)<=e,not_equal:Math.abs(a-b)>e}[v('cmp_op')]},
    draw:c=>{const A=c.px('cmp_a'),B=c.px('cmp_b'),op=c.val('cmp_op'),e=c.px('cmp_e',0.001),any=A.t||B.t||e.t;
      return any&&c.keep([op,e.k,A.k,B.k],d=>pass('ng_compare',d,{u_a:(A.t||any).tex,u_b:(B.t||any).tex,u_et:(e.t||any).tex,u_eon:e.t?1:0,u_v:[A.t?1:0,A.v,B.t?1:0,B.v],u_e:e.v,u_op:{i:NG_CMP.indexOf(op)}}))}},
  combine_color:{label:'Combine Color',ins:[],out:true,icon:'nodes.add_combine_color',
    params:n=>[{id:'cc_mode',type:'enum',default:'rgb',options:['rgb','hsv']},...NG_CH.map((c,i)=>({...ngMNum('cc_'+c.id,0),min:0,hardMax:1,free:false,ngName:ngHsvOn(n||{values:{}})?NG_HSV[i]:c.name})),{...ngMNum('cc_a',1),min:0,hardMax:1,free:false}],
    kind:()=>'value:color',off:n=>['cc_r','cc_g','cc_b','cc_a'].some(p=>n.vin[p])?[]:['cc_a'], // a plain colour has no alpha
    value:v=>{const c=['cc_r','cc_g','cc_b'].map(p=>+v(p)||0);return fxcToHex(ngHsvOn(null,v('cc_mode'))?ngHsvRgb(c):c)},
    draw:c=>{const p=['cc_r','cc_g','cc_b','cc_a'].map(k=>c.px(k)),any=p.find(x=>x.t),hsv=ngHsvOn(null,c.val('cc_mode'))?1:0;
      return any&&c.keep([hsv,...p.map(x=>x.k)],d=>pass('ng_join',d,{u_x:(p[0].t||any.t).tex,u_y:(p[1].t||any.t).tex,u_z:(p[2].t||any.t).tex,u_w:(p[3].t||any.t).tex,u_c:p.map(x=>x.v),u_on:p.map(x=>x.t?1:0),u_hsv:{i:hsv}}))}},
  separate_color:{label:'Separate Color',ins:['in'],inLabel:{in:'Image'},out:false,icon:'nodes.add_separate_color',
    outs:n=>[...NG_CH.map((c,i)=>({id:c.id,name:ngHsvOn(n)?NG_HSV[i]:c.name})),{id:'a',name:'Alpha'}],
    params:()=>[{id:'cc_mode',type:'enum',default:'rgb',options:['rgb','hsv']},ngColor('color_v','#FFFFFF')], // tokens-ok: content colour
    kind:(g,n)=>n.inp?.in?'image':'value:number',off:n=>n.inp.in?['color_v']:[],
    value:(v,s)=>{if(s==='a')return 1;const c=fxcHex(v('color_v')),i=NG_CH.findIndex(x=>x.id===s);return (ngHsvOn(null,v('cc_mode'))?ngRgbHsv(c):c)[Math.max(0,i)]},
    draw:c=>{const A=c.img('in'),hsv=ngHsvOn(null,c.val('cc_mode'))?1:0;
      return A&&c.keep([hsv,c.rev(A)],d=>pass('ng_split',d,{u_t:A.tex,u_ch:{i:c.sock==='a'?3:Math.max(0,NG_CH.findIndex(x=>x.id===c.sock))},u_hsv:{i:hsv}}))}},
  scene_time:{label:'Scene Time',ins:[],out:false,icon:'nodes.add_scene_time',outs:()=>[{id:'sec',name:'Seconds'},{id:'frame',name:'Frame'}],
    kind:()=>'value:number',value:(v,s)=>s==='frame'?Math.floor(T):T/comp.fps},
  noise:{label:'Noise',ins:[],out:true,icon:'nodes.add_noise',
    params:()=>[fxcNum('noise_scale',5,{min:0,hardMax:1000,drag:0.03,step:0.01,snap:1,decimals:2}),fxcNum('noise_detail',2,{min:0,hardMax:12,drag:0.02,step:0.01,snap:1,decimals:2}),
      fxcNum('noise_rough',0.5,{min:0,hardMax:1}),{...ngMNum('noise_w',0),drag:0.01},{...ngMNum('noise_seed',0),step:1,snap:1,drag:0.1,decimals:0}],
    kind:()=>'image',draw:c=>{const x=['noise_scale','noise_detail','noise_rough','noise_w','noise_seed'].map(p=>c.px(p)),v=x.map(p=>p.v),any=x.find(p=>p.t),L=FXR.host;
      const pics=any?{...Object.fromEntries(x.map((p,i)=>['u_p'+i,(p.t||any.t).tex])),u_on:x.slice(0,4).map(p=>p.t?1:0),u_on4:x[4].t?1:0}:{};
      return c.keep([...x.map(p=>p.k),FXR.rect,L.w,L.h],d=>pass(any?'ng_noise_px':'ng_noise',d,{...pics,u_rect:FXR.rect,u_size:[L.w,L.h],u_n:v.slice(0,4),u_seed:v[4]}))}},
});
// Map Range also works on a number: nothing in Image = it maps Value
{const T0=NODE_TYPES.map_range,params=T0.params;
  Object.assign(T0,{params:()=>[ngMNum('mr_value',0.5),...params()],inLabel:{in:'Image'},numKey:'mr_value',
    kind:(g,n)=>n.inp?.in?'image':'value:number',off:n=>n.inp.in?['mr_value']:['blend','amount'],
    value:v=>ngMapRange(+v('mr_value')||0,Object.fromEntries(params().map(p=>[p.id,v(p.id)])))})}
NODE_TYPES.math.numKey='math_a';
NODE_TYPES.math.off=n=>n.inp.in?['math_a']:[];
Object.assign(LABELS,{'param.value':'Value','param.mr_value':'Value','param.color_v':'Color','param.sw_on':'Switch','param.sw_a':'Off','param.sw_b':'On',
  'param.cmp_op':'Operation','param.cmp_a':'A','param.cmp_b':'B','param.cmp_e':'Epsilon','param.cc_mode':'Mode','param.cc_r':'Red','param.cc_g':'Green','param.cc_b':'Blue','param.cc_a':'Alpha','enum.cc_mode.rgb':'RGB','enum.cc_mode.hsv':'HSV',
  'param.noise_scale':'Scale','param.noise_detail':'Detail','param.noise_rough':'Roughness','param.noise_w':'Evolution','param.noise_seed':'Seed',
  'enum.cmp_op.less_than':'Less than','enum.cmp_op.less_equal':'Less or equal','enum.cmp_op.greater_than':'Greater than','enum.cmp_op.greater_equal':'Greater or equal','enum.cmp_op.equal':'Equal','enum.cmp_op.not_equal':'Not equal'});
var NG_ALIASES={value:['number','float','constant'],color:['colour','rgb','solid'],switch:['if','choose','on','off','toggle'],compare:['greater','less','equal','threshold','condition'],
  combine_color:['rgb','hsv','channels','join','merge'],separate_color:['rgb','hsv','channels','split','red','green','blue'],scene_time:['time','seconds','frame','animate','clock'],noise:['perlin','texture','random','fractal','clouds']};
for(const [type,aliases] of Object.entries(NG_ALIASES))ngCmd('nodes.add_'+type,'Add '+NODE_TYPES[type].label+' node',[...aliases,'node'],()=>{ngSelPrev=new Set();ngAddNode(type)});
// what a utility node may use while it draws (ngRender)
function ngDrawCtx(o,e,g,n,sock,ev,name,rev,w,h){
  const id=n.id+(sock==='out'?'':'_'+sock),val=pid=>ngVal(e,n,pid,g);
  return {n,sock,val,rev,raw:pid=>n.vin[pid]?ngValOf(e,g,n.vin[pid]):n.values[pid],img:k=>ev(n.inp[k]),
    px:(pid,def=0)=>{const t=ngImgLink(g,n,pid)?ev(n.vin[pid]):null,v=t?0:+(val(pid)??def)||0;return {t,v,k:t?rev(t):v}},
    keep:(key,draw)=>ngKept(name(id),[n.type,key],k=>{const d=target(k,w,h);draw(d);return d}),
    solid:(k2,c)=>ngFill(name(id+'_'+k2),c,w,h)};
}
var ngFill=(name,c,w,h)=>ngKept(name,['solid',c,FXR.rect],k=>{const d=target(k,w,h);pass('ng_solid',d,{u_c:c,u_rect:FXR.rect});return d});
var ngFillColor=v=>typeof v==='string'?[...fxcHex(v),1]:[+v,+v,+v,1];
// ---------- a node shown in the viewer: Ctrl+Shift+click (approved key). A way of looking, not part of the project ----------
var ngShown=null; // {root, path:[group node ids], graph, id, ref}
var ngPathIds=()=>ngPath.map(s=>s.node);
var ngIsShown=(g,n)=>!!ngShown&&ngShown.graph===g.id&&ngShown.id===n.id&&ngShown.path.join()===ngPathIds().join();
function ngShowNode(id){ // again = the node's next output, after the last one = off
  const g=ngTarget()?.g,n=g&&ngNode(g,id);
  if(!n||['out','frame'].includes(n.type))return ngShowEnd();
  const outs=ngOutRefs(g,n),i=ngIsShown(g,n)?outs.indexOf(ngShown.ref)+1:0;
  ngShown=outs[i]?{root:ngRootTarget().g.id,path:ngPathIds(),graph:g.id,id,ref:outs[i]}:null;
  dirty=true;ngDraw(true);
}
function ngShowEnd(){ngShown=null;dirty=true;ngDraw(true)}
ngView.addEventListener('pointerdown',ev=>{
  const node=ev.button===0&&ev.ctrlKey&&ev.shiftKey&&!ngDragging&&ev.target.closest('.ng-node');
  if(!node)return;
  ev.preventDefault();ev.stopImmediatePropagation();
  ngShowNode(node.dataset.id);
},true);
ngCmd('nodes.show','Show node in viewer',['viewer','view','preview','show','look'],()=>ngSel.size===1?ngShowNode([...ngSel][0]):ngShowEnd());
