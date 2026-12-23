# Media Browser editor (Magnus 2026-12-20: "implement it identically as a panel").
# Built from the latest media-browser-v1 source each merge, so the panel stays identical to that prototype.
# Isolation: the browser runs in its own function scope and three shadow roots (panel body, area-header tools,
# popovers on <body>), so its CSS, ids and keys never collide with the canvas/timeline/layouts code.
import json as _json, re as _re
_MB=os.environ.get('CREATE_MB',os.path.join(ROOT,'vendor','media-browser',''))
_s=open(_MB+'src.html').read()
_icons=open(_MB+'icons.js').read().strip()
_d=_json.loads(_icons[len('const ICONS='):-1])
_s=_re.sub(r'__ICON_(\w+)__',lambda m:_d[m.group(1)],_s)
_s=_s.replace('__ICONS__',_icons)
_css=cut(_s,'<style>','</style>')
_body=cut(_s,'<body>\n','<script>')
_js=_s[_s.rindex('<script>')+8:_s.rindex('</script>')]
# --- CSS: no page rules, fill the area, header mirrors #mb's state classes
_css=rep(_css,'html,body{height:100%;overflow:hidden}\n','')
_css=_css.replace('#mb.','#mb:is(*).')  # placeholder, fixed below
_css=_css.replace('#mb:is(*).',':is(#mb,#mbh).')
# the look of sorting (the column headers): rules that must reach into the shadow root, before Media's own
_css=open(os.path.join(HERE,'reorder.css'),encoding='utf-8').read()+_css
_css+="""
/* as an editor in a Create area: the area draws the frame */
#mb{inset:0;border:0;border-radius:0}
#mbh{flex:1;min-width:0;height:100%;padding:0;border:0}
"""
# --- markup: header tools go to the area header (the area's editor chip replaces the "Media" chip); tooltip goes to the popover root
_hs=_body.index('<div class="ahead">');_he=_body.index('<div class="mbody">')
_head=_body[_hs+len('<div class="ahead">'):_he].rstrip()
assert _head.endswith('</div>');_head=_head[:-len('</div>')]
_head=_re.sub(r'^\s*<button class="hb chip"[^\n]*</button>\n','',_head,count=1,flags=_re.M)
_panel=_body[:_hs]+_body[_he:]
_panel=rep(_panel,'<div class="c-tooltip" id="tip"></div>\n','')

# (the type dropdown now lives in the media source itself)
# --- JS
_js=rep(_js,"const $=id=>document.getElementById(id);","const $=id=>R.b.getElementById(id)||R.h.getElementById(id)||R.p.getElementById(id);")
assert _js.count('document.body.appendChild(')==2
_js=_js.replace('document.body.appendChild(','R.p.appendChild(')
_js=rep(_js,"addEventListener('pointerover',e=>{const el=e.target.closest('[data-tip]');","addEventListener('pointerover',e=>{const el=inMB(e.target)&&e.target.closest('[data-tip]');")
_js=rep(_js,"\naddEventListener('keydown',e=>{\n","\nconst mbKeys=e=>{\n")
_js=rep(_js,"\n});\nfunction moveSel(","""
};
// keys reach the browser only while the pointer is over it or you type in it; what it handles stops there.
// Ctrl+Space (search) and Alt+Space (maximize) stay global.
const mbKeyGo=(e,typing)=>{if((e.ctrlKey||e.altKey)&&e.code==='Space')return;mbKeys(e);if(e.defaultPrevented||typing||e.key==='Escape')e.stopPropagation()};
for(const hh of [host,headHost,popHost])hh.addEventListener('keydown',e=>{const x=_ev(e);mbKeyGo(x,x.target.matches('input[type=text],input:not([type]),.rn'))});
window.addEventListener('keydown',e=>{if(overMB&&!inMB(e.composedPath()[0])&&!(e.composedPath()[0]===host||e.composedPath()[0]===headHost||e.composedPath()[0]===popHost))mbKeyGo(_ev(e),false)},true);
function moveSel(""")
_pre="""
const host=document.createElement('div');host.id='mediaHost';
const headHost=document.createElement('div');headHost.id='mediaHead';
const popHost=document.createElement('div');popHost.id='mediaPop';
document.getElementById('hold').append(host,headHost);document.body.append(popHost);
const R={b:host.attachShadow({mode:'open'}),h:headHost.attachShadow({mode:'open'}),p:popHost.attachShadow({mode:'open'})};
const MB_CSS='<link rel="stylesheet" href="shared/tokens.css"><link rel="stylesheet" href="shared/components.css"><style>'+%s+'</style>';
R.b.innerHTML=MB_CSS+%s;
R.h.innerHTML=MB_CSS+'<div class="ahead" id="mbh">'+%s+'</div>';
R.p.innerHTML=MB_CSS+'<div class="c-tooltip" id="tip"></div>';
const inMB=t=>!!t&&!!t.getRootNode&&(t.getRootNode()===R.b||t.getRootNode()===R.h||t.getRootNode()===R.p);
// window listeners see the real element inside the shadow roots (not the retargeted host)
const _wrapped=new WeakMap();
const _ev=e=>new Proxy(e,{get(o,k){if(k==='target')return e.composedPath()[0]||e.target;const v=Reflect.get(o,k,o);return typeof v==='function'?v.bind(o):v}});
const addEventListener=(t,f,o)=>{let w=_wrapped.get(f);if(!w){w=e=>f(_ev(e));_wrapped.set(f,w)}window.addEventListener(t,w,o)};
const removeEventListener=(t,f,o)=>{const w=_wrapped.get(f);if(w)window.removeEventListener(t,w,o)};
// a file dropped on the browser imports into the browser, not into the comp
for(const ev of ['dragover','drop'])host.addEventListener(ev,e=>e.stopPropagation());
for(const ev of ['pointerdown','dblclick','contextmenu'])headHost.addEventListener(ev,e=>e.stopPropagation());
""" % (_json.dumps(_css),_json.dumps(_panel),_json.dumps(_head))
_post="""
// header tools live in the area header, after the editor chip (like the timeline's)
new MutationObserver(()=>{$('mbh').className='ahead '+[...$('mb').classList].join(' ')}).observe($('mb'),{attributes:true,attributeFilter:['class']});
$('mbh').className='ahead '+[...$('mb').classList].join(' ');
(function place(){const a=host.closest('.area'),head=a&&a.querySelector('.ahead');
  document.querySelectorAll('.ahead.mb-head').forEach(h=>{if(h!==head)h.classList.remove('mb-head')});
  if(head){const asp=head.querySelector('.asp');if(headHost.nextElementSibling!==asp)asp.before(headHost);head.classList.add('mb-head')}
  else{const h=document.getElementById('hold');if(headHost.parentElement!==h)h.append(headHost)}
  requestAnimationFrame(place)})();
window.CreateEditors.media=host;
// what the timeline needs to make a clip from a dragged item (drag data: text/x-create-media = ids)
// drag: the timeline draws a ghost where the clips will land, so the drag carries no picture
const MB_NOIMG=new Image();MB_NOIMG.src='data:image/gif;base64,R0lGODlhAQABAIAAAAAAAP///yH5BAEAAAAALAAAAAABAAEAAAIBRAA7';
C.addEventListener('dragstart',e=>{if(!e.dataTransfer.types.includes('text/x-create-media'))return;CreateMedia.drag=[...sel];e.dataTransfer.setDragImage(MB_NOIMG,0,0)});
C.addEventListener('dragend',()=>{CreateMedia.drag=null});
window.CreateMedia=Object.assign(window.CreateMedia||{},{item(id){const i=ITEMS.find(x=>x.id===id);if(!i||i.offline)return null;
  const kind=i.real?i.real.kind:(i.type==='audio'?'audio':'image');const url=i.real?i.real.url:(i.img?SRC(i.img):null);
  return {id:i.id,fid:i.real?.fid,name:i.name,name0:i.name0,orig:i.orig||i.name,type:i.type,kind,url,cp:i.cp,w:i.w,h:i.h,fps:i.fps,audio:!!i.audio||kind==='audio',dur:i.type==='video'||i.type==='sequence'||i.type==='audio'||kind==='video'||kind==='audio'?i.dur:0}},drag:null,
  selected(){return [...sel]},renamePicked(){return renamePicked()},canRename(){return !!renameTarget()},nameKinds(){return delTarget()?.side?['bin']:['media']},colorItems(){return colorItems()},setColor(ids,cp,quiet){setColor(ids,cp,quiet)},pickedBins(){return pickedSide()},canSaveSmart(){return canSaveSmart()},
  list(){return ITEMS.filter(i=>!i.offline).map(i=>({id:i.id,name:i.name,name0:i.name0,orig:i.orig||'',type:i.type,typeLabel:LABELS[i.type],bin:i.bin?binPath(i.bin).join(' '):'',dur:i.dur?fmtDur(i.dur):'',secs:i.dur||0,w:i.w,h:i.h,fps:i.fps}))}});
// search is god (Magnus): the browser's switches are search commands too
window.CreateAddCmds&&CreateAddCmds([
  {id:'media.delete_bin',label:'Media: Delete bin',aliases:['media','delete','remove','bin','folder','smart bin'],run:()=>{const p=pickedSide();if(p.length)delSide(p)}},
  {id:'media.rename',label:'Media: Rename',aliases:['media','rename','name','bin'],run:()=>renamePicked()},
  {id:'media.bins',label:'Media: Bins',aliases:['media','bins','sidebar'],checked:()=>S.side,run:()=>{S.side=!S.side;save();render()}},
  {id:'media.details',label:'Media: Details',aliases:['media','details','info'],checked:()=>S.detail,run:()=>{S.detail=!S.detail;save();render()}},
  {id:'media.grid',label:'Media: Grid',aliases:['media','grid','thumbnails'],checked:()=>S.view==='grid',run:()=>{S.view='grid';save();render()}},
  {id:'media.list',label:'Media: List',aliases:['media','list'],checked:()=>S.view==='list',run:()=>{S.view='list';save();render()}},
  {id:'media.color_profile',label:'Media: Colour profile…',aliases:['media','colour','color','profile','log','s-log3','hdr','input'],run:()=>{const its=colorItems();if(its.length)menu(colorMenu(its),mbPtr.x,mbPtr.y)}},
  {id:'media.save_smart_bin',label:'Media: Save smart bin',aliases:['media','smart','bin','search','filter','update'],run:()=>saveSmart()},
  {id:'media.save_smart_bin_new',label:'Media: Save as new smart bin',aliases:['media','smart','bin','search','filter'],run:()=>saveSmart(true)},
]);
"""
_js=_js.replace("'use strict';","",1)
MBJS='<script>\n(function(){\'use strict\';\n'+_pre+_js+_post+'})();\n</script>\n'
assert MBJS.count('</script>')==1
# main page: host sizes, header spacer hidden while the media tools fill it
ccss+="""
#mediaHost{position:absolute;inset:0}
#mediaHead{flex:1;min-width:0;align-self:stretch;display:flex}
.ahead.mb-head>.asp{display:none}
"""
_k=cjs.rindex('\n}')
cjs=cjs[:_k]+"\nwindow.CreateAddCmds=list=>{for(const c of list){LABELS['cmd.'+c.id]=c.label;COMMANDS.push(c)}};"+cjs[_k:]
ljs=rep(ljs,"const EDITORS = ['viewer','properties','timeline'];","const EDITORS = ['viewer','properties','timeline','media'];")
ljs=ljs.replace("Shift+F1–F3","Shift+F1–F4").replace("Shift F1 – F3","Shift F1 – F4")
ljs=_re.sub(r'  media:"<svg[^\n]*?</svg>", // Folder01Icon','  media:'+_json.dumps('<svg viewBox="0 0 24 24" aria-hidden="true" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">'+_d['FolderLibrary']+'</svg>')+', // FolderLibraryIcon (as the media browser)',ljs,count=1)
assert 'FolderLibraryIcon (as' in ljs

# search: an icon on every command (Magnus), and media items you can carry to the timeline
# (cmdicons.js itself goes in before the timeline: patch_layoutmenu.py)
cjs=rep(cjs,"icon:c.checked&&c.checked()?ICON.check:ICON.terminal,kbd:c.kbd,","...kmCmdLook(c),kbd:c.kbd,")
cjs=rep(cjs,"""    out.push({kind:'command',""","""    out.push({kind:'command',""")
cjs=rep(cjs,"  return out.sort((a,b)=>b.score-a.score).slice(0,full?Infinity:14);","""  if(filter!=='effects'&&full&&window.CreateMedia)for(const m of CreateMedia.list()){const sc=scoreText(full,m.name,['media',m.type,m.typeLabel.toLowerCase(),m.orig.toLowerCase(),...m.bin.toLowerCase().split(' ').filter(Boolean)]);if(!sc.s)continue;
    out.push({kind:'media',id:m.id,name:m.name,icon:cmdIcon('media.'+m.type),caption:'Media · '+m.typeLabel+(m.dur?' · '+m.dur:''),run:()=>tlCarry([m.id]),score:sc.s-5})}
  return out.sort((a,b)=>b.score-a.score).slice(0,full?Infinity:14);""")
cjs=rep(cjs,"<span class=\"t\"><b></b><small></small></span>${it.kbd?","<span class=\"t\"><b></b><small></small></span>${it.on?`<span class=\"son\">${ICON.check}</span>`:''}${it.kbd?")
cjs=rep(cjs,"const b=el('button','si'+(i===srch.i?' hi':'')+(it.disabled?' dis':''));","const b=el('button','si'+(i===srch.i?' hi':'')+(it.disabled?' dis':'')+(it.on?' on':'')+(it.open?' open':''));")
cjs=rep(cjs,"if(it.kind==='command'){it.run();return}","if(it.kind==='command'||it.kind==='media'){it.run();return}")
cjs=rep(cjs,"if(sel&&it&&!it.disabled&&it.kind!=='command')","if(sel&&it&&!it.disabled&&it.kind!=='command'&&it.kind!=='media')")
ccss+="""
.si .ico svg{width:var(--icon);height:var(--icon);fill:none;stroke:currentColor;stroke-width:var(--icon-stroke);stroke-linecap:round;stroke-linejoin:round}
.si.on .ico,.si.open .ico,.si.open .t b{color:var(--accent)} /* open = already showing (Magnus: chosen is purple text, no check mark) */
.si .son{display:grid;color:var(--accent)}
.si .son svg{width:var(--icon);height:var(--icon)}
"""
# the comp's file-drop overlay is for files from the desktop only, not for media dragged inside the app
cjs=rep(cjs,"addEventListener('dragenter',e=>{e.preventDefault();depth++;$('drop').classList.add('on')});\naddEventListener('dragleave',()=>{if(--depth<=0)","addEventListener('dragenter',e=>{if(!e.dataTransfer.types.includes('Files'))return;e.preventDefault();depth++;$('drop').classList.add('on')});\naddEventListener('dragleave',e=>{if(!e.dataTransfer.types.includes('Files'))return;if(--depth<=0)")

# viewer header (Magnus): view buttons live in the area header, not on the canvas
cjs=rep(cjs,"  b.style.transform=`translate(${cv.clientWidth-pad-(b.offsetWidth||32)}px,${ru+pad}px)`;","")
cjs=rep(cjs,"  else if(el.closest('#compbar')){x=r.left-tw-g;y=r.top+(r.height-th)/2} // view-button column: to the left\n","")
cjs=rep(cjs,"m.style.transform=`translate(${Math.max(8,r.left-m.offsetWidth-6)}px,${Math.max(8,Math.min(r.top,innerHeight-m.offsetHeight-8))}px)`;","m.style.transform=`translate(${Math.max(8,r.right-m.offsetWidth)}px,${r.bottom+4}px)`; // under the header button")

# the project survives a reload (Magnus): every layer gets a recipe for its picture (srcRef), persist.js saves and restores
cjs=rep(cjs,"  evalAll();go()};","  if(projRestore(go))return;\n  evalAll();go()};")
cjs=rep(cjs,"      importLayer({w:b.width,h:b.height},()=>addLayer(f.name,b,b.width,b.height,(comp.w-b.width)/2,(comp.h-b.height)/2));toast(`${f.name} added`)}","      importLayer({w:b.width,h:b.height},()=>addLayer(f.name,b,b.width,b.height,(comp.w-b.width)/2,(comp.h-b.height)/2));projKeep(sel,'image',url,fid);toast(`${f.name} added`)}")
cjs=rep(cjs,"(comp.w-w)/2,(comp.h-h)/2,v));v.loop=false;","(comp.w-w)/2,(comp.h-h)/2,v));projKeep(sel,'video',url,fid);v.loop=false;")
cjs=rep(cjs,"  const url=URL.createObjectURL(f);\n  if(f.type.startsWith('video/')){","  const fid=MediaFiles.keep(f),url=MediaFiles.url({fid});\n  if(f.type.startsWith('video/')){")
# G over the timeline moves what is selected: keys if any are picked, else the clips (Magnus 2026-12-20; P/S/R/T/A show rows)
cjs=rep(cjs,"  if(!mv&&!drag&&!overViewer)return;\n  // Tab: hide","  if(overTimeline&&!mv&&!drag&&plain&&!e.shiftKey&&e.code==='KeyG'){e.preventDefault();if(!e.repeat)tlGrab();return}\n  if(!mv&&!drag&&!overViewer)return;\n  // Tab: hide")

cjs=rep(cjs,"  if(u.struct){layers.length=0;layers.push(...u.struct[key])}","  if(u.struct){for(const layer of layers)layer.video?.pause();layers.length=0;layers.push(...u.struct[key])}\n  vidSync();\n  if(u.trk&&typeof tlTrk==='object'){for(const k in tlTrk)delete tlTrk[k];Object.assign(tlTrk,JSON.parse(u.trk[key]))} // track names, colours, switches")

# rotation like AE (Magnus): whole turns as a counter, "1x +45" = 405 degrees, everywhere a rotation number shows or is typed
cjs=rep(cjs,"const fmtNum=(v,p)=>{const r=+v.toFixed(p.decimals);return Number.isInteger(r)?String(r):r.toFixed(p.decimals)};",
"const fmtNum0=(v,p)=>{const r=+v.toFixed(p.decimals);return Number.isInteger(r)?String(r):r.toFixed(p.decimals)};\nconst fmtNum=(v,p)=>{if(p&&p.id==='rotation'){v=+(+v).toFixed(p.decimals);const n=Math.trunc(v/360),d=+(v-n*360).toFixed(p.decimals);return n+'x '+(d<0||Object.is(d,-0)?'':'+')+fmtNum0(d,p)}return fmtNum0(v,p)};\nconst parseTurns=s=>{const m=String(s).replace(',','.').match(/^\\s*([+-]?\\d+(?:\\.\\d+)?)\\s*x\\s*(?:([+-]?)\\s*(\\d+(?:\\.\\d+)?))?\\s*$/i);return m?(+m[1])*360+(m[2]==='-'?-1:1)*(+(m[3]||0)):null}; // \"2x -45\" -> 675")
cjs=rep(cjs,"if(ok){let s2=inp.value.replace(/px|%|°/gi,'').replace(',','.').trim();if(/^[+*/]/.test(s2))s2=ctx.get()+s2;",
"if(ok){let s2=inp.value.replace(/px|%|°/gi,'').replace(',','.').trim();const tn=p.id==='rotation'?parseTurns(s2):null;if(tn!=null)s2=String(tn);else if(/^[+*/]/.test(s2))s2=ctx.get()+s2;")

# audio (Magnus): Volume is a keyable property (dB) of every layer with sound; audio-only layers never show in the viewer
cjs=rep(cjs,"const KGROUPS={opacity:['op'],position:['px','py'],scale:['sx','sy'],rotation:['rot'],anchor:['ax','ay']};","const KGROUPS={opacity:['op'],position:['px','py'],scale:['sx','sy'],rotation:['rot'],anchor:['ax','ay'],volume:['vol']};")
cjs=rep(cjs,"const KLABEL={opacity:'Opacity',position:'Position',scale:'Scale',rotation:'Rotation',anchor:'Anchor'};","const KLABEL={opacity:'Opacity',position:'Position',scale:'Scale',rotation:'Rotation',anchor:'Anchor',volume:'Volume'};")
cjs=rep(cjs,"const a=L.keys[g]=L.keys[g]||[],v={};for(const p of KGROUPS[g])v[p]=L[p];","const a=L.keys[g]=L.keys[g]||[],v={};for(const p of KGROUPS[g])v[p]=L[p]??0;")
cjs=rep(cjs,"rot:L.rot,op:L.op,blend:L.blend,","rot:L.rot,op:L.op,vol:L.vol,blend:L.blend,")
cjs=rep(cjs,"  if(!sel||clean)return null; // clean view: what you can't see can't be grabbed","  if(!sel||clean||sel.audioOnly)return null; // clean view: what you can't see can't be grabbed; sound has no place in the picture")
cjs=rep(cjs,"  for(const L of selSet)if(L!==sel){oc.strokeStyle=col.sel;poly(L)}","  for(const L of selSet)if(L!==sel&&!L.audioOnly){oc.strokeStyle=col.sel;poly(L)}")
cjs=rep(cjs,"  if(sel){\n    drawGizmoPro(","  if(sel&&!sel.audioOnly){\n    drawGizmoPro(")

# names (Magnus): a layer from the media browser shows its Media name (set in the browser, global) and its Source name
# (the file) in Properties. The layer name follows the media name until the layer itself is renamed (F2, or double-click
# the name in Properties): then it is the layer's own.
cjs=rep(cjs,"  $('layerName').textContent=sel.name;$('layerSub').textContent=`${sel.kind} · ${sel.w} × ${sel.h}`;drawThumb(sel);","""  $('layerName').textContent=sel.name;$('layerSub').textContent=`${sel.kind} · ${sel.w} × ${sel.h}`;drawThumb(sel);
  {const m=sel.mid&&window.CreateMedia&&typeof CreateMedia.item==='function'?CreateMedia.item(sel.mid):null; // Media + Source name under the layer name, kind + size last, values right-aligned (Magnus)
    const L=sel;lnRows([[null,L.name,null,['layer',L.uid],null,m&&m.name!==L.name?[m.name,['media',L.mid]]:null],[L.kind,`${L.w} × ${L.h}`]])}""")

cjs=rep(cjs,"$('layerSub').textContent=`Comp · ${layers.length} layers`;","lnRows([[null,comp.name,null,['comp','@']],['Layers',`${layers.length}`]]);")
cjs=rep(cjs,"\nfunction panelBuild(){","\nfunction lnRows(rows){const ln=$('layerName').parentNode;$('layerSub').hidden=true;for(const x of ln.querySelectorAll('.srcname'))x.remove(); // label left, value right (Magnus)\n  for(const [k,v0,tip,edit,ctrl,sub] of rows){const r=el('div','srcname'+(rows[0][0]===k?' main':'')+(sub?' hassub':'')),a=el('span'),b=el('span','v'+(edit?' edit':''));a.textContent=k;{const t=el('bdi','lnt');t.textContent=v0;if(edit)InlineName.mark(t,...edit);b.append(t)}if(tip)b.dataset.tip=tip+': '+v0;\n    if(sub){const s1=el('span','lnsub');s1.textContent=k==null?sub[0]:'· '+sub[0];InlineName.mark(s1,...sub[1]);b.append(s1)} // Media row (Magnus): file name, then the media name small and grey, cut with … when space runs out; every name here is renamed in place (rename.js)\n    if(ctrl)r.addEventListener('click',e=>{if(e.ctrlKey||e.metaKey){e.preventDefault();e.stopPropagation();ctrl()}});\n    if(k==null){r.classList.add('ttl');r.append(b)}else r.append(a,b);ln.append(r)}} // k null = title row: the name itself, left (Magnus)\nfunction panelBuild(){")

# keys (Magnus 2026-12-20): Tab in ANY panel maximizes it, Tab again goes back to the layout; the viewer's
# "hide all overlays" moved from Tab to N (over the viewer)
cjs=rep(cjs,"  if(e.code==='Space'&&e.altKey&&!e.ctrlKey&&!e.metaKey&&!e.shiftKey){e.preventDefault();if(!e.repeat&&window.CreateMaximize)CreateMaximize();return}",
"  if(e.code==='Tab'&&plain&&!e.shiftKey&&!mv&&!drag){e.preventDefault();if(!e.repeat&&window.CreateMaximize)CreateMaximize();return} // Tab = maximize the panel under the pointer / back to the layout\n  if(e.code==='Space'&&e.altKey&&!e.ctrlKey&&!e.metaKey&&!e.shiftKey){e.preventDefault();if(!e.repeat&&window.CreateMaximize)CreateMaximize();return}")
cjs=rep(cjs,"  if(e.code==='Tab'&&plain&&!e.shiftKey){e.preventDefault();if(e.repeat)return;clean=!clean;$('viewerHost').classList.toggle('clean',clean);\n    tipHide();closeMenu();closeSearch();dirty=true;resize();setDock();return}",
"  if(e.code==='KeyN'&&plain&&!e.shiftKey){e.preventDefault();if(!e.repeat)cleanToggle();return} // N over the viewer: hide every overlay (was Tab)")
cjs=rep(cjs,"let clean=false;","let clean=false;function cleanToggle(){clean=!clean;$('viewerHost').classList.toggle('clean',clean);tipHide();closeMenu();closeSearch();dirty=true;resize();setDock()}")
cjs=rep(cjs,"{id:'view.clean',name:'Clean view',kbd:'Tab',aliases:['clean','hide','overlays','fullscreen','presentation'],run:()=>dispatchEvent(new KeyboardEvent('keydown',{code:'Tab',key:'Tab'}))},",
"{id:'view.clean',name:'Clean view',kbd:'N',aliases:['clean','clean view','preview','hide','overlays','outlines','handles','guides','gizmo','fullscreen','presentation'],checked:()=>clean,run:()=>cleanToggle()},{id:'area.maximize',name:'Maximize panel',kbd:'Tab',aliases:['maximize','fullscreen','zoom panel','area','restore'],run:()=>window.CreateMaximize&&CreateMaximize()},")
