#!/usr/bin/env python3
"""Build the Create prototype into dist/ (one index.html + assets). Usage: python3 build.py [--test]"""
import os, shutil, subprocess, sys
ROOT = os.path.dirname(os.path.abspath(__file__))
DIST = os.path.join(ROOT, 'dist')
env = dict(os.environ,
  CREATE_CANVAS=os.path.join(ROOT, 'vendor/canvas/canvas.html'),
  CREATE_LAYOUTS=os.path.join(ROOT, 'vendor/layouts/index.html'),
  CREATE_MB=os.path.join(ROOT, 'vendor/media-browser') + '/',
  CREATE_OUT=os.path.join(DIST, 'index.html'))
os.makedirs(DIST, exist_ok=True)
subprocess.run([sys.executable, os.path.join(ROOT, 'src/merge.py')], env=env, check=True)
subprocess.run([sys.executable, os.path.join(ROOT, 'src/check-commands.py'), os.path.join(DIST, 'index.html')], check=True)
if '--test' in sys.argv:
  subprocess.run([sys.executable, os.path.join(ROOT, 'src/mktest.py')], env=env, check=True)
for name in os.listdir(os.path.join(ROOT, 'assets')):
  s = os.path.join(ROOT, 'assets', name); d = os.path.join(DIST, name)
  (shutil.copytree(s, d, dirs_exist_ok=True) if os.path.isdir(s) else shutil.copy2(s, d))
os.makedirs(os.path.join(DIST, 'shared'), exist_ok=True)
for f in ('tokens.css', 'components.css'):
  shutil.copy2(os.path.join(ROOT, 'shared', f), os.path.join(DIST, 'shared', f))
subprocess.run([sys.executable, os.path.join(ROOT, 'shared/check-tokens.py'), os.path.join(DIST, 'index.html'),
                os.path.join(DIST, 'shared', 'components.css')], check=True)
