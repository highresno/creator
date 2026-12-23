// ---------- colour in the picture (Magnus 2026-12-22): profiles in, one linear picture, a view out ----------
// Every layer goes from its own profile (colorprofiles.js) to linear light and is blended there, in SCENE: an RGBA16F picture,
// premultiplied, transparent where the comp is empty, light above white kept. The last pass shows SCENE through the comp's view.
// L.cp = the profile of the layer's media ({pick, file, tag, soft}); without one it is sRGB. L.linTex = L.tex is linear and premultiplied already (a comp layer;
// 2 = with one texture pixel per layer pixel).
const CP=ColorProfiles;
document.body.insertAdjacentHTML('beforeend',CP.defs());
const cpKind=L=>L.video||L.kind==='Video'?'video':'image';
var cpHdrOpen=false; // the open comp's, for the comps inside it (ncPaintAll): their own view does not count
const cpHdr=()=>ncOn?cpHdrOpen:/^hdr/.test(comp.viewTransform||''); // an HDR view shows the light above white, so it is not rolled off
const cpId=L=>L.cp?CP.mathOf(L.cp,cpKind(L)):'srgb',cpSoft=L=>!!L.cp&&!cpHdr()&&CP.softOn(L.cp,cpKind(L));
const cpKey=L=>L.cp?cpId(L)+(cpSoft(L)?'~':''):''; // what the effects of a layer depend on
// the GPU side: a 1024-step table per curve, a matrix per profile
const cpLuts={};
function cpLut(curve){if(cpLuts[curve])return cpLuts[curve];const n=1024,a=new Float32Array(n*4);for(let i=0;i<n;i++)a[i*4]=CP.CURVES[curve](i/(n-1));
  const was=gl.getParameter(gl.TEXTURE_BINDING_2D); // made in the middle of a drawing: the layer's picture is bound
  const t=gl.createTexture();gl.bindTexture(gl.TEXTURE_2D,t);gl.texImage2D(gl.TEXTURE_2D,0,gl.RGBA32F,n,1,0,gl.RGBA,gl.FLOAT,a);
  for(const f of [gl.TEXTURE_MIN_FILTER,gl.TEXTURE_MAG_FILTER])gl.texParameteri(gl.TEXTURE_2D,f,gl.NEAREST);
  for(const w of [gl.TEXTURE_WRAP_S,gl.TEXTURE_WRAP_T])gl.texParameteri(gl.TEXTURE_2D,w,gl.CLAMP_TO_EDGE);gl.bindTexture(gl.TEXTURE_2D,was);return cpLuts[curve]=t}
const CP_I=[1,0,0,0,1,0,0,0,1];
// uniforms for an effect pass that reads a layer's own texture (decode, ng_layer). u_tp: 0 straight, 1 premultiplied, 2 linear premultiplied
function cpUni(L,done){if(done||L.linTex)return {u_tp:2,u_cp:{i:0}};const p=CP.byId[cpId(L)],u={u_tp:L.txPre?1:0,u_cp:{i:0}};
  if(p.id==='srgb'||p.id==='rec709')return u;const m=p.m||CP_I;
  return {...u,u_cp:{i:1},u_cl:cpLut(p.curve),u_cs:cpSoft(L)?1:0,u_cm0:[...m.slice(0,3),0],u_cm1:[...m.slice(3,6),0],u_cm2:[...m.slice(6,9),0]}}
// the same for the layer shader
function cpLayer(L,done){const u=cpUni(L,done);gl.uniform1f(LP.u.u_tp,u.u_tp);gl.uniform1i(LP.u.u_cp,u.u_cp.i);gl.uniform1i(LP.u.u_cl,1);if(!u.u_cp.i)return;
  gl.uniform1f(LP.u.u_cs,u.u_cs);for(const k of ['u_cm0','u_cm1','u_cm2'])gl.uniform4f(LP.u[k],...u[k]);
  gl.activeTexture(gl.TEXTURE1);gl.bindTexture(gl.TEXTURE_2D,u.u_cl);gl.activeTexture(gl.TEXTURE0)}
// a layer into SCENE with its blend mode (BLENDS, canvas.html). The GPU mixes normal, add, screen and multiply by itself, on
// premultiplied linear light; multiply in two passes, so it also is right where nothing lies below. Every other mode reads
// a copy of what lies below in the layer shader.
// fan: the corners of a piece of a 3D layer (space3d.js), else the whole layer
function layerQuad(mode,fan){const q=()=>fan?gl.drawArrays(gl.TRIANGLE_FAN,0,fan):gl.drawArrays(gl.TRIANGLE_STRIP,0,4),A=[gl.ONE,gl.ONE_MINUS_SRC_ALPHA],own=!!mode&&!['normal','add','screen','multiply'].includes(mode);
  gl.uniform1f(LP.u.cap,mode==='screen'?1:0);gl.uniform1i(LP.u.u_bd,2);gl.uniform1i(LP.u.u_bm,own?BLEND_INDEX[mode]||0:0);
  if(own){gl.activeTexture(gl.TEXTURE2);const to=SCENE,d=target(ncFB?'backdrop_nc':'backdrop',to.w,to.h);gl.bindFramebuffer(gl.READ_FRAMEBUFFER,to.fb);gl.bindFramebuffer(gl.DRAW_FRAMEBUFFER,d.fb);
    gl.blitFramebuffer(0,0,to.w,to.h,0,0,to.w,to.h,gl.COLOR_BUFFER_BIT,gl.NEAREST);gl.bindFramebuffer(gl.FRAMEBUFFER,to.fb);
    gl.bindTexture(gl.TEXTURE_2D,d.tex);gl.activeTexture(gl.TEXTURE0)}
  if(mode==='multiply'){gl.blendFuncSeparate(gl.DST_COLOR,gl.ONE_MINUS_SRC_ALPHA,gl.ZERO,gl.ONE);q();gl.blendFunc(gl.ONE_MINUS_DST_ALPHA,gl.ONE);q()}
  else{if(mode==='screen')gl.blendFuncSeparate(gl.ONE,gl.ONE_MINUS_SRC_COLOR,...A);else if(mode==='add')gl.blendFuncSeparate(gl.ONE,gl.ONE,...A);else gl.blendFunc(...A);q()}
  if(own){gl.activeTexture(gl.TEXTURE2);gl.bindTexture(gl.TEXTURE_2D,null);gl.activeTexture(gl.TEXTURE0);gl.uniform1i(LP.u.u_bm,0)}}
// ---------- SCENE and the view ----------
// AgX = the fit of Blender's AgX base by B. Wrensch. HDR on an ordinary screen: the whole range is dimmed to fit, so white is grey and brighter light shows
FX_FS.view=`uniform sampler2D u_t;uniform int u_view;
  vec3 agx(vec3 c){c=mat3(.842479062253094,.0423282422610123,.0423756549057051,.0784335999999992,.878468636469772,.0784336,.0792237451477643,.0791661274605434,.879142973793104)*max(c,0.);
    c=(clamp(log2(max(c,1e-10)),-12.47393,4.026069)+12.47393)/16.5;vec3 a=c*c,b=a*a;
    c=15.5*b*a-40.14*b*c+31.96*b-6.868*a*c+.4298*a+.1191*c-.00232;
    return mat3(1.19687900512017,-.0528968517574562,-.0529716355144438,-.0980208811401368,1.15190312990417,-.0980434501171241,-.0990297440797205,-.0989611768448433,1.15107367264116)*c;}
  void main(){vec4 c=texelFetch(u_t,ivec2(gl_FragCoord.xy),0);if(c.a<=0.&&max(c.r,max(c.g,c.b))<=0.){o=vec4(0);return;}
    float a=clamp(c.a,0.,1.);vec3 x=c.rgb/max(a,1e-4);
    x=u_view==1?agx(x):toSrgb(clamp(u_view==2?x/4.926108:u_view==3?x/3.774118:x,0.,1.));o=vec4(clamp(x,0.,1.)*a,a);}`;
let SCENE=null;
function sceneBegin(){fxInit();SCENE=target('scene',Math.max(1,W),Math.max(1,H));gl.bindFramebuffer(gl.FRAMEBUFFER,SCENE.fb);gl.viewport(0,0,W,H);gl.clearColor(0,0,0,0);gl.clear(gl.COLOR_BUFFER_BIT)}
function fxTriBind(){gl.bindBuffer(gl.ARRAY_BUFFER,fxTri);gl.enableVertexAttribArray(0);gl.vertexAttribPointer(0,2,gl.FLOAT,false,0,0)}
const viewOf=()=>Math.max(0,CP.views.findIndex(v=>v.id===comp.viewTransform));
function sceneShow(){fxTriBind();gl.enable(gl.BLEND);gl.blendFunc(gl.ONE,gl.ONE_MINUS_SRC_ALPHA);pass('view',{fb:null,w:W,h:H},{u_t:SCENE.tex,u_view:{i:viewOf()}})}

// ---------- a layer follows its media item ----------
const cpAllLayers=()=>[...new Set([...layers,...COMPS.flatMap(c=>c.data.layers)])];
const cpItem=L=>{const m=L.mid&&window.CreateMedia?.item?.(L.mid);return m&&m.url&&m.url===L.srcRef?.url?m:null};
function cpSync(){let n=0;ngMedVer++; // Image nodes read it too (nodemedia.js)
  for(const L of cpAllLayers()){const m=cpItem(L);if(!m||JSON.stringify(m.cp||null)===JSON.stringify(L.cp||null))continue;L.cp=m.cp;L.srcVer=(L.srcVer||0)+1;n++}
  if(n){dirty=true;panelBuild();if(typeof tlRender==='function')tlRender(true)}}
window.CreateMedia=Object.assign(window.CreateMedia||{},{onColor:cpSync});
AppHistory.after(cpSync);
// after a reload the media browser starts fresh: a profile chosen by hand comes back from the layer that has it
function cpGiveBack(){for(const L of cpAllLayers())if(L.cp&&cpItem(L))CreateMedia.setColor([L.mid],L.cp,true)}
// small pictures of a layer (Properties, timeline, histogram)
const cpFilter=(ctx,L)=>{ctx.filter=(L.cp&&CP.css(L.cp,cpKind(L)))||'none'};

// ---------- the view: search or right-click; the name stands in the viewer header only when it is not Standard ----------
function viewSet(id){const from={viewTransform:comp.viewTransform||'standard'};comp.viewTransform=id;stepPush({L:comp,from,to:{viewTransform:id},label:'view'});dirty=true}
const viewItems=()=>CP.views.map((v,i)=>({label:v.label,checked:viewOf()===i,action:()=>viewSet(v.id)}));
const viewBtn=el('button','c-iconbtn vbtn');viewBtn.hidden=true;viewBtn.setAttribute('aria-label','View');viewBtn.dataset.tip='View';$('compbar').prepend(viewBtn);
viewBtn.addEventListener('click',()=>{const r=viewBtn.getBoundingClientRect();openMenu(r.left,r.bottom+4,viewItems())});
function viewHead(){const i=COMPS[compCur]?viewOf():0;if(viewBtn.hidden!==!i)viewBtn.hidden=!i;const t=CP.views[i].label;if(viewBtn.textContent!==t)viewBtn.textContent=t}
COMMANDS.push({id:'view.transform',name:'View…',aliases:['view','colour','color','agx','hdr','pq','hlg','standard','transform','display'],panels:['viewer'],run:()=>openMenu(ptrCss.x,ptrCss.y,viewItems())});
var cpReady=true;
