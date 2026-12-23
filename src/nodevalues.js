// ---------- One number logic for the whole graph (Magnus 2026-12-22) ----------
// Everything that flows in a graph is a number: black = 0, white = 1, and a picture may hold numbers above 1 or below 0.
// Every output fits every value. How a value reads what comes in (ngConv, effectnodes.js):
//   number   as it is; a percent value takes 1 as 100 %
//   on/off   on above 0.5
//   dropdown the index: 0 = the top choice, rounded, and clamped to the last one
//   colour   grey, or the colour itself
// A PICTURE in a number value counts per pixel. An on/off, dropdown or colour is one for the whole picture, so it reads the
// average of what is visible (transparent pixels do not count, an empty picture is 0).
// A new effect or node follows this without doing anything: its values get sockets, and an effect whose shader does not read
// its numbers per pixel is drawn at a few levels of the value that are blended per pixel (ngSweep). A renderer that reads
// them itself sets render.pics=true (or the ids it reads) and gets e.pics = {param id: target} (Map Range, Displace).

// ---------- what a picture holds: its average, and its lowest and highest number. Read back once per picture ----------
// Each pass adds up (or takes the extremes of) 8 x 8 pixels in 32-bit float, until one pixel is left.
FX_FS.ng_stat=`uniform sampler2D u_t;uniform vec4 u_rect;uniform int u_first;uniform int u_range;`+NG_DISP+
  `void main(){ivec2 s=textureSize(u_t,0),p0=ivec2(gl_FragCoord.xy)*8;vec4 a=u_range==1?vec4(-1e9):vec4(0);
    for(int y=0;y<8;y++)for(int x=0;x<8;x++){ivec2 q=p0+ivec2(x,y);if(q.x>=s.x||q.y>=s.y)continue;vec4 c=texelFetch(u_t,q,0);
      if(u_first==1){vec2 m=(vec2(q)+.5)/vec2(s);if(m.x<u_rect.x||m.y<u_rect.y||m.x>u_rect.z||m.y>u_rect.w)continue;
        if(u_range==1){float l=lum(c);c=vec4(l,-l,0,0);}else c=vec4(disp(c).rgb*c.a,c.a);}
      a=u_range==1?max(a,c):a+c;}
    o=a;}`;
function ngStatTarget(w,h){const key=`st_${w}x${h}`,old=RT[key];if(old)return old;
  const t=makeTarget(w,h);gl.bindTexture(gl.TEXTURE_2D,t.tex);gl.texImage2D(gl.TEXTURE_2D,0,gl.RGBA32F,w,h,0,gl.RGBA,gl.FLOAT,null);
  for(const f of [gl.TEXTURE_MIN_FILTER,gl.TEXTURE_MAG_FILTER])gl.texParameteri(gl.TEXTURE_2D,f,gl.NEAREST);
  return RT[key]=t}
function ngReduce(t,range){let src=t,first=1;
  do{const d=ngStatTarget(Math.ceil(src.w/8),Math.ceil(src.h/8));pass('ng_stat',d,{u_t:src.tex,u_rect:FXR.rect,u_first:{i:first},u_range:{i:range?1:0}});src=d;first=0}while(src.w>1||src.h>1);
  const a=new Float32Array(4);gl.bindFramebuffer(gl.FRAMEBUFFER,src.fb);gl.readPixels(0,0,1,1,gl.RGBA,gl.FLOAT,a);return a}
// kind: 'avg' = [r, g, b] of what is visible, 'range' = [lowest, highest]
function ngStat(t,rev,kind){if(t.stat?.rev!==rev)t.stat={rev};
  if(!t.stat[kind]){const a=ngReduce(t,kind==='range');t.stat[kind]=kind==='range'?(a[0]<-1e8?[0,0]:[-a[1],a[0]]):a[3]>1e-6?[a[0]/a[3],a[1]/a[3],a[2]/a[3]]:[0,0,0]}
  return t.stat[kind]}
// While a graph renders (ngNow) a picture's numbers are read from the picture itself and remembered, so the panel, which has
// no pictures, can show them, and the buffer can grow for a blur (FX_GROW) before the picture is drawn.
var ngNow=null,ngPicNums=new Map(),ngPicNew=false;
var ngPre=g=>g.pre??(ngTarget()?.g===g?ngPathIds().join('_'):''); // where a group in the panel sits in the drawn graph
function ngPicNum(e,g,r,kind='avg'){
  if(ngNow?.g===g){const t=ngNow.ev(r),v=t?ngStat(t,ngNow.rev(t),kind):kind==='avg'?[0,0,0]:[0,0],key=ngNow.e.uid+'|'+(ngNow.tag||'')+r+'|'+kind;
    if(!ngMidRound()&&String(ngPicNums.get(key))!==String(v)){ngPicNums.set(key,v);ngPicNew=true}return v}
  e=e||ngRootTarget()?.e;const pre=e&&ngPre(g);return e?ngPicNums.get(e.uid+'|'+(pre?pre+'_':'')+r+'|'+kind):undefined}
// ---------- an effect with a picture on its numbers ----------
// Mix the next level in where the picture says so. In steps, so any number of levels needs two targets.
FX_FS.ng_step='uniform sampler2D u_a;uniform sampler2D u_b;uniform sampler2D u_m;uniform vec4 u_rect;uniform vec4 u_r;'+NG_DISP+
  `void main(){vec2 h=.5/vec2(textureSize(u_m,0));float x=lum(texture(u_m,clamp(uv,u_rect.xy+h,u_rect.zw-h)))*u_r.z;if(u_r.w>.5)x=max(x,0.)*max(x,0.);
    o=mix(texture(u_a,uv),texture(u_b,uv),clamp((x-u_r.x)/(u_r.y-u_r.x),0.,1.));}`;
// The levels between the lowest and the highest number in the picture. A size (px) goes in ratios: two blurs mixed by the
// square of their size have the spread of the blur between them, so the steps do not show.
function ngLevels(p,lo,hi,res,count){if(hi-lo<1e-6)return [hi];
  if(p.spatial){const step=count>1?2.2:1.5,least=Math.max(lo,.45/res),out=[hi];let v=hi;while(v/step>least)out.unshift(v/=step);return lo<v?[lo,...out]:out}
  const n=count>2?3:count>1?5:9;return Array.from({length:n},(_,i)=>lo+(hi-lo)*i/(n-1))}
function ngSweep(type,src,values,pics,w,h,key,res,depth=0,own=null){
  if(!pics.length)return RENDERERS[type](src,{effect:type,values,pics:own},w,h,key,res);
  const [{p,t,range},...rest]=pics,[lo,hi]=range.map(v=>ngConv(v,p)),levels=ngLevels(p,lo,hi,res,pics.length),sq=p.spatial?1:0,at=v=>sq?v*v:v;
  const draw=(v,k)=>ngSweep(type,src,{...values,[p.id]:v},rest,w,h,k,res,depth+1,own);
  if(levels.length===1)return draw(hi,key);
  const names=['sw0_'+depth,'sw1_'+depth];let cur=draw(levels[0],names[0]);
  for(let i=1;i<levels.length;i++){const next=draw(levels[i],'sl_'+depth),d=target(i===levels.length-1?key:names[i%2],w,h);
    pass('ng_step',d,{u_a:cur.tex,u_b:next.tex,u_m:t.tex,u_rect:FXR.layer,u_r:[at(levels[i-1]),at(levels[i]),ngScale(p),sq]});cur=d}
  return cur}
// the effect node n on src, with whatever pictures sit on its numbers. ev = the picture of a link, rev = its version
function ngDrawEffect(e,g,n,src,ev,rev,name,w,h,res,masked){
  const values={},pics=[],render=RENDERERS[n.type];
  for(const p of nodeParams(n)){
    if(p.id===NODE_TYPES[n.type].numKey)continue; // that number is src itself
    const named=render.pics!==true&&render.pics?.includes(p.id),own=named||render.pics===true; // named = always a picture, a linked number fills one
    const t=p.type==='number'&&p.id!=='amount'&&(named?n.vin[p.id]:ngImgLink(g,n,p.id))?ev(n.vin[p.id]):null;
    if(t)pics.push({p,t,own,range:own?null:ngPicNum(e,g,n.vin[p.id],'range')});
    if(t||p.id==='amount'&&masked)values[p.id]=p.default;else values[p.id]=ngVal(e,n,p.id,g);
  }
  if(masked)values.amount=100;
  // after a Transform the picture is no longer the layer's rectangle: an edge is where the buffer ends
  const rect=FXR.past||ngMoved(g,n)?[0,0,1,1]:FXR.rect,whole=draw=>{const was=FXR.rect;FXR.rect=rect;try{return draw()}finally{FXR.rect=was}};
  const swept=pics.filter(x=>!x.own),own=pics.filter(x=>x.own),mine=own.length?Object.fromEntries(own.map(x=>[x.p.id,x.t])):null;
  return ngKept(name,[n.type,values,fxTimed(n.type,values)?T:0,rev(src),...pics.map(x=>[x.p.id,rev(x.t),FXR.rect])],k=>whole(()=>ngSweep(n.type,src,values,swept,w,h,k,res,0,mine)))}
// a layer whose buffer turned out too small or too big for what the pictures in its graphs said: drawn once more
function ngGrowAgain(L,zoom){if(!L.fxOut||!L.fxGrow||!(L.effects||[]).some(e=>e.effect==='effect_nodes'))return;
  const g=fxGrowOf(L,(L.preview||L.effects).filter(e=>e.enabled&&RENDERERS[e.effect])),m=L.txg||[0,0];if(g[0]+m[0]!==L.fxGrow[0]||g[1]+m[1]!==L.fxGrow[1]){L.fxKey='';runEffects(L,zoom)}}
// ---------- Average: a picture in, one number out. For a value that shall not follow the picture pixel by pixel ----------
NODE_TYPES.average={label:'Average',ins:['in'],inLabel:{in:'Image'},out:true,icon:'nodes.add_average',params:()=>[],kind:()=>'value:number',value:(v,s,pic)=>pic('in')};
NG_ALIASES.average=['mean','luminance','brightness','statistics','picture to number'];
ngCmd('nodes.add_average','Add Average node',[...NG_ALIASES.average,'node'],()=>{ngSelPrev=new Set();ngAddNode('average')});
