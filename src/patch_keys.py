# RULE (Magnus 2026-12-19): no shortcut unless Magnus agreed to it. Everything not agreed is removed here.
# Kept (agreed or his asked-for Blender/Imagine controls): Ctrl+Space search, Ctrl+Z / Ctrl+Shift+Z, Backspace reset,
# Tab clean view, G/R/S (+X/Y, typed numbers, Enter/Esc), Alt+G/R/S, Ctrl = snap while dragging, Space+drag pan,
# F / F F / Home / Num . framing, Num 1/2/4/8, Ctrl+R rulers, Esc, mouse/wheel canvas navigation, layout mouse gestures.
def drop(s,line):
    assert s.count(line)==1,(s.count(line),line[:70]); return s.replace(line,'')
cjs=rep(cjs,"(e.code==='KeyK'||e.code==='Space')&&!mv","e.code==='Space'&&!mv")
for _l in ["  if((e.ctrlKey||e.metaKey)&&e.code==='KeyI'&&!e.altKey&&!e.shiftKey){e.preventDefault();picker.click();return}\n",
           "  if((e.ctrlKey||e.metaKey)&&e.code==='KeyY'&&!e.altKey){e.preventDefault();doUndo(redo,undo,'to');return}\n",
           "  if((e.code==='KeyX'||e.code==='Delete')&&plain&&!e.shiftKey&&fxFocus&&P.selected){e.preventDefault();removeFx(P.selected);return}\n",
           "  if(e.code==='KeyD'&&e.shiftKey&&plain&&fxFocus&&P.selected){e.preventDefault();duplicateFx(P.selected);return}\n",
           "  if(e.ctrlKey&&e.shiftKey&&e.code==='KeyH'){e.preventDefault();toggleOutlines();return}\n",
           "  if(e.ctrlKey&&e.code==='KeyY'){e.preventDefault();doUndo(redo,undo,'to');return}\n",
           "  if(e.code==='KeyG'&&e.shiftKey&&plain){S.grid=!S.grid;save();syncUI();dirty=true;toast(S.grid?'Pixel grid on':'Pixel grid off');return}\n",
           "  if(e.code==='NumpadAdd'||(e.ctrlKey&&(e.key==='+'||e.key==='='))){e.preventDefault();zoomAt(at[0],at[1],1.25,true);return}\n",
           "  if(e.code==='NumpadSubtract'||(e.ctrlKey&&e.key==='-')){e.preventDefault();zoomAt(at[0],at[1],0.8,true);return}\n",
           "  if(e.code==='KeyO'&&plain){S.outside=!S.outside;save();syncUI();dirty=true;toast(S.outside?'Layers outside the comp shown':'Layers outside the comp hidden');return}\n",
           "  if(e.code==='KeyD'&&plain){S.dots=!S.dots;save();syncUI();dirty=true;return}\n",
           "  if(e.code==='KeyP'&&plain){perfOn=!perfOn;$('perf').classList.toggle('on',perfOn);frames=[];dirty=true;return}\n",
           "  if(overTimeline&&!mv&&!drag){if(tlKey(e,plain))return}\n"]:
    cjs=drop(cjs,_l)
# arrows nudge and Ctrl+Alt+Home: not agreed
cjs=re.sub(r"  if\(e\.code\.startsWith\('Arrow'\)&&!mv&&sel\)\{.*?return\}\n","",cjs,count=1,flags=re.S)
cjs=re.sub(r"  if\(e\.code==='Home'&&e\.ctrlKey&&e\.altKey\)\{.*?\n","",cjs,count=1)
assert "startsWith('Arrow')&&!mv&&sel" not in cjs and "e.code==='Home'&&e.ctrlKey&&e.altKey" not in cjs
# kbd hints shown in search / menus for keys that no longer exist
for a,b in [("{id:'file.import',kbd:'Ctrl I',","{id:'file.import',"),("{id:'view.outlines',kbd:'Ctrl Shift H',","{id:'view.outlines',"),
            ("{id:'view.pixel_grid',kbd:'Shift G',","{id:'view.pixel_grid',"),("{id:'view.dots',kbd:'D',","{id:'view.dots',")]:
    cjs=rep(cjs,a,b)
# layouts: only Esc (cancel/close) stays
i=ljs.index("  const k = e.key.toLowerCase();\n  if ((e.ctrlKey || e.metaKey) && e.altKey && k === 'z' && !e.shiftKey)")
j=ljs.index("  if (e.key === '?'){ help(); return; }\n",i)+len("  if (e.key === '?'){ help(); return; }\n")
ljs=ljs[:i]+"  // no other layout keys: Magnus agrees every shortcut first\n"+ljs[j:]
cjs=rep(cjs,"\n    if(!spaceUsed){const v=(sel&&sel.video)||layers.find(L=>L.video)?.video;if(v)v.paused?v.play():v.pause()}}","}")
# help panel and tooltips: only the keys that exist
_rows=[r'    <span><kbd>Ctrl</kbd><kbd>K</kbd></span>.*?\n',r'    <span><kbd>O</kbd></span>.*?\n',r'    <span><kbd>D</kbd></span><span>Canvas dots.*?\n',
       r'    <span><kbd>Num \+</kbd>.*?\n',r'    <span><kbd>Ctrl</kbd><kbd>Shift</kbd><kbd>H</kbd></span>.*?\n',r'    <span><kbd>Shift</kbd><kbd>G</kbd></span>.*?\n',
       r'    <span><kbd>P</kbd></span>.*?\n',r'    <span><kbd>Space</kbd></span><span>Play.*?\n',r'    <span><kbd>\?</kbd></span>.*?\n',
       r'    <span><kbd>Ctrl Alt Home</kbd></span>.*?\n',r'    <span><kbd>Arrows</kbd></span>.*?\n',r'    <span>[^\n]*<kbd>Del</kbd>[^\n]*\n',r'    <span><kbd>Shift</kbd><kbd>D</kbd></span>.*?\n']
_vb=hold
for _r in _rows:
    _n=len(re.findall(_r,hold)); hold=re.sub(_r,'',hold)
hold=hold.replace('data-tip="Layer outlines (Ctrl+Shift+H)"','data-tip="Layer outlines"').replace('data-tip="Controls and feel settings (?)"','data-tip="Controls and feel settings"').replace('(Ctrl+K)','(Ctrl+Space)')
cjs=cjs.replace("'Add effect (Ctrl+K)'","'Add effect (Ctrl+Space)'")
hold=hold.replace('aria-label="Layer outlines (Ctrl+Shift+H)"','aria-label="Layer outlines"')
ljs=rep(ljs,"b.dataset.tip = on ? edName(e) + ' (Shift+F1–F3)' : edName(e);","b.dataset.tip = edName(e);")
ljs=rep(ljs,"maxB.dataset.tip = 'Restore layout (Ctrl+Alt+Space)'","maxB.dataset.tip = 'Restore layout'")
ljs=rep(ljs,"icon:'save', hint:'Ctrl S', dis:!dirty(l)","icon:'save', dis:!dirty(l)")
ljs=rep(ljs,"b.dataset.tip = dirty(l) ? 'Layout, changed since last save (Ctrl+PageUp/PageDown)' : 'Layout (Ctrl+PageUp/PageDown)';","b.dataset.tip = 'Layout';")
# Magnus 2026-12-19: Space (tap) = play/stop the timeline everywhere; Space held + drag still pans the viewer.
# Alt+Space = maximize / restore the area under the pointer, everywhere.
cjs=rep(cjs,"  if(!mv&&!drag&&!overViewer)return;\n  // Tab: hide","""  if(e.code==='Space'&&e.altKey&&!e.ctrlKey&&!e.metaKey&&!e.shiftKey){e.preventDefault();if(!e.repeat&&window.CreateMaximize)CreateMaximize();return}
  if(e.code==='Space'&&plain&&!e.shiftKey&&!mv){e.preventDefault();if(!e.repeat)play();return} // Space = play/stop; Space-drag panning dropped (Magnus: MMB pans)
  if(!mv&&!drag&&!overViewer)return;
  // Tab: hide""")
cjs=rep(cjs,"  if(e.code==='Space'){spaceDown=false;if(!drag)cv.className='';}","  if(e.code==='Space'){spaceDown=false;if(!drag)cv.className=''}")
cjs=rep(cjs,"  if(e.code==='Space'){e.preventDefault();if(!spaceDown){spaceDown=true;spaceUsed=false;if(!drag)cv.className='grab'}return}","  if(e.code==='Space'){e.preventDefault();return}")
ljs=rep(ljs,"function toggleMax(id){ if (!id) return; MAX = MAX === id ? null : id; render(); }","function toggleMax(id){ if (!id) return; MAX = MAX === id ? null : id; render(); }\nwindow.CreateMaximize = () => toggleMax(MAX || HOT);")
ljs=rep(ljs,"hint:'Ctrl Alt Space', act:() => toggleMax(id)","hint:'Alt Space', act:() => toggleMax(id)")

# Magnus 2026-12-19: I = keyframe. Over a value (Properties row) = key that value; over the viewer = menu Position/Scale/Rotation/Opacity
cjs=rep(cjs,"  if(e.code==='Space'&&e.altKey&&!e.ctrlKey","  if(e.code==='KeyI'&&plain&&!e.shiftKey&&!mv){if(hoverKey){e.preventDefault();hoverKey();return}if(overViewer&&sel){e.preventDefault();keyMenu(lastPtr[0],lastPtr[1]);return}}\n  if(e.code==='Space'&&e.altKey&&!e.ctrlKey")
cjs=rep(cjs,"let DOCK=0,overViewer=false;","let DOCK=0,overViewer=false,lastPtr=[0,0];addEventListener('pointermove',e=>{lastPtr=[e.clientX,e.clientY]},true);")

# Magnus 2026-12-19 (timeline like the canvas): F frames the selection, Home frames all, over the timeline
cjs=rep(cjs,"  if(e.code==='KeyI'&&plain&&!e.shiftKey&&!mv){","  if(!mv&&!drag&&plain&&!e.shiftKey&&e.code==='NumpadDivide'){e.preventDefault();if(!e.repeat)tlSoloToggle();return} // Num / = solo the active layer (Magnus)\n  if(overTimeline&&!mv&&!drag&&plain&&!e.shiftKey&&e.code==='KeyQ'){e.preventDefault();if(!e.repeat)tlPie();return} // Q = tool pie for the panel under the pointer (Magnus)\n  if(!mv&&!drag&&plain&&!e.shiftKey&&(e.code==='KeyX'||e.code==='Delete')&&!(e.target.closest&&e.target.closest('input,textarea,[contenteditable]'))){const at=document.elementFromPoint(lastPtr[0],lastPtr[1]),zone=at&&at.closest('#props,#mediaHost,#timelineHost,#viewerHost'),zid=zone&&zone.id; // X / Delete = GLOBAL delete of what is selected in the panel under the pointer (Magnus)\n    if(zid==='mediaHost'){}else if(zid==='props'){if(P.selected){e.preventDefault();removeFx(P.selected);return}}\n    else if(typeof tlKsel!=='undefined'&&tlKsel.size&&zid!=='viewerHost'){e.preventDefault();tlDeleteKeys();return}\n    else if(selSet.size||sel){e.preventDefault();layersDelete();return}}\n  if(!mv&&!drag&&plain&&!e.shiftKey&&!e.altKey&&e.code==='KeyA'&&typeof setTlTool==='function'){e.preventDefault();if(!e.repeat)setTlTool('select');return} // A = Selection tool everywhere (Magnus 2026-12-20; the audio row lost A)\n  if(overTimeline&&!mv&&!drag&&plain&&!e.shiftKey&&!e.altKey&&e.code==='KeyS'&&typeof tlKsel!=='undefined'&&tlKsel.size){e.preventDefault();if(!e.repeat)tlScaleKeys();return} // S with keys selected = scale them around the playhead (Magnus)\n  if(overTimeline&&!mv&&!drag&&plain&&!e.shiftKey&&!e.altKey&&['KeyP','KeyS','KeyR','KeyT'].includes(e.code)){e.preventDefault();if(!e.repeat)tlShowKey(e.code);return} // over the timeline G/S/R/T show that property on the selected layers (Magnus 2026-12-20)\n  if(overTimeline&&!mv&&!drag&&plain&&!e.shiftKey&&(e.code==='KeyF'||e.code==='Home')){e.preventDefault();if(e.repeat)return;if(e.code==='Home'){tlFit();tlRender(true)}else{const now=performance.now();if(now-(lastF||0)<350){lastF=0;tlFit()}else{lastF=now;tlFrameSel()}}return} // F F = fit, like the viewer\n  if(e.code==='KeyI'&&plain&&!e.shiftKey&&!mv){")
