#!/usr/bin/env python3
"""Every command must say when it can run (CMD_NEEDS in src/cmdneeds.js) and have its own icon (src/gen_cmdicons.js), and no two
may share an id. One that works on the active layer must also say what it does with several selected (CMD_ACTIVE). Run by build.py on the built page; the build stops when something is missing. Ids put together while the app
runs ('nodes.add_'+type) are checked by their first part here and one by one in tests/wneeds.js."""
import json, re, sys
s = open(sys.argv[1], encoding='utf-8').read()
ID = r"['\"]([a-z_]+\.[a-z0-9_]+)['\"]"
made = re.findall(r"\{\s*id:" + ID + r"[^{}]*?aliases:", s) + re.findall(r"\bngCmd\(" + ID, s)
keyed = re.findall(r"\bcmd:" + ID + r",name:", s)  # KEYMAP entries become commands, or join the command with that id
needs = set(re.findall(r"'([a-z_]+\.[a-z0-9_.]*)':", s.split('var CMD_NEEDS={', 1)[1].split('\n};', 1)[0]))
icons = set(json.loads(s[s.index('const CMD_ICONS=') + 16:s.index(';\nfunction cmdIcon')])) | set(re.findall(r"\"(rguide\.[a-z_]+)\":", s))
def has(table, i):
  first = lambda k: k[:-1] if k.endswith('._') else k
  return any(k == i or k.endswith(('_', '.')) and i.startswith(first(k)) or i.endswith('_') and k.startswith(i) for k in table)
table = lambda name: s.split('var ' + name + '={', 1)[1].split('\n};', 1)[0]
one = set(re.findall(r"'(\w+)'", re.search(r"const ND_ONE=\[(.*?)\]", s)[1]))
active = set(re.findall(r"'([a-z_]+\.[a-z0-9_.]*)':'[^']", table('CMD_ACTIVE')))
bad = []
for i, need in re.findall(r"'([a-z_]+\.[a-z0-9_.]*)':('[^']*'|\{[^}]*\})", table('CMD_NEEDS')):
  if one & set(re.findall(r"\w+", re.sub(r":[\w-]+", '', need))) and not has(active, i): bad.append(f'{i}: works on the active layer, say in CMD_ACTIVE (src/cmdneeds.js) that it does the same to all selected, or why not')
for i in sorted({*made, *keyed}):
  if not has(needs, i): bad.append(f'{i}: say when it can run, in CMD_NEEDS (src/cmdneeds.js)')
  if not has(icons, i): bad.append(f'{i}: no icon, add it to src/gen_cmdicons.js')
  if made.count(i) > 1 and not i.endswith('_'): bad.append(f'{i}: two commands have this id')
if bad: sys.exit('COMMANDS NOT READY\n  ' + '\n  '.join(bad))
print(f'OK: {len({*made, *keyed})} commands say when they can run')
