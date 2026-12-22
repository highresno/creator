// ---------- Nodes: numbers and logic (Magnus 2026-12-22): Coordinates, Number Curve, Random, Boolean Math, Menu Switch ----------
// All of them follow the one number logic (nodevalues.js): plain numbers in = a number out, a picture on a value = per pixel.
var ngAddCmd=(type,aliases)=>{NG_ALIASES[type]=aliases;ngCmd('nodes.add_'+type,'Add '+NODE_TYPES[type].label+' node',[...aliases,'node'],()=>{ngSelPrev=new Set(ngSel);ngAddNode(type)})};
Object.assign(LABELS,{'param.co_mode':'Units','enum.co_mode.normalized':'0 to 1','enum.co_mode.uniform':'-1 to 1','enum.co_mode.pixels':'Pixels',
  'param.nc_value':'Value','param.nc_curve':'Curve','param.rnd_min':'Min','param.rnd_max':'Max','param.rnd_id':'ID','param.rnd_seed':'Seed','param.rnd_anim':'New every frame',
  'param.bm_op':'Operation','param.bm_a':'A','param.bm_b':'B','param.ms_pick':'Item'});

// ---------- where a pixel is ----------
// 0 to 1 = across the layer. -1 to 1 = 0 in the middle, 1 at the nearest edge, the same both ways. Pixels = from the middle, like Position
FX_FS.ng_coord=FX_GEN+`uniform int u_k;uniform int u_ch;void main(){if(out_()){o=vec4(0);return;}vec2 p=(uv-.5)*u_s.xy,q=u_k==0?p/u_s.zw+.5:u_k==1?p/(min(u_s.z,u_s.w)*.5):p;
  float r=u_k==0?length(p/u_s.zw)/.70710678:length(q),a=fract(atan(p.y,p.x)/6.28318531);
  o=vec4(toLin(u_ch==0?vec3(q,0):vec3(u_ch==1?q.x:u_ch==2?q.y:u_ch==3?r:a)),1);}`;
const NG_COORD=[['xy','X and Y'],['x','X'],['y','Y'],['dist','Distance'],['angle','Angle']];
NODE_TYPES.coordinates={label:'Coordinates',ins:[],out:false,icon:'nodes.add_coordinates',outs:()=>NG_COORD.map(([id,name])=>({id,name})),
  params:()=>[fxEnum('co_mode',['normalized','uniform','pixels'])],kind:()=>'image',
  draw:c=>{const k=['normalized','uniform','pixels'].indexOf(c.val('co_mode')),L=FXR.host,r=FXR.rect,W=L.w/(r[2]-r[0]),H=L.h/(r[3]-r[1]);
    return c.keep([k,r,L.w,L.h],d=>pass('ng_coord',d,{u_rect:r,u_s:[W,H,L.w,L.h],u_k:{i:k},u_ch:{i:Math.max(0,NG_COORD.findIndex(x=>x[0]===c.sock))}}))}};
ngAddCmd('coordinates',['uv','position','xy','pixel','texture coordinate','image coordinates','angle','distance']);

// ---------- a number through a curve (Blender's Float Curve). Past the ends of the curve it stays at the end's value ----------
FX_FS.ng_numcurve='uniform sampler2D u_t;'+FXC_LUT+'void main(){vec4 c=disp(texture(u_t,uv));o=vec4(toLin(vec3(lut(dot(c.rgb,vec3(.2126,.7152,.0722))).a))*c.a,c.a);}';
NODE_TYPES.number_curve={label:'Number Curve',ins:[],out:true,icon:'nodes.add_number_curve',numKey:'nc_value',
  params:()=>[ngMNum('nc_value',.5),{id:'nc_curve',type:'curves',single:true,default:FXC_CURVE_ID()}],kind:()=>'value:number',
  value:v=>fxcSpline(v('nc_curve')?.master||[])(+v('nc_value')||0),
  draw:c=>{const A=c.px('nc_value'),m=c.val('nc_curve')?.master||[];if(!A.t)return null;const f=fxcSpline(m);
    return c.keep([A.k,m],d=>pass('ng_numcurve',d,{u_t:A.t.tex,u_lut:fxcLut('n'+JSON.stringify(m),x=>[0,0,0,f(x)])}))}};
ngAddCmd('number_curve',['float curve','curve','ease','remap','ramp','graph']);

// ---------- a random number: the same one for the same ID and Seed ----------
const ngRndBits=new Float32Array(1),ngRndInt=new Uint32Array(ngRndBits.buffer);
function ngRandom(...xs){let h=2166136261;for(const x of xs){ngRndBits[0]=(+x||0)+0;h=Math.imul(h^ngRndInt[0],1540483477);h^=h>>>15}h=Math.imul(h,1540483477);h^=h>>>13;h=Math.imul(h,3266489917);h^=h>>>16;return (h&0xffffff)/0xffffff}
FX_FS.ng_random='uniform sampler2D u_a;uniform sampler2D u_b;uniform sampler2D u_i;uniform sampler2D u_j;uniform vec4 u_v;uniform vec4 u_on;uniform float u_f;'+NG_DISP+
  `float N(sampler2D t){return lum(texture(t,uv));} uint mixin(uint h,float x){h=(h^floatBitsToUint(x+0.))*1540483477u;return h^(h>>15u);}
  void main(){float a=u_on.x>.5?N(u_a):u_v.x,b=u_on.y>.5?N(u_b):u_v.y;uint h=mixin(mixin(mixin(2166136261u,u_on.z>.5?N(u_i):u_v.z),u_on.w>.5?N(u_j):u_v.w),u_f);
    h*=1540483477u;h^=h>>13u;h*=3266489917u;h^=h>>16u;float al=max(max(u_on.x*texture(u_a,uv).a,u_on.y*texture(u_b,uv).a),max(u_on.z*texture(u_i,uv).a,u_on.w*texture(u_j,uv).a));
    o=vec4(toLin(vec3(mix(a,b,float(h&0xffffffu)/16777215.)))*al,al);}`;
NODE_TYPES.random={label:'Random',ins:[],out:true,icon:'nodes.add_random',timed:v=>v.rnd_anim,
  params:()=>[ngMNum('rnd_min',0),ngMNum('rnd_max',1),{...ngMNum('rnd_id',0),step:1,snap:1,drag:.1},{...ngMNum('rnd_seed',0),step:1,snap:1,drag:.1,decimals:0},fxBool('rnd_anim',false)],
  kind:()=>'value:number',value:v=>{const a=+v('rnd_min')||0,b=+v('rnd_max')||0;return a+(b-a)*ngRandom(v('rnd_id'),v('rnd_seed'),v('rnd_anim')?Math.floor(T)+1:0)},
  draw:c=>{const p=['rnd_min','rnd_max','rnd_id','rnd_seed'].map(k=>c.px(k)),any=p.find(x=>x.t),f=c.val('rnd_anim')?Math.floor(T)+1:0;if(!any)return null;
    return c.keep([f,...p.map(x=>x.k)],d=>pass('ng_random',d,{...Object.fromEntries(['u_a','u_b','u_i','u_j'].map((u,i)=>[u,(p[i].t||any.t).tex])),u_v:p.map(x=>x.v),u_on:p.map(x=>x.t?1:0),u_f:f}))}};
ngAddCmd('random',['random value','noise','wiggle','seed','dice','variation']);

// ---------- on / off logic. A picture counts per pixel (above 0.5 = on), so masks can be combined ----------
const NG_BOOLS={and:['And',(a,b)=>a&&b],or:['Or',(a,b)=>a||b],not:['Not',a=>!a],xor:['Only one of them',(a,b)=>a!==b],xnor:['Both the same',(a,b)=>a===b],nand:['Not both',(a,b)=>!(a&&b)],nor:['None of them',(a,b)=>!(a||b)],nimply:['A but not B',(a,b)=>a&&!b],imply:['B, or not A',(a,b)=>!a||b]};
for(const [k,[t]] of Object.entries(NG_BOOLS))LABELS['enum.bm_op.'+k]=t;
FX_FS.ng_bool='uniform sampler2D u_a;uniform sampler2D u_b;uniform vec4 u_v;uniform vec4 u_t4;'+NG_DISP+
  'void main(){vec4 A=texture(u_a,uv),B=texture(u_b,uv);bool a=(u_v.x>.5?lum(A):u_v.y)>.5,b=(u_v.z>.5?lum(B):u_v.w)>.5;float al=max(u_v.x*A.a,u_v.z*B.a),r=u_t4[(a?2:0)+(b?1:0)];o=vec4(vec3(r)*al,al);}';
NODE_TYPES.boolean_math={label:'Boolean Math',ins:[],out:true,icon:'nodes.add_boolean_math',
  params:()=>[fxEnum('bm_op',Object.keys(NG_BOOLS)),{...ngBool('bm_a',false),px:true},{...ngBool('bm_b',false),px:true}],
  kind:()=>'value:bool',off:n=>n.values.bm_op==='not'?['bm_b']:[],value:v=>NG_BOOLS[v('bm_op')][1](!!v('bm_a'),!!v('bm_b')),
  draw:c=>{const A=c.px('bm_a'),B=c.px('bm_b'),any=A.t||B.t,f=NG_BOOLS[c.val('bm_op')][1];if(!any)return null;const table=[f(false,false),f(false,true),f(true,false),f(true,true)].map(Number);
    return c.keep([table,A.k,B.k],d=>pass('ng_bool',d,{u_a:(A.t||any).tex,u_b:(B.t||any).tex,u_v:[A.t?1:0,A.v,B.t?1:0,B.v],u_t4:table}))}};
ngAddCmd('boolean_math',['and','or','not','xor','logic','condition','mask','combine','intersect']);

// ---------- Menu Switch: a dropdown with names of your own that picks one of its inputs (numbers, colours or pictures) ----------
// n.items = [{id, name}]. Exposed, the dropdown sits on the layer with the same names (ngMenuLive).
var ngItems=n=>n?.items||[{id:'m1',name:'Item 1'},{id:'m2',name:'Item 2'}];
function ngItemAdd(n){ngEdit('add item',()=>{const list=ngItems(n);let i=1;while(list.some(x=>x.id==='m'+i||x.name==='Item '+i))i++;n.items=[...structuredClone(list),{id:'m'+i,name:'Item '+i}];n.values['ms_m'+i]=0})}
function ngItemMove(n,id,by){ngEdit('move item',()=>{const a=structuredClone(ngItems(n)),i=a.findIndex(x=>x.id===id);a.splice(i+by,0,...a.splice(i,1));n.items=a})}
function ngItemDrop(n,id){ngEdit('delete item',()=>{n.items=structuredClone(ngItems(n)).filter(x=>x.id!==id);for(const o of [n.values,n.vin,n.keys||{}])delete o['ms_'+id];if(n.values.ms_pick===id)n.values.ms_pick=n.items[0].id})}
InlineName.kind('menuitem',{get:id=>{const [g,n,x]=id.split('/');return ngItems(ngNode(ngById(g),n)).find(o=>o.id===x)?.name??null},
  set:(id,v)=>{const [gid,nid,x]=id.split('/'),g=ngById(gid),n=ngNode(g,nid);if(!n)return;const before=JSON.stringify(g);n.items=structuredClone(ngItems(n));n.items.find(o=>o.id===x).name=v;ngRecord(g,before,'rename item');ngHeadSig='';ngDraw(true);panelBuild();tlRender(true)}});
NODE_TYPES.menu_switch={label:'Menu Switch',ins:[],out:true,icon:'nodes.add_menu_switch',
  params:n=>{const list=ngItems(n),g=n&&ngGraphOfNode(n);return [{id:'ms_pick',type:'enum',default:list[0].id,options:list.map(x=>x.id),names:Object.fromEntries(list.map(x=>[x.id,x.name]))},
    ...list.map((x,i)=>({...ngMNum('ms_'+x.id,0),ngName:x.name,...(g?{mark:['menuitem',g.id+'/'+n.id+'/'+x.id],menu:()=>[{label:'Move item up',disabled:!i,action:()=>ngItemMove(n,x.id,-1)},{label:'Move item down',disabled:i===list.length-1,action:()=>ngItemMove(n,x.id,1)},{label:'Delete item',disabled:list.length<2,action:()=>ngItemDrop(n,x.id)}]}:{})}))]},
  kind:(g,n,s,d=0)=>Object.entries(n.vin||{}).some(([k,r])=>k!=='ms_pick'&&ngOutKind(g,r,d+1)==='value:color')?'value:color':'value:number',
  value:(v,s,pic,raw)=>raw('ms_'+v('ms_pick')),
  draw:c=>{const pid='ms_'+c.val('ms_pick');return c.px(pid).t||c.solid('num',ngFillColor(c.raw(pid)??0))},
  blocks:n=>[{text:()=>'Add item',icon:'nodes.add_menu_item',run:()=>ngItemAdd(n)}]};
ngAddCmd('menu_switch',['dropdown','index','choose','pick','select','enum','variants']);
ngCmd('nodes.menu_item','Add item to Menu Switch',['menu switch','dropdown','option'],()=>{const g=ngTarget()?.g,n=g&&ngSel.size===1&&ngNode(g,[...ngSel][0]);if(n?.type==='menu_switch')ngItemAdd(n)});
// a dropdown on the layer that drives a menu follows it: new items and new names show there at once
function ngMenuLive(inp){const g=NG.find(g=>g.inputs.includes(inp));if(!g)return null;
  for(const n of g.nodes)for(const pid in n.vin){const [id,s]=ngRef(n.vin[pid]);if(s!==inp.id||ngNode(g,id)?.type!=='in')continue;const p=nodeParams(n).find(p=>p.id===pid);if(p?.names)return p}
  return null}
