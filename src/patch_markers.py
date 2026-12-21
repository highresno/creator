# Markers (Magnus 2026-12-21, thread "Make timeline markers usable"): markers.js + markers.css.
# Runs after patch_keymap.py (markers.js uses the keymap's helpers and kmDown calls mkKeyDown).
# Clips and keys snap (Ctrl) to markers too.
cjs=rep(cjs,"const tlEdgeTargets=skip=>[T,comp.rs,comp.re+1,","const tlEdgeTargets=skip=>[T,comp.rs,comp.re+1,...mkTargets(),")
_k=cjs.rindex('\n}')
cjs=cjs[:_k]+'\n'+open(os.path.join(HERE,'markers.js')).read()+cjs[_k:]
ccss+='\n'+open(os.path.join(HERE,'markers.css')).read()
