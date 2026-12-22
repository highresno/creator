# Magnus: layouts = one small menu button (like an area's editor chip), not a full-width tab row; tabs always on
lbody=rep(lbody,'  <button class="c-iconbtn" id="newL" aria-label="New layout" data-tip="New layout: copy of this one"></button>\n','')
lbody=re.sub(r'  <span class="vsep"></span>\n  <span class="lbl" data-tip="Tabs inside an area.*?</button></span>\n','',lbody,count=1,flags=re.S)
assert 'tabSw' not in lbody
ljs=rep(ljs,"let S = load();","let S = load();\nS.tabs = false; // Magnus: no tabs in areas (the header space is for other things)")
i=ljs.index("function renderTop(){");j=ljs.index("function switchLayout(")
ljs=ljs[:i]+r"""function renderTop(){ // Magnus 2026-12-21: layouts as a row of tabs along the top bar (Blender workspaces), so they get used
  ltabs.textContent = '';
  S.layouts.forEach((l, k) => { const on = k === S.active, b = h('button', 'ltab' + (on ? ' cur' : '')); b.dataset.k = k; b.setAttribute('role', 'tab'); b.setAttribute('aria-selected', String(on));
    { const sp = h('span'); sp.textContent = l.name; InlineName.mark(sp, 'layout', k); b.append(sp); if (dirty(l)) b.insertAdjacentHTML('beforeend', '<i class="dirty"></i>'); }
    b.addEventListener('pointerdown', ev => { if (typeof sortDrag === 'function' && !ev.target.closest('.c-rename')) sortDrag(ev, {axis:'x', key:k, // drag a layout tab sideways = its place in the row (Magnus 2026-12-22)
      items:() => [...ltabs.querySelectorAll('.ltab:not(.lmore)')].map(t => ({key:+t.dataset.k, els:[t]})),
      drop:order => { const cur = S.layouts[S.active]; S.layouts = order.map(i => S.layouts[i]); S.active = S.layouts.indexOf(cur); persist(); render(); }}); });
    ltabs.append(b); });
  const b = h('button', 'ltab lmore'); b.innerHTML = ICON.chev; b.setAttribute('aria-haspopup', 'menu'); b.setAttribute('aria-label', 'Layouts'); b.dataset.tip = 'Layouts';
  ltabs.append(b);
  const l = curL();
  document.getElementById('saveB').setAttribute('aria-pressed', dirty(l));
  const st = stack();
  document.getElementById('undoB').style.opacity = st.u.length ? 1 : .4;
  document.getElementById('redoB').style.opacity = st.r.length ? 1 : .4;
}
function layoutMenu(btn){ // reference: Magnus's Imagine layout menu (preview, name, Edited, editors; then actions)
  const i = S.active, l = curL(), r = btn.getBoundingClientRect();
  menu([ // the layouts themselves are the tabs (Magnus): the menu holds only the actions
    {label:'Save changes to “' + l.name + '”', icon:'save', hint:'Ctrl S', dis:!dirty(l), act:() => saveLayout(i)},
    {label:'Revert to saved', icon:'reset', dis:!dirty(l), act:() => commit('revert layout', () => { l.live = JSON.parse(l.saved); })},
    {label:'Save as new layout…', icon:'plus', act:() => dupLayout(i)},
    {sep:true},
    {label:'Rename…', icon:'edit', act:() => InlineName.open('layout', i)},
    {label:'Delete…', icon:'del', danger:true, dis:S.layouts.length < 2, act:() => { S.layouts.splice(i, 1); S.active = Math.min(S.active, S.layouts.length - 1); persist(); render(); toast('Deleted ' + l.name); }},
  ], {x:r.left, y:r.bottom + 4}, btn);
}
// one row per layout: a small map of its areas, the name (+ Edited), and the editors it holds
function layoutRow(l, on){
  const b = h('button', 'c-menuitem lrow' + (on ? ' on' : '')), pv = h('span', 'lmap'), eds = [];
  const walk = (n, x, y, w, hh) => { if (n.tabs){ const a = h('i'); a.style.cssText = `left:${x}%;top:${y}%;width:${w}%;height:${hh}%`; if (n.tabs[n.ti] === 'viewer') a.className = 'v'; pv.append(a); for (const e of n.tabs) if (!eds.includes(e)) eds.push(e); return; }
    if (n.dir === 'x'){ walk(n.a, x, y, w * n.r, hh); walk(n.b, x + w * n.r, y, w * (1 - n.r), hh); } else { walk(n.a, x, y, w, hh * n.r); walk(n.b, x, y + hh * n.r, w, hh * (1 - n.r)); } };
  walk(l.live.root, 0, 0, 100, 100);
  const t = h('span', 'ltxt'), nm = h('b'); nm.textContent = l.name; t.append(nm);
  if (dirty(l)){ const e = h('em'); e.textContent = 'Edited'; nm.append(e); }
  const sub = h('small'); const names = eds.map(edName); sub.textContent = names.slice(0, 3).join(', ') + (names.length > 3 ? ' +' + (names.length - 3) : ''); t.append(sub);
  b.append(pv, t); // the current one = accent name, no check mark (Magnus)
  return b;
}
"""+ljs[j:]
i=ljs.index("ltabs.addEventListener('click'");j=ljs.index("function dupLayout(")
ljs=ljs[:i]+"""ltabs.addEventListener('click', e => { const b = e.target.closest('.ltab'); if (!b) return; if (b.classList.contains('lmore')){ layoutMenu(b); return; } const k = +b.dataset.k; if (k !== S.active) switchLayout(k); });
InlineName.kind('layout', {obj:k => S.layouts[k], get:k => S.layouts[k]?.name ?? null, set:(k, v) => { S.layouts[k].name = v; persist(); renderTop(); }}); // double-click a tab's name = rename it right there (rename.js)
ltabs.addEventListener('contextmenu', e => { const b = e.target.closest('.ltab:not(.lmore)'); if (!b) return; e.preventDefault(); const k = +b.dataset.k; if (k !== S.active) switchLayout(k); layoutMenu(ltabs.querySelector('.ltab.cur') || b); }); // right-click a tab = the layout menu
"""+ljs[j:]
ljs=rep(ljs,"document.getElementById('newL').addEventListener('click', () => dupLayout(S.active));\n","")
ljs=re.sub(r"document.getElementById\('tabSw'\).addEventListener\('click'.*?\n","",ljs,count=1)
ljs=rep(ljs,"[['newL', 'plus'], ","[")
assert 'tabSw' not in ljs and 'newL' not in ljs, [x for x in ('tabSw','newL') if x in ljs]
lcss+="""
.lrow{height:auto;padding:var(--space-2);gap:var(--space-3)}
.lrow.on{background:var(--accent-tint)}
.lrow.on .ltxt b{color:var(--accent)}
.lmap{position:relative;width:calc(var(--tile) * 1.75);height:var(--tile);flex:none;border-radius:var(--radius-control);background:var(--bg);border:var(--hairline) solid var(--border-control)}
.lrow.on .lmap{border-color:var(--accent-edge)}
.lmap i{position:absolute;box-sizing:border-box;border:var(--hairline) solid var(--bg);background:var(--surface-raised);border-radius:var(--radius-key)}
.lmap i.v{background:var(--surface)}
.ltxt{display:flex;flex-direction:column;align-items:flex-start;gap:2px;min-width:0}
.ltxt b{font-weight:500;color:var(--text);display:flex;gap:var(--space-2);align-items:baseline}
.ltxt em{font-style:normal;font-size:var(--text-xs);color:var(--accent)}
.ltxt small{font-size:var(--text-xs);color:var(--text-muted)}
.ltabs{overflow:visible}
.ltabs{display:flex;flex:none;align-items:center;gap:2px;padding-left:var(--space-2);border-left:var(--hairline) solid var(--border)}
.ltab{height:var(--control-h);padding:0 var(--space-3);display:flex;align-items:center;gap:var(--space-2);border:0;border-radius:var(--radius-control);background:none;color:var(--text-muted);font:400 var(--text-md)/1 var(--font-sans);white-space:nowrap;cursor:pointer}
.ltab:hover{color:var(--text);background:var(--surface-raised)}
.ltab.cur{color:var(--text);background:var(--surface-raised)}
.ltab.lmore{padding:0 var(--space-1)}
.ltab.lmore svg{width:var(--icon);height:var(--icon)}
.ltab .dirty{width:6px;height:6px;border-radius:50%;background:var(--text-muted);flex:none}
"""
# own pointer shapes everywhere (Magnus: system resize/hand cursors look pixelated): cursor:kw -> var(--cur-kw, kw), set by the canvas script
for _k in ['col-resize','row-resize','ew-resize','ns-resize','nwse-resize','nesw-resize','grabbing','grab','crosshair']:
    lcss=re.sub(r'cursor:'+_k+r'(?=[;}!\s])','cursor:var(--cur-'+_k+','+_k+')',lcss)
    ccss=re.sub(r'cursor:'+_k+r'(?=[;}!\s])','cursor:var(--cur-'+_k+','+_k+')',ccss)
# RULE (Magnus): no helper text anywhere. Only he uses the app; explanations take usable space.
# No status/hint bar, no area size readouts, previews show only their short label (no sub-line).
lcss+="""
.status{display:none}
.asize{display:none}
.pvl em{display:none}
"""
ljs=rep(ljs,"    if (it.head){ m.append(h('div', 'c-menu-head', it.head)); continue; }","    if (it.head){ m.append(h('div', 'c-menu-head', it.head)); continue; }\n    if (it.row){ it.row.setAttribute('role', 'menuitem'); it.row.addEventListener('click', () => { closeMenu(); it.act(); }); m.append(it.row); continue; }")
# Magnus: no undo/redo/save/help buttons in the top bar (keys and the layout menu do it)
lcss+="""
#undoB,#redoB,#saveB,#helpB,.top .vsep{display:none}
"""
# Magnus: app icon instead of the word (like Imagine), File/Edit menus next to it, layout chip at the far right
# The app icon: its shape lives in assets/icon/create-small.svg (also the browser tab icon); here its colours become tokens.
def brand_svg():
  import os
  s=open(os.path.join(os.path.dirname(os.path.abspath(__file__)),'../assets/icon/create-small.svg'),encoding='utf-8').read()
  # only the drawing: the file's metadata describes the file itself, not this recoloured copy
  s='<svg viewBox="0 0 16 16" aria-hidden="true">'+''.join(re.findall(r'<(?:rect|path)\b[^>]*/>',s))+'</svg>'
  s=rep(s,' rx="3"','') # the tile's own corners
  for raw,token in {'#292538':'--brand-tile','#9B7FE8':'--brand-1','#B9A5F6':'--brand-2','#DCD2FB':'--brand-3'}.items():
    assert raw in s,raw
    s=re.sub(r'(fill|stroke)="%s"'%raw,lambda m:'class="%s%s"'%(m[1][0],token[7:]),s)
  return s.replace('class="f-1" class="s-1"','class="f-1 s-1"')
lbody=rep(lbody,'  <span class="brand">Create</span>\n','  <button class="brand" id="appB" aria-label="Create" aria-haspopup="menu">'+brand_svg()+'</button>\n')
lbody=rep(lbody,'  <div class="ltabs" id="ltabs" role="tablist"></div>\n','')
lbody=rep(lbody,'  <div class="sp"></div>\n','  <div class="ctabs" id="ctabs" role="tablist" aria-label="Open comps"></div>\n  <div class="ltabs" id="ltabs" role="tablist"></div>\n') # one line (Magnus 2026-12-22): app icon, comp tabs (comptabs.js), layout tabs at the far right
ljs+=r"""
// the app icon opens the menu: File and Edit, each opens on hover (Magnus 2026-12-22). Items are the same commands as search.
const MENUS = {file:['file.import'], edit:['edit.undo', 'edit.redo', 'sep', 'edit.deselect']};
const appB = document.getElementById('appB'); let appWasOpen = false; // a press closes any menu first, so remember that it was this one: a second click only closes it
addEventListener('pointerdown', () => { appWasOpen = !!MENU && MENU.from === appB; }, true);
appB.addEventListener('click', () => { const b = appB; if (!window.CreateCmd || appWasOpen){ appWasOpen = false; return; }
  const r = b.getBoundingClientRect(), row = (id => { if (id === 'sep') return {sep:true}; const c = CreateCmd(id); return {label:c.label, hint:c.kbd, act:c.run}; });
  menu([{label:'File', sub:MENUS.file.map(row)}, {label:'Edit', sub:MENUS.edit.map(row)}], {x:r.left, y:r.bottom + 4}, b); });
"""
lcss+="""
.brand{flex:none;width:var(--tile);height:var(--tile);padding:0;border:0;background:none;cursor:pointer;display:grid;place-items:center;border-radius:var(--radius-tile);overflow:hidden}
.brand svg{display:block;width:100%;height:100%}
.brand .f-tile{fill:var(--brand-tile)}.brand .f-1{fill:var(--brand-1)}.brand .s-1{stroke:var(--brand-1)}.brand .f-2{fill:var(--brand-2)}.brand .f-3{fill:var(--brand-3)}
.brand:hover,.brand.open{outline:var(--hairline) solid var(--border-control)}
"""
# ---------- timeline editor (timeline.js / timeline.css), lives in the canvas script so it shares layers, sel and undo
for script in ('reorder.js', 'timeline.js', 'layerops.js', 'tltools.js', 'tlfx.js', 'tlrows.js', 'tlsearch.js',
               'panelsearch.js', 'mediadrop.js', 'viewerhead.js', 'comptabs.js', 'persist.js'):
    cjs = append_canvas_script(cjs, script)
ccss+='\n'+open(os.path.join(HERE,'timeline.css')).read()+'\n'+open(os.path.join(HERE,'tlfx.css')).read()+'\n'+open(os.path.join(HERE,'reorder.css')).read()
ccss+='\n'+open(os.path.join(HERE,'viewerhead.css')).read()+'\n'+open(os.path.join(HERE,'comptabs.css')).read()
cjs = append_canvas_script(cjs, 'settings.js')
ccss+='\n'+open(os.path.join(HERE,'settings.css')).read()
cjs=rep(cjs,"properties:document.getElementById('propsHost')}","properties:document.getElementById('propsHost'),timeline:document.getElementById('timelineHost')}")
cjs=rep(cjs,"  if(!mv&&!drag&&!overViewer)return;\n  // Tab: hide","  if(overTimeline&&!mv&&!drag){if(tlKey(e,plain))return}\n  if(!mv&&!drag&&!overViewer)return;\n  // Tab: hide")
ljs=rep(ljs,"const EDITORS = ['viewer','properties'];","const EDITORS = ['viewer','properties','timeline'];")
ljs=ljs.replace("Shift+F1–F2","Shift+F1–F3").replace("Shift F1 – F2","Shift F1 – F3")
ljs=rep(ljs,"""    mk('Edit', split('x', .76, area('viewer'), area('properties'))),
    mk('Panel left', split('x', .24, area('properties'), area('viewer'))),""","""    mk('Edit', split('y', .68, split('x', .76, area('viewer'), area('properties')), area('timeline'))),
    mk('Panel left', split('y', .68, split('x', .24, area('properties'), area('viewer')), area('timeline'))),""")
ljs=rep(ljs,"const STORE = 'create.canvasprops.layouts.v2';","const STORE = 'create.canvasprops.layouts.v3';")
# Settings window (Magnus): File > Settings…
ljs=rep(ljs,"const MENUS = {file:['file.import'], edit:['edit.undo', 'edit.redo', 'sep', 'edit.deselect']};","const MENUS = {file:['file.import', 'sep', 'app.settings'], edit:['edit.undo', 'edit.redo', 'sep', 'edit.deselect']};")
ljs=rep(ljs,"return {label:c.label, hint:c.kbd, act:c.run}; }","return {label:c.label, hint:c.kbd, act:c.run, icon:c.checked ? 'check' : null}; }")
# Magnus: thin area headers like Blender, editor chips are icon + chevron only (name in the tooltip)
ljs=rep(ljs,"b.dataset.tip = on ? 'Editor type (Shift+F1–F3)' : 'Show ' + edName(e) + ' (middle-click closes)';","b.dataset.tip = on ? edName(e) + ' (Shift+F1–F3)' : edName(e); b.setAttribute('aria-label', edName(e));")
lcss+="""
.ahead .chip{height:var(--control-h-sm);width:var(--control-h-sm);gap:0;padding:0;justify-content:center}
.ahead .chip>span,.ahead .chip .chev{display:none}
.ahead .c-iconbtn{width:var(--control-h-sm);height:var(--control-h-sm)}
"""

# Magnus: the divider's swap button was a leftover (it drew half behind the areas). Swap stays on Ctrl+corner and header drag.
lcss+="\n.dswap{display:none!important}\n"
# Magnus 2026-12-19: everything from the area's "..." menu sits under the editor types in the editor menu; no "..." button.
# The editor types show no Shift+F hints (those keys were removed).
ljs=rep(ljs,"""function areaMenu(id, at, btn){
  const a = G.areas.get(id), n = a.n, fl = a.key !== 'main', many = countAreas() > 1;
  const items = [""","""function areaMenu(id, at, btn){ menu(areaItems(id, btn), at, btn); }
function areaItems(id, btn){
  const a = G.areas.get(id), n = a.n, fl = a.key !== 'main', many = countAreas() > 1;
  const items = [""")
ljs=rep(ljs,"""  items.push({sep:true}, {label:'Close area', icon:'close', danger:true, dis:!many, act:() => opClose(id)});
  menu(items, at, btn);
}""","""  items.push({sep:true}, {label:'Close area', icon:'close', danger:true, dis:!many, act:() => opClose(id)});
  return items;
}""")
ljs=rep(ljs,"""  menu([{head:addTab ? 'Add a tab' : 'Editor type'}, ...EDITORS.map((k, i) => ({label:edName(k), icon:edIcon(k), hint:'Shift F' + (i + 1), cur:!addTab && k === curE, act:() => setEditor(id, k, addTab)}))],""",
"""  menu([{head:addTab ? 'Add a tab' : 'Editor type'}, ...EDITORS.map((k, i) => ({label:edName(k), icon:edIcon(k), cur:!addTab && k === curE, act:() => setEditor(id, k, addTab)})), ...(addTab ? [] : [{sep:true}, ...areaItems(id, btn)])],""")
lcss+="\n.ahead [data-act=menu]{display:none}\n"
# every layout name is renamed by the one inline field (rename.js)
ljs=rep(ljs,"let RENAMING = -1;\n","")
ljs=rep(ljs,"RENAMING = i + 1; persist(); render(); }","persist(); render(); InlineName.open('layout', i + 1); }")
