// ---------- Text layer 3/3: the layer, its picture, its values in Properties, and typing in the viewer (Magnus 2026-12-21) ----------
// L.kind 'Text'. The text and all its values sit in L.effects[0] = {effect:'text'} (no renderer, always first, never
// removed), so undo, keys, drivers, timeline rows, search and saving treat it like every other value.
// The letters are drawn as curves at the size they have on screen (sharp at any zoom), into the layer's own texture with a
// margin (L.txg, layer px) for letters that fly out of the box. After that it is an ordinary layer.
// v.spans = values on a part of the text ({a,b,k,v}); font axes are the values ax_<tag>.

var txReady=false; // a resize may paint before this part of the script has run
const TX_SPANNED=new Set(['font','size','fill','stroke','stroke_w','tracking','baseline','kern','liga','caps','script','feats']); // can differ inside the text
const txSpans=id=>TX_SPANNED.has(id)||id.startsWith('ax_');
EFFECTS.text={version:1,category:'text',kind:'text',main:null,noShell:true,hidden:true,fixed:true,aliases:[],body:txBody,params:[
  {id:'text',type:'text',default:''},{id:'spans',type:'text',default:[]},
  {id:'font',type:'txfont',default:{...TX_BUILTIN}},
  txaNum('size','px',200,{min:1,hardMax:1e4,drag:1,snap:10}),
  {id:'fill',type:'color',default:'#FFFFFF'},{id:'stroke',type:'color',default:'#000000'}, // tokens-ok: content colours
  txaNum('stroke_w','px',0,{min:0,hardMax:1000,drag:.2,snap:1}),{id:'stroke_pos',type:'enum',default:'outside',options:['outside','center','inside']},{id:'stroke_join',type:'enum',default:'round',options:['round','miter','bevel']},
  {id:'align',type:'enum',default:'left',options:['left','center','right','justify']},
  txaNum('tracking','',0,{drag:1,snap:10,decimals:0}),txaNum('line','%',110,{min:0,snap:10}),txaNum('word','%',0,{snap:5}),txaNum('baseline','px',0,{snap:10}),txaNum('para','px',0,{snap:10}),txaNum('indent','px',0,{snap:10}),
  {id:'kern',type:'bool',default:true},{id:'liga',type:'bool',default:true},
  {id:'caps',type:'enum',default:'normal',options:['normal','upper','lower','small']},{id:'script',type:'enum',default:'normal',options:['normal','super','sub']},
  {id:'feats',type:'txfeats',default:[]},
  {id:'box',type:'enum',default:'point',options:['point','auto','fixed','shrink']},
  txaNum('box_w','px',1000,{min:1,snap:10,drag:1}),txaNum('box_h','px',400,{min:1,snap:10,drag:1}),{id:'valign',type:'enum',default:'top',options:['top','middle','bottom']},
]};
Object.assign(LABELS,{'effect.text':'Text','param.font':'Font','param.style':'Style','param.size':'Size','param.fill':'Fill','param.stroke':'Stroke','param.stroke_w':'Stroke width','param.stroke_pos':'Stroke position','param.stroke_join':'Stroke corners','param.align':'Align',
  'param.tracking':'Tracking','param.line':'Line height','param.word':'Word spacing','param.baseline':'Baseline','param.para':'Paragraph spacing','param.indent':'Indent','param.kern':'Kerning','param.liga':'Ligatures','param.caps':'Case','param.script':'Script','param.feats':'Features',
  'param.box':'Box','param.box_w':'Box width','param.box_h':'Box height','param.valign':'Align in box',
  'enum.stroke_pos.outside':'Outside','enum.stroke_pos.center':'Centre','enum.stroke_pos.inside':'Inside','enum.stroke_join.round':'Round','enum.stroke_join.miter':'Sharp','enum.stroke_join.bevel':'Bevel','enum.align.left':'Left','enum.align.center':'Centre','enum.align.right':'Right','enum.align.justify':'Justify',
  'enum.caps.normal':'As typed','enum.caps.upper':'Uppercase','enum.caps.lower':'Lowercase','enum.caps.small':'Small caps','enum.script.normal':'Normal','enum.script.super':'Superscript','enum.script.sub':'Subscript',
  'enum.box.point':'None','enum.box.auto':'Auto height','enum.box.fixed':'Fixed','enum.box.shrink':'Shrink to fit','enum.valign.top':'Top','enum.valign.middle':'Middle','enum.valign.bottom':'Bottom'});
LY_KINDS.Text={id:'text',name:'Text'};

const txOf=L=>L&&L.kind==='Text'?L.effects.find(e=>e.effect==='text'):null;
const txValues=L=>{const e=txOf(L);return e?e.values:{}};
const txLayerFont=L=>txFont(txValues(L).font);
function txTextParams(e){const F=txFont(e.values.font),axes=(F?F.axes:[]).map(a=>{const id='ax_'+a.tag;LABELS['param.'+id]=a.name;
    return txaNum(id,'',a.def,{min:a.min,hardMax:a.max,axis:true,drag:Math.max(.01,(a.max-a.min)/400),snap:a.max-a.min>=100?50:1,decimals:a.max-a.min<20?1:0})});
  const b=e.values.box,ps=paramsOf('text').filter(p=>!(p.id==='box_w'&&b==='point')&&!((p.id==='box_h'||p.id==='valign')&&(b==='point'||b==='auto')));return [...ps.slice(0,4),...axes,...ps.slice(4)]}

// ---------- the picture ----------
const txState=new WeakMap(); // layer -> {lay, laySig, sig, cv, thumb}
const txSt=L=>{let s=txState.get(L);if(!s){s={cv:document.createElement('canvas'),thumb:document.createElement('canvas')};txState.set(L,s);s.thumb.width=s.thumb.height=1;L.src=s.thumb}return s};
const txAnims=L=>(L.preview||L.effects).filter(e=>e.effect==='text_animator'&&e.enabled&&kmFxOn(L,e)&&(e.values.on||[]).length);
// layout + box. The box follows the text; an align other than left keeps its own edge still, so the anchor follows along.
// L.tw = the width the anchor (ax) belongs to: ax and tw always travel together (undo keeps both)
const txAutoName=v=>(v.text||'').trim().split('\n')[0].slice(0,40)||'Text'; // until the layer is renamed
function txFit(L,s){const [k,w,h]=s.fit;
  if(L.tw!==undefined&&L.tw!==w&&k){const held=exIn&&exSaved.find(r=>r[0]===L&&r[1]==='ax');if(held)held[3]+=k*(w-L.tw);else L.ax+=k*(w-L.tw)} // held: an expression drives the anchor in this frame
  L.tw=w;L.w=w;L.h=h}
// a stand-in in a nested comp (nestcomp.js) gets its layer's own box back before every picture, so it is fitted every time
function txFitLayer(L){const s=txMeasureLayer(L);if(s.fit)txFit(L,s)}
function txMeasureLayer(L){const s=txSt(L),v=txValues(L),an=txAnims(L),split=an.some(e=>e.values.unit==='char');
  const sig=txEpoch+'|'+split+'|'+JSON.stringify(v);if(sig===s.laySig)return s;
  const lay=txLayout(v,split);if(!lay)return s;s.lay=lay;s.laySig=sig;s.sig='';for(const it of lay.items){it.adv0=it.adv;it.dx=0}
  s.fit=[v.box==='point'?{center:.5,right:1}[v.align]||0:0,Math.max(1,Math.round(lay.w*100)/100),Math.max(1,Math.round(lay.h*100)/100)];txFit(L,s);
  if(!L.nameOwn&&!L.nc){const n=txAutoName(v);if(n!==L.name){L.name=n;if(sel===L&&$('layerName')&&!$('layerName').querySelector('input'))requestAnimationFrame(()=>{if(sel===L&&!txEd)panelBuild()});tlRender(true)}}
  return s}
// every glyph of an item, in layer px. how: 'fill' | 'stroke'
function txGlyphs(g,it,how){const F=it.F,at=it.at2||it.at,key=it.key2&&it.at2?it.key2:it.key,sc=it.px/F.upem,X=it.x+it.dx,Y=it.ln.y-it.dy;
  if(it.sys){g.font=it.px+'px '+TX_SYS;how==='fill'?g.fillText(it.sys,X,Y):g.strokeText(it.sys,X,Y);return}
  let shift=0;for(const q of it.gl){const p=txPath(F,q.id,at,key);g.save();g.translate(X+(q.x*it.px)+shift,Y-q.y*it.px);g.scale(sc,-sc);if(how==='fill')g.fill(p);else{g.lineWidth/=sc;if(how==='clip')g.clip(p);g.stroke(p)}g.restore();
    if(it.at2&&it.gl.length>1)shift+=(txAdv(F,q.id,at,key)-txAdv(F,q.id,it.at,it.key))*it.px}}
function txPaint(g,v,lay,k,gx,gy){const join=v.stroke_join||'round';
  const each=(it,fn)=>{const f=it.fx;if(it.nl||it.sp||(f&&f.op<=0))return;g.save();g.setTransform(k,0,0,k,gx*k,gy*k);
    if(f){if(f.clip){g.beginPath();g.rect(f.clip[0],f.clip[1],f.clip[2]-f.clip[0],f.clip[3]-f.clip[1]);g.clip()}g.transform(...f.m);g.globalAlpha=f.op;if(f.blur>.05)g.filter='blur('+(f.blur*k/2)+'px)'}
    fn(it,f?f.fill:it.st.fill,f?f.stroke:it.st.stroke,f?f.sw:it.st.stroke_w||0);g.restore()};
  const pos=v.stroke_pos||'outside',line=(it,c,w,how)=>{g.strokeStyle=c;g.lineWidth=w;g.lineJoin=join;g.miterLimit=6;txGlyphs(g,it,how)};
  if(pos==='outside')for(const it of lay.items)each(it,(o,f,c,w)=>{if(w>0)line(o,c,w*2,'stroke')}); // behind every letter, so it never covers a neighbour
  for(const it of lay.items)each(it,(o,f,c,w)=>{g.fillStyle=f;txGlyphs(g,o,'fill');if(w>0&&pos==='center')line(o,c,w,'stroke');if(w>0&&pos==='inside')line(o,c,w*2,'clip')})}
// how far the moved letters reach past the box; never further than the comp shows
function txReach(L,v,lay){let x0=0,y0=0,x1=L.w,y1=L.h;
  for(const it of lay.items){if(it.nl||it.sp)continue;const f=it.fx,w=(f?f.sw:it.st.stroke_w||0)+(f?f.blur*1.6:0)+it.size*.15,l=it.ln,X=it.x+it.dx;if(f&&f.op<=0)continue;
    for(const [x,y] of [[X-w,l.y-l.asc-w],[X+it.adv+w,l.y-l.asc-w],[X+it.adv+w,l.y+l.desc+w],[X-w,l.y+l.desc+w]]){const p=f?lyApply(f.m,x,y):[x,y];x0=Math.min(x0,p[0]);x1=Math.max(x1,p[0]);y0=Math.min(y0,p[1]);y1=Math.max(y1,p[1])}}
  let gx=Math.max(-x0,x1-L.w),gy=Math.max(-y0,y1-L.h);
  if(c3On(L))gx=Math.min(gx,comp.w),gy=Math.min(gy,comp.h);
  else{const c=[[0,0],[comp.w,0],[comp.w,comp.h],[0,comp.h]].map(p=>worldToLocal(L,...p)),m=Math.max(L.w,L.h)*.02+64; // the comp's corners on the layer
  gx=Math.min(gx,Math.max(0,m+Math.max(-Math.min(...c.map(p=>p[0])),Math.max(...c.map(p=>p[0]))-L.w)));gy=Math.min(gy,Math.max(0,m+Math.max(-Math.min(...c.map(p=>p[1])),Math.max(...c.map(p=>p[1]))-L.h)))}
  return [Math.ceil(gx/32)*32,Math.ceil(gy/32)*32]}
const TX_MAX=Math.min(8192,gl.getParameter(gl.MAX_TEXTURE_SIZE));
// a picture drawn on a 2D canvas becomes the layer's texture, premultiplied (text and vector shapes)
function txPut2D(L,c){gl.activeTexture(gl.TEXTURE0);gl.bindTexture(gl.TEXTURE_2D,L.tex);gl.pixelStorei(gl.UNPACK_PREMULTIPLY_ALPHA_WEBGL,true);gl.texImage2D(gl.TEXTURE_2D,0,gl.RGBA,gl.RGBA,gl.UNSIGNED_BYTE,c);gl.pixelStorei(gl.UNPACK_PREMULTIPLY_ALPHA_WEBGL,false);
  gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_MIN_FILTER,gl.LINEAR);L.txPre=1;L.srcVer=(L.srcVer||0)+1}
// before every paint: lay out, animate and draw the text layers whose picture changed
function txUpdate(zoom,moving){for(const L of layers){if(L.kind!=='Text')continue;const s=txMeasureLayer(L);if(!s.lay||!inTime(L)&&!mskFeeds(L))continue;
    const v=txValues(L),an=txEd&&txEd.L===L?[]:txAnims(L); // while you type the letters stand still
    const pm=lyPM(L),up=Math.max(Math.hypot(pm[0],pm[1]),Math.hypot(pm[2],pm[3]));let k=Math.max(1/64,zoom*(c3On(L)?c3Mag(L):up*Math.max(Math.abs(L.sx),Math.abs(L.sy))));
    if(moving&&s.k&&k/s.k<2&&k/s.k>.4)k=s.k; // the view is zooming: sharp again when it lands
    const sig=JSON.stringify([an.map(e=>e.values),an.some(txaTimed)?[T,L.in,L.out,comp.fps]:0,k,an.length?[L.px,L.py,L.sx,L.sy,L.rot,L.ax,L.ay,comp.w,comp.h]:0]);
    if(sig===s.sig)continue;s.sig=sig;
    if(an.length||s.moved)txAnimate(v,s.lay,an,T,L.in,L.out,comp.fps);s.moved=an.length>0;
    if(!an.length)for(const it of s.lay.items)it.fx=null;
    const [gx,gy]=txReach(L,v,s.lay),W2=L.w+2*gx,H2=L.h+2*gy;s.k=k;k=Math.min(k,TX_MAX/W2,TX_MAX/H2);
    const w=Math.max(1,Math.ceil(W2*k)),h=Math.max(1,Math.ceil(H2*k)),cv2=s.cv;if(cv2.width!==w||cv2.height!==h){cv2.width=w;cv2.height=h}
    const g=cv2.getContext('2d');g.setTransform(1,0,0,1,0,0);g.clearRect(0,0,w,h);txPaint(g,v,s.lay,k,gx,gy);
    L.txg=[w/k/2-L.w/2,h/k/2-L.h/2]; // whole pixels: the texture covers exactly this
    if(L.txg[0]!==gx||L.txg[1]!==gy){g.setTransform(1,0,0,1,0,0);g.clearRect(0,0,w,h);txPaint(g,v,s.lay,k,L.txg[0],L.txg[1])}
    txPut2D(L,cv2);txThumb(L,s,v)}}
// the small picture for the timeline and Properties: the text as it stands, never mid-animation
function txThumb(L,s,v){if(L.nc||s.thumbSig===s.laySig||s.thumbT)return;s.thumbT=setTimeout(()=>{s.thumbT=0;s.thumbSig=s.laySig;const lay=txLayout(txValues(L),false),t=s.thumb;if(!lay)return;for(const o of lay.items)o.dx=0; // at most a few times a second
  const k=Math.min(1,256/Math.max(L.w,L.h));t.width=Math.max(1,Math.round(L.w*k));t.height=Math.max(1,Math.round(L.h*k));txPaint(t.getContext('2d'),txValues(L),lay,k,0,0);L.src=t;if(sel===L)drawThumb(L)},200)}

// ---------- making one ----------
// at: {x,y} in the comp = the click, {x,y,w,h} = a dragged box, null = the middle of the comp
function txNew(at){if(!txHB)txStart.then(()=>{});let made=null;
  lyNew('Text',L=>{const e=newInstance('text');made=L;L.effects=[e];const v=e.values;v.size=Math.max(8,Math.round(comp.h*.1));v.fill=txLast('fill','#FFFFFF');v.font=txLast('font',{...TX_BUILTIN}); // tokens-ok: content colour
    txFillAxes(v);if(!at)v.align='center';if(at&&at.w){v.box='auto';v.box_w=Math.round(at.w);v.box_h=Math.round(at.h)}
    const s=txMeasureLayer(L);if(!s.lay){L.w=1;L.h=v.size*1.2}
    L.ax=L.w/2;L.ay=L.h/2;if(at)[L.px,L.py]=[at.x+L.ax,(at.w?at.y:at.y-L.h/2)+L.ay];else{L.px=comp.w/2;L.py=comp.h/2}});
  if(made)txEdit(made,{fresh:AppHistory.last(),all:true});return made}
const txLast=(k,d)=>{try{const s=JSON.parse(localStorage.getItem('create.proto.textlast')||'{}');return s[k]??d}catch(e){return d}};
const txKeep=(k,v)=>{try{const s=JSON.parse(localStorage.getItem('create.proto.textlast')||'{}');s[k]=v;localStorage.setItem('create.proto.textlast',JSON.stringify(s))}catch(e){}};
// a font that was just picked or loaded: give every axis a value (optical size follows the size)
function txFillAxes(v,over){const F=txFont(v.font);if(!F||F.ps!==v.font.ps)return;for(const a of F.axes){const id='ax_'+a.tag;if(over&&over[a.tag]!==undefined&&a.tag!=='opsz')v[id]=over[a.tag];else if(v[id]===undefined||over)v[id]=a.tag==='opsz'?clamp(v.size,a.min,a.max):a.def}}

// ---------- values: of the whole text, or of the selected words while typing ----------
const txRange=e=>txEd&&txOf(txEd.L)===e&&txEd.b>txEd.a?[txEd.a,txEd.b]:null;
function txGet(e,id){const r=txRange(e);return r&&txSpans(id)?txStyleAt(e.values,r[0])[id]:e.values[id]}
function txPut(e,id,val){const v=e.values,r=txRange(e);
  if(!r||!txSpans(id)){v[id]=val;return}
  if(r[0]<=0&&r[1]>=v.text.length){v[id]=val;v.spans=v.spans.filter(s=>s.k!==id);return} // all of it = the text's own value
  const out=[];for(const s of v.spans){if(s.k!==id||s.b<=r[0]||s.a>=r[1]){out.push(s);continue}if(s.a<r[0])out.push({...s,b:r[0]});if(s.b>r[1])out.push({...s,a:r[1]})}
  if(!eq(val,v[id]))out.push({a:r[0],b:r[1],k:id,v:val});v.spans=out}
function txCtx(e,p){const label=lbl('param.'+p.id);return {p,inst:e,label,get:()=>txGet(e,p.id)??p.default,base:()=>p.default,
  set:v=>{txPut(e,p.id,v);panelRefresh()},begin:()=>{txTyped();pBegin()},commit:()=>{pCommit(label);if(p.id==='fill')txKeep('fill',e.values.fill)},
  change:v=>{txTyped();pChange(label,()=>txPut(e,p.id,v));if(p.id==='fill')txKeep('fill',e.values.fill)},reset:()=>{txTyped();pChange('reset '+label,()=>txPut(e,p.id,JSON.parse(JSON.stringify(p.default))))}}}
function txSetFont(e,font,over){txTyped();const F=txFont(font);pChange('font',()=>{txPut(e,'font',font);if(F&&F.ps===font.ps)for(const a of F.axes)txPut(e,'ax_'+a.tag,a.tag==='opsz'?clamp(txGet(e,'size'),a.min,a.max):over&&over[a.tag]!==undefined?over[a.tag]:a.def)},true);if(!txRange(e))txKeep('font',font)}

// ---------- the Text block in Properties ----------
function txBody(e,box){const L=sel,ps=txTextParams(e),P2=id=>ps.find(p=>p.id===id),v=()=>e.values;
  const row=id=>{const p=P2(id);if(!p)return null;const kg=(p.type==='number'||p.type==='color')?'fx.'+e.uid+'.'+id:null;if(kg)fxKReg(kg,lbl('param.'+id));const c=txCtx(e,p),r=makeRow(lbl('param.'+id),'',[c],{kg});if(id==='font')r.classList.toggle('txmiss',txMissing(txGet(e,'font')));return r};
  const add=(...ids)=>{for(const i of ids){const r=row(i);if(r)box.append(r)}},gap=()=>box.append(el('div','rowgap'));
  add('font');{const c={p:{id:'style',type:'txstyle'},inst:e,label:'Style',get:()=>txStyleName(e),base:()=>txStyleName(e),set(){},begin(){},commit(){},change(){},reset(){}};box.append(makeRow('Style','',[c]))}
  add('size',...ps.filter(p=>p.id.startsWith('ax_')).map(p=>p.id));gap();
  add('fill','stroke_w');if(txGet(e,'stroke_w')>0||animated(L,'fx.'+e.uid+'.stroke_w'))add('stroke','stroke_pos','stroke_join');gap();
  add('align','tracking','line','word','baseline','para','indent');gap();
  add('box');if(v().box!=='point'){add('box_w');if(v().box!=='auto')add('box_h','valign')}gap();
  add('caps','script','kern','liga','feats');
  // rows that come and go with a choice: rebuild when it changes
  const sig=()=>[v().box,txGet(e,'stroke_w')>0,txEd&&txEd.b>txEd.a?1:0].join();let was=sig();live.push(()=>{const s=sig();if(s!==was&&!document.body.classList.contains('scrubbing')&&!document.body.classList.contains('dragging')){was=s;requestAnimationFrame(()=>{if(sel===L)panelBuild()})}})}
// colour: the one picker. A colour can be keyed like a number
CONTROLS.color=ctx=>{const b=el('button','lysw'),w=el('div','pbool');b.setAttribute('aria-label',ctx.label);w.append(b);const update=()=>b.style.setProperty('--sw',ctx.get());
  b.addEventListener('click',()=>{if(!window.CreatePicker)return;const from=ctx.get();ctx.begin();CreatePicker.open({anchor:b,hex:from,title:ctx.label,onChange:h=>ctx.set(h),onClose:ok=>{if(!ok)ctx.set(from);ctx.commit();txRefocus()}})});return {el:w,update}};
const txBtn=(ctx,open)=>{const b=el('button','dd');b.innerHTML='<span></span>'+ICON.chev;b.setAttribute('aria-haspopup','menu');b.setAttribute('aria-label',ctx.label);b.addEventListener('click',()=>open(b));return b};
CONTROLS.txfont=ctx=>{const b=txBtn(ctx,()=>txFontDrop(ctx.inst,b));return {el:b,update:()=>{const f=ctx.get();b.firstChild.textContent=f.family;b.dataset.tip=txMissing(f)?'Font not found on this computer':''}}};
CONTROLS.txstyle=ctx=>{const b=txBtn(ctx,()=>txStyleDrop(ctx.inst,b));return {el:b,update:()=>{b.firstChild.textContent=ctx.get()}}};
CONTROLS.txfeats=ctx=>{const b=txBtn(ctx,()=>{const F=txFont(txGet(ctx.inst,'font')),r=b.getBoundingClientRect(),on=ctx.get();if(!F)return;
    const L2=[...F.feats].filter(t=>TX_FEATS[t]||/^(ss|cv)\d\d$/.test(t)).sort();if(!L2.length)return;
    openMenu(r.left,r.bottom+4,L2.map(t=>({label:TX_FEATS[t]||(t.startsWith('ss')?'Stylistic set ':'Character variant ')+(+t.slice(2)),checked:on.includes(t),action:()=>{ctx.change(on.includes(t)?on.filter(x=>x!==t):[...on,t]);txRefocus()}})),{minWidth:r.width,values:true})});
  return {el:b,update:()=>{const on=ctx.get();b.firstChild.textContent=on.length?on.map(t=>TX_FEATS[t]||t).join(', '):'None'}}};
const TX_FEATS={tnum:'Equal-width numbers',pnum:'Proportional numbers',onum:'Old-style numbers',lnum:'Lining numbers',frac:'Fractions',zero:'Slashed zero',case:'Capital punctuation',dlig:'Rare ligatures',hlig:'Historical ligatures',swsh:'Swashes',salt:'Alternates',titl:'Titling',ordn:'Ordinals',c2sc:'Capitals to small caps'};
// ---------- the searchable list used for fonts, styles and animator values ----------
function txDrop(x,y,w,list,o={}){closeMenu();const box=el('div','menu c-menu ngdrop txdrop');box.style.minWidth=Math.max(200,w||0)+'px';const inp=el('input','ngq');inp.spellcheck=false;inp.placeholder='Search';inp.setAttribute('aria-label',o.label||'Search');const lst=el('div','ngl');box.append(inp,lst);
  let hot=-1,shownL=[],picked=false,tm;const close=()=>{if(!box.isConnected)return;clearTimeout(tm);box.remove();removeEventListener('pointerdown',out,true);removeEventListener('contextmenu',cm,true);if(!picked&&o.cancel)o.cancel();txRefocus()};
  const out=ev=>{if(!box.contains(ev.target))close()},cm=ev=>{if(!box.contains(ev.target)){ev.preventDefault();ev.stopPropagation();close()}};
  const pick=i=>{const q=shownL[i];if(!q)return;picked=true;close();q.run()},mark=(i,show)=>{hot=i;[...lst.children].forEach((c,j)=>c.classList.toggle('hot',j===i));if(show&&lst.children[i])lst.children[i].scrollIntoView({block:'nearest'});clearTimeout(tm);const q=shownL[i];if(q&&q.hover)tm=setTimeout(q.hover,120)};
  const draw=()=>{const q=inp.value.trim(),all=typeof list==='function'?list():list;shownL=q?[...SearchMatch.list(q,all.filter(it=>!it.keep)),...all.filter(it=>it.keep)]:all;lst.innerHTML='';
    shownL.forEach((it,i)=>{const b=el('button','mi'+(it.cur?' cur':''));b.innerHTML='<span></span>';b.firstChild.textContent=it.label;if(it.face)b.firstChild.style.fontFamily=it.face;b.addEventListener('pointermove',()=>{if(hot!==i)mark(i)});b.addEventListener('click',()=>pick(i));lst.append(b)});
    const c=shownL.findIndex(it=>it.cur);hot=q?0:c;if(c>=0&&!q)lst.children[c].scrollIntoView({block:'center'});if(q)mark(0)};
  inp.addEventListener('input',draw);inp.addEventListener('keydown',ev=>{ev.stopPropagation();if(ev.key==='Escape'){ev.preventDefault();close()}else if(ev.key==='Enter'){ev.preventDefault();pick(Math.max(0,hot))}else if(ev.key==='ArrowDown'||ev.key==='ArrowUp'){ev.preventDefault();if(shownL.length)mark((hot+(ev.key==='ArrowDown'?1:-1)+shownL.length)%shownL.length,true)}});
  document.body.append(box);draw();const fit=()=>{box.style.left=clamp(x,8,innerWidth-box.offsetWidth-8)+'px';box.style.top=clamp(y,8,Math.max(8,innerHeight-box.offsetHeight-8))+'px'};fit();inp.focus();setTimeout(()=>{addEventListener('pointerdown',out,true);addEventListener('contextmenu',cm,true)},0);
  return {draw:()=>{if(box.isConnected){draw();fit()}}}}
function txFontDrop(e,b){txTyped();const r=b.getBoundingClientRect(),cur=txGet(e,'font'),was=JSON.stringify(e.values),back=()=>{for(const k in e.values)delete e.values[k];Object.assign(e.values,JSON.parse(was));dirty=true};
  const best=fs=>fs.find(f=>/^(regular|normal|book|roman)$/i.test(f.style))||fs.find(f=>/medium/i.test(f.style))||fs[0];
  const go=async(f,keep)=>{const F=await txLoad(f);if(!F)return false;back();if(keep){const over=txInstAt(F,f.style);txSetFont(e,f,over);return true}
    txPut(e,'font',f);for(const a of F.axes)txPut(e,'ax_'+a.tag,a.tag==='opsz'?clamp(txGet(e,'size'),a.min,a.max):a.def);dirty=true;return true};
  let token=0;const list=()=>{const fam=new Map([[TX_BUILTIN.family,[TX_BUILTIN]]]);for(const F of txFonts.values())if(F.file)fam.set(F.family,[...(fam.get(F.family)||[]),{family:F.family,style:F.style,ps:F.ps}]);
    if(txLocal)for(const [k,fs] of txLocal)if(k!==TX_BUILTIN.family)fam.set(k,fs.map(x=>({family:k,style:x.style,ps:x.ps})));
    return [...[...fam].sort((a,b)=>a[0].localeCompare(b[0])).map(([k,fs])=>({label:k,cur:k===cur.family,face:'"'+k+'"',hover:()=>{const t=++token;txLoad(best(fs)).then(F=>{if(F&&t===token&&document.querySelector('.txdrop'))go(best(fs),false)})},run:()=>{token++;go(best(fs),true).then(ok=>{if(!ok)toast('Could not read '+k)})}})),
      {label:'Load font file…',keep:true,run:()=>{token++;back();txPickFile(e)}}]};
  const d=txDrop(r.left,r.bottom+4,r.width,list,{label:'Search fonts',cancel:()=>{token++;back();panelRefresh()}});if(!txLocal)txLocalFonts(true).then(m=>{if(m)d.draw()})}
const txInstAt=(F,style)=>{const i=F.instances.find(x=>x.name.toLowerCase()===String(style).toLowerCase());return i?i.at:null};
function txPickFile(e){const i=Object.assign(document.createElement('input'),{type:'file',accept:'.ttf,.otf,.ttc'});i.addEventListener('change',async()=>{const f=i.files[0]&&await txLoadFile(i.files[0]);if(f)txSetFont(e,f,null);else if(i.files[0])toast('Could not read this font (use .ttf or .otf)')});i.click()}
// styles: the family's files, or a variable font's own named styles (they set its axes)
function txStyleName(e){const f=txGet(e,'font'),F=txFont(f);if(!F||F.ps!==f.ps||!F.instances.length)return f.style;
  const i=F.instances.find(x=>F.axes.every(a=>a.tag==='opsz'||Math.abs((txGet(e,'ax_'+a.tag)??a.def)-(x.at[a.tag]??a.def))<.01));return i?i.name:'Custom'}
function txStyleDrop(e,b){const f=txGet(e,'font'),F=txFont(f),r=b.getBoundingClientRect();if(!F)return;const now=txStyleName(e);
  const items=F.ps===f.ps&&F.instances.length?F.instances.map(i=>({label:i.name,cur:i.name===now,run:()=>txSetFont(e,f,i.at)})):((txLocal&&txLocal.get(f.family))||[f]).map(x=>({label:x.style,cur:x.ps===f.ps,run:async()=>{const n={family:f.family,style:x.style,ps:x.ps};if(await txLoad(n))txSetFont(e,n,null)}}));
  txDrop(r.left,r.bottom+4,r.width,items,{label:'Search styles'})}
// a colour value row in the timeline shows its swatch
function txTlColor(L,g){const k=fxKG(g),e=k&&fxKInst(L,g),p=e&&fxParams(e).find(x=>x.id===k.pid);if(!p||p.type!=='color')return null;let from=null;
  const c=CONTROLS.color({p,label:KLABEL[g],get:()=>e.values[k.pid],begin:()=>{from=stateOf(L)},set:v=>{e.values[k.pid]=v;dirty=true;panelRefresh()},commit:()=>{if(!from)return;const f0=from;from=null;if(JSON.stringify(f0)===JSON.stringify(stateOf(L)))return;if(keyAt(L,g,T))setKey(L,g,T);pushUndo(L,f0,stateOf(L),KLABEL[g]);tlRender(true)}});
  c.el.addEventListener('pointerdown',ev=>ev.stopPropagation());c.update();tlLive.push(c.update);return c.el}

// ---------- typing in the viewer ----------
let txEd=null; // {L, a, b, fresh, moved, anchor0}: the text being typed in; a..b = the selection
const txTa=el('textarea','txta');txTa.spellcheck=false;txTa.setAttribute('aria-label','Text');document.body.append(txTa);
const txTyped=()=>{if(txEd&&txEd.typing){txEd.typing=false;clearTimeout(txEd.tm);pCommit('typing')}}; // a burst of typing = one undo step
const txRefocus=()=>{if(txEd)setTimeout(()=>{const a=document.activeElement;if(txEd&&!menuEl&&!srch&&!document.querySelector('.txdrop')&&!(a&&a!==txTa&&a.matches('input,textarea')))txTa.focus({preventScroll:true})},0)};
function txEdit(L,o={}){if(txEd&&txEd.L===L)return;if(txEd)txEnd();if(tlLocked(L))return;const e=txOf(L),n=e.values.text.length;
  if(!isSel(L)||sel!==L)selOnly(L);P.selected=e.uid;L.view=e.uid;L.pick=[e.uid];
  txEd={L,a:o.all?0:o.at??n,b:o.all?n:o.at??n,fresh:o.fresh,center:Math.abs(L.ax-L.w/2)<.6&&Math.abs(L.ay-L.h/2)<.6&&!(L.keys&&(L.keys.anchor||L.keys.position))};
  txTool(false);txSync();txTa.focus({preventScroll:true});txTa.setSelectionRange(txEd.a,txEd.b);panelBuild();tlRender(true);dirty=true}
function txSync(){const e=txOf(txEd.L);if(txTa.value!==e.values.text)txTa.value=e.values.text;txTa.setSelectionRange(clamp(txEd.a,0,txTa.value.length),clamp(txEd.b,0,txTa.value.length))}
function txEnd(){if(!txEd)return;txTyped();const s=txEd,L=s.L;txEd=null;txTa.blur();dirty=true;
  if(layers.includes(L)&&!txValues(L).text){ // nothing written: the layer goes; a new one leaves no trace in undo either
    if(s.fresh&&undo.slice(undo.indexOf(s.fresh)+1).every(u=>u.L===L)&&AppHistory.dropTo(s.fresh))afterLayerEdit();
    else{selOnly(L);layersDelete()}return}
  if(s.center&&layers.includes(L)){txMeasureLayer(L);const to=[L.w/2,L.h/2];if(Math.abs(L.ax-to[0])>.01||Math.abs(L.ay-to[1])>.01){const from=stateOf(L);setAnchorKeep(L,...to);
      const last=AppHistory.last();if(last&&last.L===L&&last.label==='typing'&&last.to)last.to={...last.to,...snapT(L)};else pushUndo(L,from,stateOf(L),'typing')}} // the anchor stays in the middle of what was typed
  if(sel===L)panelBuild();tlRender(true)}
const txSelTo=(a,b=a)=>{txEd.a=Math.min(a,b);txEd.b=Math.max(a,b);txEd.back=b<a;txTa.setSelectionRange(txEd.a,txEd.b,b<a?'backward':'forward');txEd.t0=performance.now();dirty=true;panelRefresh()};
document.addEventListener('selectionchange',()=>{if(!txEd||document.activeElement!==txTa)return;const a=txTa.selectionStart,b=txTa.selectionEnd;if(a===txEd.a&&b===txEd.b)return;txEd.a=a;txEd.b=b;txEd.back=txTa.selectionDirection==='backward';txEd.t0=performance.now();dirty=true;panelRefresh()});
txTa.addEventListener('input',()=>{if(!txEd)return;const e=txOf(txEd.L),v=e.values,o=v.text,n=txTa.value;if(o===n)return;
  if(!txEd.typing){txEd.typing=true;sel=txEd.L;pBegin()}
  let p=0;const end=Math.min(txTa.selectionStart,o.length,n.length);while(p<end&&o[p]===n[p])p++;let q=0;while(q<o.length-p&&q<n.length-p&&o[o.length-1-q]===n[n.length-1-q])q++;
  const at=p,del=o.length-p-q,ins=n.length-p-q; // what was typed over: the ranges move along, new letters take the style before them
  v.spans=v.spans.map(s=>({...s,a:s.a>=at+del&&!(s.a===at&&del)?s.a+ins-del:s.a>at?at+ins:s.a,b:s.b>=at+del?s.b+ins-del:s.b>at?at:s.b})).filter(s=>s.b>s.a);
  v.text=n;txEd.a=txTa.selectionStart;txEd.b=txTa.selectionEnd;txEd.t0=performance.now();clearTimeout(txEd.tm);txEd.tm=setTimeout(()=>{txTyped();if(txEd&&sel===txEd.L&&!document.body.classList.contains('scrubbing'))panelBuild()},700);dirty=true});
txTa.addEventListener('keydown',e=>{if(!txEd)return;if(e.ctrlKey&&e.code==='Space')return; // search works while typing
  e.stopPropagation();if(e.isComposing)return;const lay=txSt(txEd.L).lay,stop=()=>e.preventDefault(),k=e.key;
  if(k==='Escape'){stop();txEnd();return}if(k==='Tab'){stop();return}
  if((e.ctrlKey||e.metaKey)&&e.code==='KeyZ'){stop();txTyped();const L=txEd.L;e.shiftKey?AppHistory.redo():AppHistory.undo();if(txEd){if(!layers.includes(L)){txEd=null;txTa.blur()}else{const n=txValues(L).text.length;txEd.a=txEd.b=Math.min(txEd.b,n);sel=L;selSync();txSync()}}dirty=true;return}
  if(!lay)return;const head=txEd.back?txEd.a:txEd.b,tail=txEd.back?txEd.b:txEd.a,go=i=>{stop();txSelTo(e.shiftKey?tail:i,i)};
  if(k==='ArrowUp'||k==='ArrowDown'){const c=txCaret(lay,head),i=lay.lines.indexOf(c.l)+(k==='ArrowUp'?-1:1);go(i<0?0:i>=lay.lines.length?lay.text.length:txIndexAt(lay,c.x,0,lay.lines[i]))}
  else if(!e.ctrlKey&&(k==='Home'||k==='End')){const l=txLineOf(lay,head),last=l.items[l.items.length-1];go(k==='Home'?l.a:last&&(last.nl||l.soft)?last.a:l.b)}});
txTa.addEventListener('blur',()=>{dirty=true});
setInterval(()=>{if(txEd)dirty=true},265); // the caret blinks
addEventListener('pointerup',e=>{if(txEd&&e.target.closest&&e.target.closest('#propsHost'))txRefocus()},true);

// ---------- the T tool, clicks, box edges and Range handles in the viewer ----------
let txToolOn=false,txDragBox=null,txTap={t:0,n:0};
function txTool(on){txToolOn=on;cv.classList.toggle('txtool',on);if(!on)txDragBox=null;dirty=true}
const txLocalAt=(L,ev)=>worldToLocal(L,...worldAt(...dev(ev)));
const txTextAt=(wx,wy)=>{for(let i=layers.length-1;i>=0;i--){const L=layers[i];if(inTime(L)&&!tlLocked(L)&&lyHit(L,wx,wy))return L.kind==='Text'?L:null}return null};
// follow the pointer until release; right-click cancels like every other operation
// while typing only the edges of a text box can be dragged; the other handles are away
const txGiz=g=>g&&txEd&&txEd.L===sel&&!(g.op==='scale'&&txValues(sel).box!=='point')?null:g;
function txFollow(move,end){const mvh=ev=>{move(ev);ev.stopPropagation()},fin=(ok,ev)=>{removeEventListener('pointermove',mvh,true);removeEventListener('pointerup',up,true);opCancel=null;end(ok,ev);dirty=true},up=ev=>{if(ev.button===0)fin(true,ev)};
  addEventListener('pointermove',mvh,true);addEventListener('pointerup',up,true);opCancel=()=>fin(false)}
cv.addEventListener('pointerdown',e=>{if(e.button!==0||mv||e.altKey)return;const take=()=>{e.preventDefault();e.stopImmediatePropagation();cv.classList.remove('over')};
  const [sx,sy]=dev(e),[wx,wy]=worldAt(sx,sy),now=performance.now();txTap=now-txTap.t<400&&Math.hypot(e.clientX-txTap.x,e.clientY-txTap.y)<5?{t:now,n:txTap.n+1,x:e.clientX,y:e.clientY}:{t:now,n:1,x:e.clientX,y:e.clientY};
  const g=!txToolOn&&txGiz(gizmoAt(sx,sy));
  if(sel&&sel.kind==='Text'){
    const h=!txToolOn&&!txEd&&txRangeAt(e);if(h){take();txRangeDrag(h);return}
    if(g&&g.op==='scale'&&txValues(sel).box!=='point'){take();txBoxDrag(sel,g.handle,wx,wy);return}
    if(txEd&&txEd.L===sel&&inside(sel,wx,wy)){take();txPress(e);return}}
  if(txEd&&!g){txEnd();if(!txToolOn&&!hit(wx,wy)){take();return}}
  if(!txToolOn&&txTap.n===2&&(!g||g.op==='anchor')){const c=hit(wx,wy);if(c&&c===sel&&ncIs(c)){take();txTap.n=0;ncEnter(c);return}} // double-click = into the comp
  const L=txTextAt(wx,wy);
  if(txToolOn){take();if(L){txEditAt(L,e);return}
    txDragBox={x0:wx,y0:wy,x1:wx,y1:wy,px:e.clientX,py:e.clientY};
    txFollow(ev=>{const q=worldAt(...dev(ev));if(!txDragBox)return;txDragBox.x1=q[0];txDragBox.y1=q[1];txDragBox.on=txDragBox.on||Math.hypot(ev.clientX-txDragBox.px,ev.clientY-txDragBox.py)>6;dirty=true},
      ok=>{const b=txDragBox;txDragBox=null;if(!ok||!b){return}txNew(b.on?{x:Math.min(b.x0,b.x1),y:Math.min(b.y0,b.y1),w:Math.max(20,Math.abs(b.x1-b.x0)),h:Math.max(20,Math.abs(b.y1-b.y0))}:{x:wx,y:wy})});return}
  if(txTap.n===2&&L&&L===sel&&!g){take();txEditAt(L,e)}},true); // double-click = type in it
function txEditAt(L,e){txMeasureLayer(L);const lay=txSt(L).lay;if(!lay)return;const p=txLocalAt(L,e);txEdit(L,{at:txIndexAt(lay,p[0],p[1])});txTap.n=1;txPress(e)}
function txWord(s,i){for(const w of new Intl.Segmenter(undefined,{granularity:'word'}).segment(s))if(i>=w.index&&i<w.index+w.segment.length)return [w.index,w.index+w.segment.length];return [i,i]}
function txPress(e){const L=txEd.L,lay=txSt(L).lay,at=ev=>{const p=txLocalAt(L,ev);return txIndexAt(txSt(L).lay,p[0],p[1])},i=at(e),n=txTap.n;setTimeout(()=>txTa.focus({preventScroll:true}),0);
  const grow=j=>{if(n===2)return txWord(lay.text,Math.min(j,Math.max(0,lay.text.length-1)));const a=lay.text.lastIndexOf('\n',j-1)+1,b=lay.text.indexOf('\n',j);return [a,b<0?lay.text.length:b]};
  let a0=e.shiftKey?(txEd.back?txEd.b:txEd.a):i,b0=i;if(n>1)[a0,b0]=grow(i);txSelTo(a0,b0);const s0=[a0,b0];
  txFollow(ev=>{const j=at(ev);if(n===1){txSelTo(a0,j);return}const g=grow(j);j<s0[0]?txSelTo(s0[1],g[0]):txSelTo(s0[0],Math.max(s0[1],g[1]))},()=>{})}
// dragging the edge of a text box rewraps the text, the opposite edge stays (S still scales the letters)
function txBoxDrag(L,h,wx,wy){txTyped();const e=txOf(L),from=stateOf(L),fx=[1,0,0,1,.5,0,.5,1][h],fy=[1,1,0,0,1,.5,0,.5][h],ex=[-1,1,1,-1,0,1,0,-1][h],ey=[-1,-1,1,1,-1,0,1,0][h]; // the fixed point and the way the dragged edge goes
  const w0=L.w,h0=L.h,ka=[L.ax/L.w,L.ay/L.h],keep=localToParent(L,fx*w0,fy*h0),p0=worldToLocal(L,wx,wy),frame={...L};document.body.classList.add('scrubbing');
  txFollow(ev=>{const p=worldToLocal(frame,...worldAt(...dev(ev))),v=e.values;if(ex)v.box_w=Math.max(1,Math.round(w0+(p[0]-p0[0])*ex));if(ey){if(v.box==='auto')v.box='fixed';v.box_h=Math.max(1,Math.round(h0+(p[1]-p0[1])*ey))}
      txMeasureLayer(L);L.ax=ka[0]*L.w;L.ay=ka[1]*L.h;const q=localToParent(L,fx*L.w,fy*L.h);L.px+=keep[0]-q[0];L.py+=keep[1]-q[1];dirty=true;panelRefresh()},
    ok=>{document.body.classList.remove('scrubbing');if(ok)pushUndo(L,from,stateOf(L),'text box');else{applyState(L,from);txMeasureLayer(L)}panelBuild()})}
// Range: its start and end stand over the text and can be dragged
function txRangeOf(){const L=sel;if(!L||L.kind!=='Text'||txEd||clean||!inTime(L))return null;const e=L.effects.find(x=>x.uid===P.selected);if(!e||e.effect!=='text_animator'||e.values.timing!=='range'||e.values.order!=='forward')return null;
  const lay=txSt(L).lay;if(!lay)return null;const U=txaUnits(lay,e.values.unit);if(!U.us.length)return null;txaBoxes(U.us);
  const at=q=>{const n=U.us.length,x=clamp((q+(e.values.roffset||0))/100,0,1)*n,i=Math.min(n-1,Math.floor(x)),u=U.us[i],f=x-i,l=u.items[0].ln,l2=u.items[u.items.length-1].ln;return {x:u.x0+(u.x1-u.x0)*f,y0:l.y-l.asc,y1:l2.y+l2.desc}};
  return {L,e,U,at}}
function txRangeAt(ev){const R=txRangeOf();if(!R)return null;const p=worldAt(...dev(ev)),z=shown(performance.now()).zoom;let best=null;
  for(const k of ['end','start']){const q=R.at(R.e.values[k]),a=localToWorld(R.L,q.x,q.y0),b=localToWorld(R.L,q.x,q.y1),dx=b[0]-a[0],dy=b[1]-a[1],t=clamp(((p[0]-a[0])*dx+(p[1]-a[1])*dy)/(dx*dx+dy*dy||1),0,1),d=Math.hypot(p[0]-a[0]-t*dx,p[1]-a[1]-t*dy)*z;if(d<7*dpr&&(!best||d<best.d))best={...R,k,d}}return best}
function txRangeDrag(R){const {L,e,U,k}=R;pBegin();document.body.classList.add('scrubbing');const n=U.us.length,v0=e.values[k];
  txFollow(ev=>{const p=txLocalAt(L,ev);let bi=0,bd=Infinity,f=0;U.us.forEach((u,i)=>{const l=u.items[0].ln,l2=u.items[u.items.length-1].ln,dy=p[1]<l.y-l.asc?l.y-l.asc-p[1]:p[1]>l2.y+l2.desc?p[1]-l2.y-l2.desc:0,dx=p[0]<u.x0?u.x0-p[0]:p[0]>u.x1?p[0]-u.x1:0,d=dy*1e3+dx;if(d<bd){bd=d;bi=i;f=clamp((p[0]-u.x0)/(u.x1-u.x0||1),0,1)}});
      let x=(bi+f)/n*100;if(ev.ctrlKey)x=Math.round(x/100*n)/n*100;e.values[k]=Math.round(clamp(x-(e.values.roffset||0),0,100)*10)/10;panelRefresh();dirty=true},
    ok=>{document.body.classList.remove('scrubbing');if(!ok)e.values[k]=v0;pCommit(lbl('param.'+k))})}
cv.addEventListener('pointermove',e=>{if(e.buttons||mv)return;let c='';
  if(txToolOn)c='text';else if(txEd&&inside(txEd.L,...worldAt(...dev(e)))&&!txGiz(gizmoAt(...dev(e))))c='text';else if(txRangeAt(e))c='ew-resize';cv.classList.toggle('txtool',c==='text');cv.classList.toggle('txrange',c==='ew-resize')},true);
function txOverlay(c,ox,oy){if(!lyReady||sel&&c3NoBox(sel))return;const scr=(L,x,y)=>{const p=localToWorld(L,x,y);return [ox+p[0]*c.zoom,oy+p[1]*c.zoom]},poly=ps=>{oc.beginPath();ps.forEach((p,i)=>i?oc.lineTo(...p):oc.moveTo(...p))};
  if(txDragBox&&txDragBox.on){const b=txDragBox,x=ox+Math.min(b.x0,b.x1)*c.zoom,y=oy+Math.min(b.y0,b.y1)*c.zoom,w=Math.abs(b.x1-b.x0)*c.zoom,h=Math.abs(b.y1-b.y0)*c.zoom;oc.strokeStyle=col.sel;oc.lineWidth=Math.max(1,Math.round(dpr));oc.strokeRect(Math.round(x)+.5,Math.round(y)+.5,Math.round(w),Math.round(h))}
  if(txEd){const L=txEd.L,lay=txSt(L).lay;if(!layers.includes(L)){txEd=null;txTa.blur();return}if(sel!==L){txEnd();return}if(!lay)return;const {a,b}=txEd;
    if(b>a){oc.save();oc.globalAlpha=.35;oc.fillStyle=col.sel;for(const l of lay.lines){if(l.b<=a||l.a>=b)continue;const x0=a<=l.a?l.x:txCaret(lay,a).x,x1=b>=l.b?Math.max(l.x1,l.x+l.size*.15):txCaret(lay,b).x,y0=l.y-l.asc,y1=l.y+l.desc;poly([scr(L,x0,y0),scr(L,x1,y0),scr(L,x1,y1),scr(L,x0,y1)]);oc.fill()}oc.restore()}
    const q=txCaret(lay,txEd.back?a:b),p0=scr(L,q.x,q.y0),p1=scr(L,q.x,q.y1),on=document.activeElement===txTa&&(performance.now()-(txEd.t0||0))%1060<530;
    if(on&&a===b){for(const [w,cc] of [[4,col.halo],[2,col.sel]]){oc.lineWidth=w*dpr;oc.strokeStyle=cc;poly([p0,p1]);oc.stroke()}}
    const r=cv.getBoundingClientRect();txTa.style.left=clamp(r.left+p1[0]/dpr,0,innerWidth-4)+'px';txTa.style.top=clamp(r.top+p1[1]/dpr,0,innerHeight-20)+'px'} // the input method window opens at the caret
  const R=txRangeOf();if(R)for(const k of ['start','end']){const q=R.at(R.e.values[k]),p0=scr(R.L,q.x,q.y0),p1=scr(R.L,q.x,q.y1),d=k==='start'?p0:p1;
    for(const [w,cc] of [[4,col.halo],[2,col.sel]]){oc.lineWidth=w*dpr;oc.strokeStyle=cc;poly([p0,p1]);oc.stroke()}oc.beginPath();oc.arc(d[0],d[1],5*dpr,0,7);oc.fillStyle=col.sel;oc.fill();oc.lineWidth=1.5*dpr;oc.strokeStyle=col.halo;oc.stroke()}}
// a cancelled tool, another layer picked in the timeline, another comp: typing ends
addEventListener('keydown',e=>{if(e.key==='Escape'&&txToolOn&&!txEd){txTool(false);e.stopImmediatePropagation()}},true);
addEventListener('contextmenu',e=>{if(txToolOn&&e.target===cv){e.preventDefault();e.stopImmediatePropagation();txTool(false)}},true);
$('timelineHost')&&$('timelineHost').addEventListener('pointerdown',()=>{if(txEd)txEnd()},true);

// ---------- commands (T is the only key, approved by Magnus 2026-12-21) ----------
COMMANDS.push({id:'text.new',name:'New text',aliases:['text','type','title','words','add','layer','lettering'],panels:['timeline','viewer'],run:()=>txNew(null)},
  {id:'text.tool',name:'Text tool',kbd:'T',aliases:['text','type','write','box'],panels:['viewer','timeline'],run:()=>txTool(true)},
  {id:'text.edit',name:'Edit text',aliases:['text','type','write','change'],panels:['viewer','timeline','properties'],run:()=>{if(sel&&sel.kind==='Text')txEdit(sel,{all:true});else toast('Select a text layer first')}},
  {id:'text.load_font',name:'Load font file…',aliases:['font','ttf','otf','typeface'],panels:['viewer','timeline','properties'],run:()=>{if(sel&&sel.kind==='Text')txPickFile(txOf(sel));else toast('Select a text layer first')}},
  ...[...TXA_VALS.map(x=>[x.id,x.n]),[TXA_AX+'wght','Font weight'],[TXA_AX+'wdth','Font width'],[TXA_AX+'slnt','Font slant']].map(([id,n])=>({id:'text.animate_'+id.replace(':','_'),name:'Animate text: '+n,aliases:['text','animate','animator',n.toLowerCase()],panels:['viewer','timeline','properties'],run:()=>txaCommand(id)})));
KEYMAP.push({verb:'Text',k:'T',code:'KeyT',mods:'',own:true,do:{viewer:'Text tool: click = text, drag = text box',timeline:'Text tool'},run:{viewer:()=>txTool(!txToolOn),timeline:()=>txTool(!txToolOn)}});
txReady=true;
