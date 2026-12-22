# per-area tabs (Magnus 2026-12-20): "Make tabs" in an area's editor menu adds a tab row ABOVE its header;
# each tab is an editor, + adds one, x closes one. Areas without it stay as they are (no tabs by default).
ljs=rep(ljs,"  el.append(head, body, size);\n","  const trow = h('div', 'atrow'); trow.hidden = true;\n  el.append(trow, head, body, size);\n")
ljs=rep(ljs,"  return {el, head, tabs, maxB, body, size, ed:null, sig:''};","  return {el, head, tabs, trow, maxB, body, size, ed:null, sig:''};")
ljs=rep(ljs,"function headerSig(n){ return [n.tabs.join(','), n.ti, S.tabs, MAX === n.id].join('|'); }","function headerSig(n){ return [n.tabs.join(','), n.ti, S.tabs, !!n.tabbed, MAX === n.id].join('|'); }")
ljs=rep(ljs,"  o.maxB.hidden = MAX !== n.id;\n}","""  o.maxB.hidden = MAX !== n.id;
  o.trow.hidden = !n.tabbed; o.el.classList.toggle('tabbed', !!n.tabbed); o.trow.textContent = '';
  if (n.tabbed){
    n.tabs.forEach((e, i) => { const w = h('div', 'ttab' + (i === n.ti ? ' cur' : ''));
      const b = h('button', 'ttb', ICON[edIcon(e)] + `<span>${edName(e)}</span>`); b.dataset.act = 'tab'; b.dataset.ti = i; b.setAttribute('aria-label', edName(e));
      w.append(b);
      if (n.tabs.length > 1){ const x = h('button', 'ttx', ICON.close); x.dataset.act = 'tabx'; x.dataset.ti = i; x.dataset.tip = 'Close tab'; x.setAttribute('aria-label', 'Close tab'); w.append(x); }
      w.addEventListener('pointerdown', ev => { if (ev.target.closest('.ttx') || typeof sortDrag !== 'function') return; sortDrag(ev, {axis:'x', key:i, // drag a panel tab sideways = its place in the row (Magnus 2026-12-22); + stays last
        items:() => [...o.trow.querySelectorAll('.ttab')].map((t, k) => ({key:k, els:[t]})),
        drop:order => commit('reorder tabs', () => { const was = n.tabs.slice(), cur = n.ti; n.tabs = order.map(k => was[k]); n.ti = order.indexOf(cur); }, true)}); });
      o.trow.append(w); });
    const p = h('button', 'c-iconbtn small tta', ICON.plus); p.dataset.act = 'addtab'; p.dataset.tip = 'Add a tab'; p.setAttribute('aria-label', 'Add tab'); o.trow.append(p);
  }
}""")
ljs=rep(ljs,"  if (S.tabs){ items.push({sep:true}, {label:'Add tab',","  items.push({sep:true}, n.tabbed ? {label:'Remove tabs', icon:'tabs', act:() => commit('remove tabs', () => { n.tabs = [n.tabs[n.ti]]; n.ti = 0; delete n.tabbed; }, true)} : {label:'Make tabs', icon:'tabs', act:() => commit('make tabs', () => { n.tabbed = true; }, true)});\n  if (S.tabs || n.tabbed){ items.push({sep:true}, {label:'Add tab',")
ljs=rep(ljs,"    if (S.tabs && at >= 0 && at !== n.ti){ n.ti = at; return; }","    if ((S.tabs || n.tabbed) && at >= 0 && at !== n.ti){ n.ti = at; return; }")
ljs=rep(ljs,"  else if (b.dataset.act === 'addtab') editorMenu(id, b, true);","""  else if (b.dataset.act === 'addtab') editorMenu(id, b, true);
  else if (b.dataset.act === 'tab' && id){ const i = +b.dataset.ti, n = locate(id).n; if (i !== n.ti) commit('switch tab', () => { n.ti = i; }, true); }
  else if (b.dataset.act === 'tabx' && id) closeTab(id, +b.dataset.ti);""")
lcss+="""
/* per-area tab row (Magnus): sits above the area header, only on areas where "Make tabs" is on */
.atrow{height:var(--area-header-h);flex:none;display:flex;align-items:stretch;gap:var(--hairline);padding:0 var(--space-1);background:var(--canvas-board);border-bottom:var(--hairline) solid var(--border);min-width:0;overflow:hidden}
.atrow[hidden]{display:none}
.ttab{display:flex;align-items:center;min-width:0;max-width:var(--tab-max-w);border-radius:var(--radius-control) var(--radius-control) 0 0;color:var(--text-muted)}
.ttab:hover{background:var(--surface-raised);color:var(--text)}
.ttab.cur{background:var(--surface);color:var(--text)}
.ttb{display:flex;align-items:center;gap:var(--space-2);min-width:0;height:100%;padding:0 var(--space-2);border:0;background:none;color:inherit;font:inherit;font-size:var(--text-sm);cursor:pointer}
.ttb span{overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
.ttb svg,.ttx svg{width:var(--icon);height:var(--icon);flex:none}
.ttx{display:grid;place-items:center;width:var(--control-h-sm);height:var(--control-h-sm);margin-right:var(--space-1);border:0;border-radius:var(--radius-control);background:none;color:var(--text-muted);cursor:pointer;opacity:0}
.ttx svg{width:calc(var(--icon) * .75);height:calc(var(--icon) * .75)}
.ttab:hover .ttx,.ttab.cur .ttx{opacity:1}
.ttx:hover{background:var(--surface-overlay);color:var(--text)}
.tta{align-self:center}
.area{--tab-max-w:180px}
"""
# E over the timeline was dropped (Magnus 2026-12-21): Ctrl+double-click a clip opens every group instead (tlrows.js)
