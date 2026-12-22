// ---------- Set Alpha: how see-through a picture is, from another picture or a number (white = there, black = gone) ----------
FX_FS.ng_setalpha='uniform sampler2D u_t;uniform sampler2D u_m;uniform vec4 u_v;uniform int u_ch;'+NG_DISP+
  `void main(){vec4 c=texture(u_t,uv),m=texture(u_m,uv);float a=u_v.x>.5?(u_ch==0?lum(m)*m.a:m.a):u_v.y;a=clamp(a,0.,1.);if(u_v.z>.5)a=1.-a;
    vec3 d=c.a>0.?c.rgb/c.a:vec3(0);if(u_v.w>.5)a*=c.a;o=vec4(d*a,a);}`;
Object.assign(LABELS,{'param.sa_alpha':'Alpha','param.sa_channel':'Channel','param.sa_invert':'Invert','param.sa_keep':'Keep own alpha','enum.sa_channel.luminance':'Luminance','enum.sa_channel.alpha':'Alpha'});
NODE_TYPES.set_alpha={label:'Set Alpha',ins:['in'],out:true,icon:'nodes.add_set_alpha',
  params:()=>[{...ngMNum('sa_alpha',1),min:0,hardMax:1,free:false},fxEnum('sa_channel',['luminance','alpha']),fxBool('sa_invert',false),fxBool('sa_keep',true)],
  draw:c=>{const A=c.img('in'),m=c.px('sa_alpha');if(!A)return null;const inv=c.val('sa_invert'),keep=c.val('sa_keep'),ch=c.val('sa_channel')==='alpha'?1:0;
    return c.keep([c.rev(A),m.k,inv,keep,ch],d=>pass('ng_setalpha',d,{u_t:A.tex,u_m:(m.t||A).tex,u_ch:{i:ch},u_v:[m.t?1:0,m.v,inv?1:0,keep?1:0]}))}};
NG_ALIASES.set_alpha=['matte','mask','alpha','track matte','cut out','opacity','transparent'];
ngCmd('nodes.add_set_alpha','Add Set Alpha node',[...NG_ALIASES.set_alpha,'node'],()=>{ngSelPrev=new Set(ngSel);ngAddNode('set_alpha')});
