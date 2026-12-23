import re,os
HERE=os.path.dirname(os.path.abspath(__file__))
ROOT=os.path.dirname(HERE)
E=os.environ.get
C=open(E('CREATE_CANVAS',os.path.join(ROOT,'vendor','canvas','canvas.html'))).read()
Lf=open(E('CREATE_LAYOUTS',os.path.join(ROOT,'vendor','layouts','index.html'))).read()
def cut(s,a,b): i=s.index(a);j=s.index(b,i);return s[i+len(a):j]
def rep(s,a,b,n=1):
    matches=s.count(a)
    if matches!=n:
        raise ValueError(f"Expected {n} matches, found {matches} for {a[:80]!r}")
    return s.replace(a,b)
# ---------- canvas CSS ----------
ccss=cut(C,'<style>','</style>')
for a,b in [('.chip','.pchip'),('.scrim{','.pscrim{'),('\n.row{','\n.frow{'),('\n.row output','\n.frow output'),('.ghost','.addfx'),('\n.sec{','\n.psec{'),('\n.sec[hidden]','\n.psec[hidden]'),('body.dragging','body.scrubbing')]:
    assert a in ccss,a; ccss=ccss.replace(a,b)
for sel in ['#view{position:fixed;','#overlay{position:fixed;','#hud{position:fixed;','#compbar{position:fixed;','#complabel{position:fixed;','#perf{position:fixed;','#drop{position:fixed;']:
    ccss=rep(ccss,sel,sel.replace('fixed','absolute'))
ccss=rep(ccss,'body.clean>*:not(#view):not(#overlay):not(#toast){visibility:hidden!important}','#viewerHost.clean>*:not(#view):not(#overlay){visibility:hidden!important}')
ccss=ccss.replace('#toast','#vtoast') # the layouts own #toast
ccss=rep(ccss,'.props{position:fixed;right:var(--space-3);top:calc(var(--space-3) + var(--ruler-off, 0px));bottom:var(--space-3);width:var(--panel-w);padding:0;','.props{position:absolute;inset:0;padding:0;')
ccss=rep(ccss,'body.rulers .props{--ruler-off:20px}\n','')
ccss+='''
/* ===== layouts: the canvas and the properties panel are editors that live in areas ===== */
#hold{display:none}
#viewerHost,#propsHost{position:absolute;inset:0;overflow:hidden}
#viewerHost{background:var(--canvas-board)}
.ed-note{display:grid;place-items:center;padding:var(--space-6);text-align:center;color:var(--text-muted);font-size:var(--text-md);line-height:18px}
'''
# ---------- canvas body ----------
cbody=cut(C,'<body>\n','<script>')
cbody=cbody.replace('<div class="row">','<div class="frow">')
cbody=rep(cbody,'<div id="toast" class="glass" role="status">','<div id="vtoast" class="glass" role="status">')
cbody=rep(cbody,'<section class="props c-panel" id="props"','<section class="props" id="props"')
props=cbody[cbody.index('<section class="props"'):cbody.index('</section>')+len('</section>\n')]
cbody=cbody.replace(props,'')
body_level=[]
for pat in [r'<div id="guidemenu".*?</div>\n',r'<div id="vtoast".*?</div>\n',r'<div id="toolbox".*?</div>\n',r'<div id="tip".*?</div>\n']:
    m=re.search(pat,cbody,re.S);assert m,pat;body_level.append(m.group(0));cbody=cbody.replace(m.group(0),'')
hold='<div id="hold">\n<div id="viewerHost">\n'+cbody+'</div>\n<div id="propsHost">\n'+props+'</div>\n</div>\n'+''.join(body_level)
# ---------- canvas JS ----------
cjs=cut(C,'<script>','</script>')
cjs="\n'use strict';"+cjs
for a,b in [("$('toast')","$('vtoast')")]:
    cjs=cjs.replace(a,b)
cjs=rep(cjs,"el('div','scrim')","el('div','pscrim')")
cjs=rep(cjs,"el('button','ghost',","el('button','addfx',")
cjs=cjs.replace("classList.add('dragging')","classList.add('scrubbing')").replace("classList.remove('dragging')","classList.remove('scrubbing')").replace("classList.contains('dragging')","classList.contains('scrubbing')")
# no overlay dock any more: the panel is its own area
i=cjs.index('function setDock(){');j=cjs.index("addEventListener('resize',()=>setDock());")
cjs=cjs[:i]+"function setDock(){DOCK=0} // the properties panel is an area of its own now, it never covers the canvas\n"+cjs[j:]
cjs=rep(cjs,"b.style.transform=`translate(${innerWidth-DOCK-pad-(b.offsetWidth||32)}px,${ru+pad}px)`;","b.style.transform=`translate(${cv.clientWidth-pad-(b.offsetWidth||32)}px,${ru+pad}px)`;")
cjs=rep(cjs,"document.body.classList.toggle('clean',clean)","$('viewerHost').classList.toggle('clean',clean)")
cjs=rep(cjs,"else if(r.right>innerWidth-DOCK-80&&r.right<=innerWidth-DOCK+4&&r.top>60&&r.bottom<innerHeight-60){","else if(el.closest('#compbar')){")
# keys: global ones first, then (Blender) only when the pointer is over the viewer
cjs=rep(cjs,"  if(e.code==='KeyN'&&plain&&!e.shiftKey){e.preventDefault();togglePropsPanel();return}\n","")
cjs=rep(cjs,"  if(e.ctrlKey&&e.code==='KeyR'){","  // Blender: every other key goes to the area under the pointer (undo and redo are global: keymap.js)\n  if(!mv&&!drag&&!overViewer)return;\n  if(e.ctrlKey&&e.code==='KeyR'){")
_g=[l for l in cjs.split('\n') if l.startswith("  if((e.ctrlKey||e.metaKey)&&e.code==='Key") and '!e.altKey' in l or l.startswith("  if(e.code==='Backspace'&&plain") or 'fxFocus&&P.selected' in l]
assert len(_g)==4,_g
for l in _g: cjs=cjs.replace(l+'\n','',1)
cjs=rep(cjs,"  // Tab: hide every overlay","\n".join(_g)+"\n  if(!mv&&!drag&&!overViewer)return;\n  // Tab: hide every overlay")
cjs=rep(cjs,"  {id:'view.properties',kbd:'N',aliases:['panel','sidebar','inspector','properties'],run:()=>togglePropsPanel()},\n","")
cjs=rep(cjs,"function draw(now){\n  requestAnimationFrame(draw);","function draw(now){requestAnimationFrame(draw);paint(now)}\n// paint at once after a resize: setting the canvas size clears it, so waiting for the next frame would flash an empty frame\nfunction paint(now){")
cjs=rep(cjs,"if(fitMode){anim=null;cam=fitRect(0,0,comp.w,comp.h)}dirty=true}","if(fitMode){anim=null;cam=fitRect(0,0,comp.w,comp.h)}dirty=true;paint(performance.now())}")
cjs=rep(cjs,"let DOCK=0;","let DOCK=0,overViewer=false;\n$('viewerHost').addEventListener('pointerenter',()=>{overViewer=true});$('viewerHost').addEventListener('pointerleave',()=>{overViewer=false});")
cjs+="\nwindow.CreateEditors={viewer:document.getElementById('viewerHost'),properties:document.getElementById('propsHost')}; // the layouts script mounts these into areas\n"
# help text
cjs_help_old="    <span><kbd>N</kbd></span><span>Show or hide the properties panel</span>\n"
# ---------- layouts ----------
lcss=cut(Lf,'<style>','</style>')
lcss+="""
/* calm layout feedback (Magnus: swap and outlines were too hard and flashy, they stole focus).
   Previews are a quiet tone and a hairline, never accent; accent stays for the canvas and values. */
.pv{border:var(--hairline) solid var(--border-control);background:color-mix(in srgb,var(--text) 5%,transparent)}
.pvline{background:var(--text-muted);opacity:.6}
.pvl svg{color:var(--text-muted)}
.dv.on::after{background:var(--text-muted)}
.dv:hover::after{opacity:.6}
.corner::after{border-color:var(--text-muted)}
.corner.tl::after{border-width:var(--hairline) 0 0 var(--hairline)}
.corner.tr::after{border-width:var(--hairline) var(--hairline) 0 0}
.corner.bl::after{border-width:0 0 var(--hairline) var(--hairline)}
.corner.br::after{border-width:0 var(--hairline) var(--hairline) 0}
.corner:hover::after{opacity:.6}
.scrim{background:color-mix(in srgb,var(--scrim) 60%,transparent)}
.scrim .arr{width:var(--tile);height:var(--tile);color:var(--text-muted)}
.chip.open{border-color:var(--border-control)}
.ahead .c-iconbtn[aria-pressed=true]{color:var(--text);background:var(--surface-raised);border-color:var(--border-control)}
"""
lbody=cut(Lf,'<body>\n','<script>')
lbody=rep(lbody,'data-tip="Undo layout change (Ctrl+Z)"','data-tip="Undo layout change (Ctrl+Alt+Z)"')
lbody=rep(lbody,'data-tip="Redo (Ctrl+Shift+Z)"','data-tip="Redo layout change (Ctrl+Alt+Shift+Z)"')
ljs=cut(Lf,'<script>','</script>')
i=ljs.index('// tooltips: any [data-tip]');j=ljs.index('/* =====================================================================\n   13. START')
ljs=ljs[:i]+"// tooltips: the canvas script's (one shared look C)\n\n"+ljs[j:]
ljs=rep(ljs,"addEventListener('keydown', e => {\n  if (e.target.matches","addEventListener('keydown', e => {\n  if (e.defaultPrevented) return; // the viewer or properties handled it\n  if (e.target.matches")
ljs=rep(ljs,"if ((e.ctrlKey || e.metaKey) && k === 'z' && !e.shiftKey){","if ((e.ctrlKey || e.metaKey) && e.altKey && k === 'z' && !e.shiftKey){ // Ctrl+Z is the document's; layouts use Ctrl+Alt+Z\n   ")
ljs=rep(ljs,"if ((e.ctrlKey || e.metaKey) && (k === 'y' || (k === 'z' && e.shiftKey))){","if ((e.ctrlKey || e.metaKey) && e.altKey && k === 'z' && e.shiftKey){")
ljs=rep(ljs,"row('Ctrl Z, Ctrl Shift Z', 'undo, redo')","row('Ctrl Alt Z, Ctrl Alt Shift Z', 'undo, redo a layout change')")
ljs=rep(ljs,"function editorView(e){\n","""// the real editors: the canvas and the properties panel are single instances; the first area of that type gets it,
// others show a note. When the area that holds one closes or changes, the next area of that type takes it over.
const HOLD = document.getElementById('hold');
const free = host => !host.isConnected || host.parentElement === HOLD;
function editorView(e){
  if (window.CreateEditors && CreateEditors[e]){
    const host = CreateEditors[e];
    if (free(host)){ const v = h('div', 'ed'); v.append(host); return v; }
    const v = h('div', 'ed ed-note'); v.textContent = 'One ' + edName(e) + ' for now: it is shown in the first ' + edName(e) + ' area.'; v.dataset.wants = e; return v;
  }
""")
ljs=rep(ljs,"  for (const o of ELS.values()) if (o.ed === 'data') fillData(o.body);","""  for (const host of Object.values(window.CreateEditors || {})) if (!host.isConnected) HOLD.append(host); // a closed or changed area hands its editor back
  for (const [k, host] of Object.entries(window.CreateEditors || {})) if (free(host)){
    const o = [...ELS.values()].find(o => o.ed === k); if (o){ o.body.textContent = ''; o.body.append(editorView(k)); } }
  for (const o of ELS.values()) if (o.ed === 'data') fillData(o.body);""")
ljs=rep(ljs,"let S = load();","let S = load();\nconst LS = S; // (the canvas script has its own S in its block)")
# Magnus: only the two editors that exist (no timeline etc. yet)
ljs=rep(ljs,"const EDITORS = ['viewer','timeline','layers','properties','media','scopes','graph','data']; // Shift+F1..F8 in this order","const EDITORS = ['viewer','properties']; // Shift+F1..F2 in this order. Only editors that are built (Magnus): the rest come with their prototypes")
ljs=re.sub(r"  return \[\n    mk\('Edit'.*?\n  \];","""  return [
    mk('Edit', split('x', .76, area('viewer'), area('properties'))),
    mk('Panel left', split('x', .24, area('properties'), area('viewer'))),
    mk('Viewer only', area('viewer')),
  ];""",ljs,count=1,flags=re.S)
ljs=rep(ljs,"const STORE = 'create.layouts.v1';","const STORE = 'create.canvasprops.layouts.v2';")
ljs=ljs.replace("Shift+F1–F8","Shift+F1–F2").replace("Shift F1 – F8","Shift F1 – F2")
def append_canvas_script(script, name):
    with open(os.path.join(HERE, name), encoding='utf-8') as source:
        end = script.rindex('\n}')
        return script[:end] + '\n' + source.read() + '\n' + script[end:]

cjs = append_canvas_script(cjs, 'cliptime.js')
exec(open(__file__.rsplit('/',1)[0]+'/patch_layoutmenu.py' if '/' in __file__ else 'patch_layoutmenu.py').read())
exec(open(os.path.join(HERE,'patch_keys.py')).read())
exec(open(os.path.join(HERE,'patch_media.py')).read())
exec(open(os.path.join(HERE,'patch_tabs.py')).read())
exec(open(os.path.join(HERE,'patch_props.py')).read())
exec(open(os.path.join(HERE,'patch_nodes.py')).read())
exec(open(os.path.join(HERE,'patch_layers.py')).read())
exec(open(os.path.join(HERE,'patch_keymap.py')).read())
exec(open(os.path.join(HERE,'patch_markers.py')).read())
exec(open(os.path.join(HERE,'patch_rguides.py')).read())
exec(open(os.path.join(HERE,'patch_expr.py')).read())
exec(open(os.path.join(HERE,'patch_text.py')).read())
cjs = append_canvas_script(cjs, 'color.js') # profiles, linear blending, the view (Magnus 2026-12-22)
exec(open(os.path.join(HERE,'patch_nest.py')).read())
exec(open(os.path.join(HERE,'patch_tools.py')).read())
exec(open(os.path.join(HERE,'patch_tledit.py')).read())
exec(open(os.path.join(HERE,'patch_vector.py')).read())
exec(open(os.path.join(HERE,'patch_paint.py')).read())
exec(open(os.path.join(HERE,'patch_mask.py')).read())
cjs = append_canvas_script(cjs, 'layergroups.js') # layer groups: N over the timeline (Magnus 2026-12-22)
ccss+='\n'+open(os.path.join(HERE,'layergroups.css')).read()
exec(open(os.path.join(HERE,'patch_space.py')).read())
exec(open(os.path.join(HERE,'patch_follow.py')).read())
exec(open(os.path.join(HERE,'patch_cmdneeds.py')).read())
head=Lf[:Lf.index('<style>')]
head=rep(head,'<title>Create · Layouts v1</title>','<title>Create: canvas + properties</title>\n<link rel="icon" type="image/svg+xml" href="icon/create-small.svg">')
head=re.sub(r'<meta name="claude:search" content="[^"]*">','<meta name="claude:search" content="A dark Blender-style workspace prototype for a video and compositing app. Panels are areas you split, join, swap, dock and float; one area is a WebGL canvas with a photo and a title layer you move, scale and rotate, another is a properties panel with the selected layer\'s transform and effects such as a live Gaussian Blur, added through a search menu.">',head)
out=head+'<style>\n'+lcss+'\n</style>\n<style>\n'+ccss+'\n</style>\n</head>\n<body>\n'+lbody+hold+'<script>'+open(os.path.join(HERE,'history.js'),encoding='utf-8').read()+'</script>\n<script>'+open(os.path.join(HERE,'match.js'),encoding='utf-8').read()+'</script>\n<script>'+open(os.path.join(HERE,'mediastore.js'),encoding='utf-8').read()+'</script>\n<script>'+open(os.path.join(HERE,'colorprofiles.js'),encoding='utf-8').read()+'</script>\n<script>'+open(os.path.join(HERE,'submenu.js'),encoding='utf-8').read()+'</script>\n<script>'+open(os.path.join(HERE,'rename.js'),encoding='utf-8').read()+'</script>\n<script>'+cjs+'</script>\n'+MBJS+'<script>'+ljs+'</script>\n<script>'+open(os.path.join(HERE,'colorpick.js')).read()+'</script>\n</body>\n</html>\n'
# fonts: the VARIABLE Google Sans Flex with its optical-size axis (opsz follows the font size; the static request froze it
# at 18, too tight and thin for 12-13 px UI text) + Google Sans Code with its full weight range
out=out.replace('Google+Sans+Flex:wght@400;500;600&family=Google+Sans+Code:wght@400;500','Google+Sans+Flex:opsz,wght@6..144,300..700&family=Google+Sans+Code:wght@300..800')
open(E('CREATE_OUT',os.path.join(ROOT,'dist','index.html')),'w').write(out)
print(len(out))
