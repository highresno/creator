// ---------- Text layer 1/3: fonts, shaping and line layout (Magnus 2026-12-21, thread "Add animated text layers") ----------
// HarfBuzz (assets/text/, MIT) shapes the text and gives glyph outlines at any axis value. Everything here is plain data
// in and out: no DOM, no layer. text.js draws it, textanim.js moves it.
// A font in the project = {family, style, ps} (ps = PostScript name). No font file is copied into the project (Magnus:
// "best on everything"): a missing font keeps its name and axis values and is drawn with the built-in one meanwhile.
// The font FILES that were used are cached in this browser (IndexedDB), so a reload shows them before any permission.

const TX_BUILTIN={family:'Google Sans Flex',style:'Regular',ps:'GoogleSansFlex-Regular'};
let txHB=null,txEpoch=0;                 // the library; txEpoch goes up when a font arrives (redraw)
const txFonts=new Map();                 // ps -> {ps,family,state:'load'|'ok'|'missing',face,font,upem,axes,instances,feats,asc,desc,cap}
let txLocal=null;                        // the fonts on this computer: Map family -> [{style,ps,data}] (null = not asked yet)
const txBump=()=>{txEpoch++;dirty=true;if(typeof panelBuild==='function'&&sel&&sel.kind==='Text')panelBuild()};

// ---------- the browser's cache of font files ----------
const txDb=()=>new Promise((ok,no)=>{const r=indexedDB.open('create.fonts',1);r.onupgradeneeded=()=>r.result.createObjectStore('f');r.onsuccess=()=>ok(r.result);r.onerror=()=>no(r.error)});
const txDbDo=(mode,fn)=>txDb().then(db=>new Promise((ok,no)=>{const q=fn(db.transaction('f',mode).objectStore('f'));q.onsuccess=()=>ok(q.result);q.onerror=()=>no(q.error)})).catch(()=>undefined);

// ---------- a font file -> what we need to know about it ----------
function txNamed(face){ // the named instances of a variable font (Thin, Bold ...): fvar has them, HarfBuzz does not list them
  const t=face.referenceTable('fvar');if(!t)return [];const d=new DataView(t.buffer,t.byteOffset,t.byteLength),off=d.getUint16(4),n=d.getUint16(8),as=d.getUint16(10),ni=d.getUint16(12),is=d.getUint16(14);
  const tags=[];for(let i=0;i<n;i++)tags.push(String.fromCharCode(...[0,1,2,3].map(k=>d.getUint8(off+i*as+k))));
  const out=[];for(let i=0;i<ni;i++){const p=off+n*as+i*is,at={};tags.forEach((g,k)=>{at[g]=d.getInt32(p+4+k*4)/65536});out.push({name:txName(face,d.getUint16(p))||'Style '+(i+1),at})}return out}
const txName=(face,id)=>{try{const e=face.listNames().filter(x=>x.nameId===id);const l=(e.find(x=>/^en/.test(x.language))||e[0]);return l?face.getName(id,l.language):''}catch(x){return ''}};
function txMakeFont(ps,family,bytes){
  const face=new txHB.Face(new txHB.Blob(bytes)),font=new txHB.Font(face),ax=face.getAxisInfos(),h=font.hExtents(),u=face.upem;
  const nice={wght:'Weight',wdth:'Width',opsz:'Optical size',slnt:'Slant',ital:'Italic',GRAD:'Grade',ROND:'Roundness'};
  const axes=Object.values(ax).map(a=>({tag:a.tag,min:a.min,def:a.default,max:a.max,name:nice[a.tag]||txName(face,a.nameId)||a.tag}));
  const feats=new Set(face.getTableFeatureTags('GSUB'));
  const f={ps,family:family||txName(face,16)||txName(face,1),state:'ok',face,font,upem:u,axes,instances:axes.length?txNamed(face):[],feats,asc:h.ascender/u,desc:-h.descender/u,cap:0,adv:new Map(),path:new Map()};
  f.cap=(font.getMetricPositionWithFallback(txHB.MetricsTag.CAP_HEIGHT)||.7*u)/u;return f}

// ---------- loading ----------
const txStart=(async()=>{const m=await import(new URL('text/hb.js',document.baseURI).href);txHB=m;
  const b=await (await fetch('text/google-sans-flex.ttf')).arrayBuffer();txFonts.set(TX_BUILTIN.ps,txMakeFont(TX_BUILTIN.ps,TX_BUILTIN.family,b));txBump()})().catch(e=>{console.warn('text engine',e)});
async function txLoad(f){await txStart;if(!txHB||!f)return null;const have=txFonts.get(f.ps);if(have&&have.state==='ok')return have;if(have&&have.wait)return have.wait;
  const rec={ps:f.ps,family:f.family,state:'load'};txFonts.set(f.ps,rec);
  rec.wait=(async()=>{let bytes=await txDbDo('readonly',s=>s.get(f.ps));
    if(!bytes){const loc=await txLocalFonts(false);const e=loc&&(loc.get(f.family)||[]).find(x=>x.ps===f.ps);if(e)try{bytes=await (await e.data.blob()).arrayBuffer();txDbDo('readwrite',s=>s.put(bytes,f.ps))}catch(x){}}
    let r=null;if(bytes)try{r=txMakeFont(f.ps,f.family,bytes)}catch(x){console.warn('font',f.ps,x)}
    txFonts.set(f.ps,r||{ps:f.ps,family:f.family,state:'missing'});txBump();return r})();
  return rec.wait}
// the fonts installed on this computer. The browser asks once; it needs a click, so ask=true only from one.
async function txLocalFonts(ask){if(txLocal)return txLocal;if(!window.queryLocalFonts)return null;
  if(!ask){try{const p=await navigator.permissions.query({name:'local-fonts'});if(p.state!=='granted')return null}catch(e){return null}}
  try{const list=await queryLocalFonts(),m=new Map();for(const d of list){if(!m.has(d.family))m.set(d.family,[]);m.get(d.family).push({style:d.style,ps:d.postscriptName,data:d})}
    if(m.size)txLocal=m;
    for(const [ps,f] of txFonts)if(f.state==='missing')txFonts.delete(ps); // now they may be found
    txBump();return m}catch(e){return null}}
async function txLoadFile(file){await txStart;if(!txHB)return null;const b=await file.arrayBuffer();let f;try{f=txMakeFont('',null,b)}catch(e){return null}
  f.ps=txName(f.face,6)||f.family.replace(/\s/g,'');f.style=txName(f.face,17)||txName(f.face,2)||'Regular';f.file=true;txFonts.set(f.ps,f);txDbDo('readwrite',s=>s.put(b,f.ps));txBump();return {family:f.family,style:f.style,ps:f.ps}}
const txBase=()=>{const f=txFonts.get(TX_BUILTIN.ps);return f&&f.state==='ok'?f:null};
function txFont(f){const r=f&&txFonts.get(f.ps);if(r&&r.state==='ok')return r;if(f&&!r)txLoad(f);return txBase()} // the built-in one stands in
const txMissing=f=>{const r=f&&txFonts.get(f.ps);return !!r&&r.state==='missing'};

// ---------- glyphs at an axis setting ----------
const txAxKey=(F,at)=>{let s='';for(const a of F.axes)s+=(Math.round(clamp(at[a.tag]??a.def,a.min,a.max)*50)/50)+',';return s};
function txVary(F,at,key){if(F.at===key)return;F.at=key;if(F.axes.length)F.font.setVariations(F.axes.map(a=>new txHB.Variation(a.tag,clamp(at[a.tag]??a.def,a.min,a.max))))}
const txTrim=m=>{if(m.size>8000){let n=2000;for(const k of m.keys()){m.delete(k);if(!--n)break}}};
function txAdv(F,gid,at,key){const k=gid+'|'+key;let v=F.adv.get(k);if(v===undefined){txVary(F,at,key);v=F.font.glyphHAdvance(gid)/F.upem;F.adv.set(k,v);txTrim(F.adv)}return v} // em
function txPath(F,gid,at,key){const k=gid+'|'+key;let v=F.path.get(k);if(v===undefined){txVary(F,at,key);v=new Path2D(F.font.glyphToPath(gid));F.path.set(k,v);txTrim(F.path)}return v}

// ---------- shaping: a run of one style -> glyph clusters ----------
const txSeg=new Intl.Segmenter(undefined,{granularity:'grapheme'});
const txGraphemes=s=>[...txSeg.segment(s)].map(x=>x.index);
const txShaped=new Map();
const txMeasure=document.createElement('canvas').getContext('2d');
function txShape(F,s,at,key,feats){const k=F.ps+'|'+key+'|'+feats+'|'+s;let r=txShaped.get(k);if(r)return r;
  txVary(F,at,key);const b=new txHB.Buffer();b.addText(s);b.guessSegmentProperties();
  txHB.shape(F.font,b,feats?feats.split(',').map(x=>{const [t,v]=x.split('=');return new txHB.Feature(t,+v)}):undefined);
  const gi=b.getGlyphInfos(),gp=b.getGlyphPositions(),cl=[];let last=null,x=0;
  gi.forEach((g,i)=>{const p=gp[i];if(!last||last.at!==g.cluster){last={at:g.cluster,gl:[],adv:0,bad:false};cl.push(last)}
    last.gl.push({id:g.codepoint,x:(last.adv*F.upem+p.xOffset)/F.upem,y:p.yOffset/F.upem});last.adv+=p.xAdvance/F.upem;if(!g.codepoint)last.bad=true});
  txShaped.set(k,cl);txTrim(txShaped);return cl}

// ---------- the text object -> items on lines ----------
// style of the character at i: the layer's own values, then the ranges that cover it (spans: {a,b,k,v}, one value each)
function txStyleAt(v,i){let s=v;for(const p of v.spans||[])if(i>=p.a&&i<p.b){if(s===v)s={...v};s[p.k]=p.v}return s}
const txAxesOf=s=>{const o={};for(const k in s)if(k.startsWith('ax_'))o[k.slice(3)]=s[k];return o};
// split = letters move on their own (an animator per character) or are tracked: no ligatures, for the whole layer
function txLayout(v,split,shrink=1){const base=txBase();if(!base)return null;
  const text=v.text||'',items=[],bounds=new Set(txGraphemes(text)),trk=(v.tracking||0)!==0||(v.spans||[]).some(s=>s.k==='tracking'&&s.v)||split;
  // 1. runs of one style inside a paragraph
  const edges=new Set([0,text.length]);for(const s of v.spans||[]){edges.add(clamp(s.a,0,text.length));edges.add(clamp(s.b,0,text.length))}
  for(let i=0;i<text.length;i++)if(text[i]==='\n'){edges.add(i);edges.add(i+1)}
  const es=[...edges].sort((a,b)=>a-b);
  for(let r=0;r<es.length-1;r++){const a=es[r],b=es[r+1],st=txStyleAt(v,a),F=txFont(st.font)||base,size=st.size*shrink;
    if(text[a]==='\n'&&b===a+1){items.push({a,b,nl:true,adv:0,st,F,size,gl:[]});continue}
    const at=txAxesOf(st),key=txAxKey(F,at);
    // capitals: each grapheme on its own, so every shaped character still knows its place in the text
    const gr=txGraphemes(text.slice(a,b)).map((g,i,all)=>[a+g,i+1<all.length?a+all[i+1]:b]);
    const small=st.caps==='small',real=small&&F.feats.has('smcp');let part=null;const parts=[];
    for(const [ga,gb] of gr){let ch=text.slice(ga,gb),k=1;
      if(st.caps==='upper'||(small&&!real)){const up=ch.toLocaleUpperCase();if(small&&up!==ch)k=.78;ch=up}else if(st.caps==='lower')ch=ch.toLocaleLowerCase();
      if(!part||part.k!==k){part={k,s:'',map:[]};parts.push(part)}
      for(let i=0;i<ch.length;i++)part.map.push(ga);part.s+=ch;part.end=gb}
    const fe=[];if(trk||st.liga===false)fe.push('liga=0','clig=0');if(st.kern===false)fe.push('kern=0');if(real)fe.push('smcp=1');for(const t of st.feats||[])if(F.feats.has(t))fe.push(t+'=1');
    const sc=st.script==='super'||st.script==='sub'?.6:1,dy=(st.baseline||0)*shrink+(st.script==='super'?size*.34:st.script==='sub'?-size*.16:0);
    for(const p of parts){const cl=txShape(F,p.s,at,key,fe.join(',')),px=size*sc*p.k,back=cl.length>1&&cl[0].at>cl[cl.length-1].at; // back = right to left
      cl.forEach((c,i)=>{const n=back?cl[i-1]:cl[i+1],ia=p.map[c.at],ib=n?p.map[n.at]:p.end;let q=items[items.length-1];
        if(q&&!q.nl&&q.F===F&&q.a===ia&&q.px===px){for(const g of c.gl)q.gl.push({...g,x:g.x+q.em});q.em+=c.adv;q.b=Math.max(q.b,ib);return} // one visible character = one item
        const it={a:ia,b:ib,gl:c.gl.slice(),em:c.adv,px,dy,st,F,at,key,size,rtl:back,sp:/^\s+$/.test(text.slice(ia,Math.max(ib,ia+1)))};
        if(c.bad){it.sys=text.slice(ia,ib);txMeasure.font='100px '+TX_SYS;it.em=txMeasure.measureText(it.sys).width/100;it.gl=[]} // not in the font (emoji ...): the computer's own font
        items.push(it)})}}
  for(const it of items)if(!it.nl){it.kern=it.sys?0:it.em-it.gl.reduce((s,g)=>s+txAdv(it.F,g.id,it.at,it.key),0);it.trk=(it.st.tracking||0)/1000*it.size;it.adv=it.em*it.px+it.trk+(it.sp?(v.word||0)/100*it.size:0)}
  // 2. lines
  const box=v.box!=='point',bw=box?Math.max(1,v.box_w):Infinity,lines=[];let ln=null,first=true;
  const open=(a,par)=>{ln={a,b:a,items:[],par,ind:par?(v.indent||0)*shrink:0,w:0};lines.push(ln)};open(0,true);
  const can=(p,q)=>p.sp||/[-\u2010\u2013\u2014\/]$/.test(text.slice(p.a,p.b))||/[\u3040-\u30ff\u4e00-\u9fff]/.test(text.slice(p.a,p.b)+text.slice(q.a,q.b));
  for(const it of items){ln.items.push(it);ln.b=it.b;if(it.nl){open(it.b,true);continue}ln.w+=it.adv;
    if(!box||it.sp||ln.w+ln.ind-it.trk<=bw+.01||ln.items.length<2)continue;
    let k=ln.items.length-1;while(k>0&&!can(ln.items[k-1],ln.items[k]))k--;if(k===0)k=ln.items.length-1; // a word wider than the box breaks where it must
    const over=ln.items.splice(k),old=ln;old.b=over[0].a;old.soft=true;open(over[0].a,false);for(const o of over){ln.items.push(o);ln.b=o.b;ln.w+=o.adv}old.w=old.items.reduce((s,o)=>s+o.adv,0)}
  // 3. where each line sits
  const L={items,lines,text,shrink};let y=0;
  lines.forEach((l,i)=>{const src=l.items.length?l.items:[{F:txFont(txStyleAt(v,Math.max(0,l.a-1)).font)||base,size:txStyleAt(v,Math.max(0,l.a-1)).size*shrink}];
    l.asc=Math.max(...src.map(o=>o.F.asc*o.size));l.desc=Math.max(...src.map(o=>o.F.desc*o.size));l.size=Math.max(...src.map(o=>o.size));l.cap=Math.max(...src.map(o=>o.F.cap*o.size));
    y=i?y+l.size*(v.line??120)/100+(l.par?(v.para||0)*shrink:0):l.asc;l.y=y;for(const o of l.items)o.ln=l});
  L.h=y+lines[lines.length-1].desc;L.w=box?bw:Math.max(1,...lines.map(l=>txInk(l)+l.ind));
  if(v.box==='shrink'&&shrink===1){const fits=o=>o.h<=v.box_h&&o.lines.every(l=>txInk(l)+l.ind<=bw+.5);if(!fits(L)){let lo=.02,hi=1,best=L;for(let i=0;i<9;i++){const m=(lo+hi)/2,o=txLayout(v,split,m);if(fits(o)){lo=m;best=o}else hi=m}L.items=best.items;L.lines=best.lines;L.h=best.h;L.shrink=best.shrink}}
  if(shrink!==1)return L;
  L.th=L.h;if(v.box==='fixed'||v.box==='shrink'){const d=v.valign==='middle'?(v.box_h-L.h)/2:v.valign==='bottom'?v.box_h-L.h:0;if(d)for(const l of L.lines)l.y+=d;L.h=Math.max(1,v.box_h)}
  txFlow(v,L);return L}
const TX_SYS='"Segoe UI Emoji","Segoe UI Symbol","Noto Color Emoji",system-ui,sans-serif';
// the inked width: spaces at the end and the last letter's tracking hang outside
function txInk(l){let w=0,n=l.items.length;while(n&&(l.items[n-1].sp||l.items[n-1].nl))n--;for(let i=0;i<n;i++)w+=l.items[i].adv;return n?w-l.items[n-1].trk:0}
// x of every item from its advance (again on every frame where the advances move: line breaks never change)
function txFlow(v,L){const k={left:0,center:.5,right:1,justify:0}[v.align]||0;
  L.lines.forEach((l,i)=>{const w=txInk(l),room=L.w-l.ind-w;let gap=0;
    if(v.align==='justify'&&v.box!=='point'&&l.soft){const n=l.items.filter((o,j)=>o.sp&&l.items.slice(j).some(q=>!q.sp)).length;if(n)gap=room/n}
    let x=l.ind*(1-k)+room*k;l.x=x;for(const o of l.items){o.x=x;x+=o.adv+(o.sp?gap:0);o.x1=x}l.x1=x;l.w=w})}

// ---------- the caret: a place in the text <-> a place on the layer ----------
const txLineOf=(L,i)=>{let r=L.lines[0];for(const l of L.lines)if(l.a<=i)r=l;return r};
function txCaret(L,i){const l=txLineOf(L,i);let x=l.items.length?null:l.x;
  for(const o of l.items){if(o.nl){if(i<=o.a){x=x??o.x;break}continue}if(i>=o.b){x=o.rtl?o.x:o.x+o.adv;continue}if(i>=o.a){const f=(i-o.a)/(o.b-o.a);x=o.rtl?o.x+o.adv*(1-f):o.x+o.adv*f}break}
  return {x:x??l.x,y0:l.y-l.asc,y1:l.y+l.desc,l}}
function txIndexAt(L,x,y,line){let l=line;if(!l){l=L.lines[0];for(const q of L.lines)if(y>=q.y-q.asc-(q===L.lines[0]?1e9:0))l=q}
  let best=l.a,bd=Infinity;const gs=txGraphemes(L.text);gs.push(L.text.length);
  for(const g of gs){if(g<l.a||g>l.b||(l.soft&&g===l.b)||(g===l.b&&l.items.length&&l.items[l.items.length-1].nl))continue;const d=Math.abs(txCaret(L,g).x-x);if(d<bd){bd=d;best=g}}return best}
