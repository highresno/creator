# When a command can run (Magnus 2026-12-22): src/cmdneeds.js. Runs last: it reads every other file's state.
cjs=rep(cjs,"  for(const it of items){\n    if(it==='sep'){m.append(el('div','msep'));continue}","  for(let it of items){\n    if(it==='sep'){m.append(el('div','msep'));continue}\n    if(it.cmd)it=kmMenuItem(it);")
cjs=rep(cjs,"run:c.run,checked:c.checked&&c.checked()}};","run:c.run,checked:c.checked&&c.checked(),disabled:!!kmWhy(id)}};")
ljs=rep(ljs,"return {label:c.label, hint:c.kbd, act:c.run, icon:c.checked ? 'check' : null}; }","return {label:c.label, hint:c.kbd, act:c.run, dis:c.disabled, icon:c.checked ? 'check' : null}; }")
cjs = append_canvas_script(cjs, 'cmdneeds.js')
