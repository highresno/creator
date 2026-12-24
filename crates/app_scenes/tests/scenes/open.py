# SPDX-License-Identifier: GPL-3.0-or-later
"""Stands for the Blender he works in: the add-on as it is installed there, with a file open. Does what it is told.

The library has no timers of its own, so they are turned by hand here.
"""

import queue
import sys
import threading
import time

import bpy

folder, path = sys.argv[1:]
sys.path.insert(0, folder)
import scene_link  # noqa: E402

scene_link.QUIET = scene_link.link.wait = 0.1
bpy.ops.wm.open_mainfile(filepath=path)
scene_link.listen()
words = queue.Queue()
threading.Thread(target=lambda: [words.put(line.strip()) for line in sys.stdin], daemon=True).start()


def brighter(times):
    tree = bpy.data.materials["Count"].node_tree
    tree.animation_data_clear()
    node = next(n for n in tree.nodes if n.type == "EMISSION")
    node.inputs["Strength"].default_value = times
    bpy.context.view_layer.update()


while True:
    scene_link.look()
    try:
        word, *rest = words.get(timeout=0.05).split()
    except queue.Empty:
        continue
    if word == "brighter":
        brighter(float(rest[0]))
    elif word == "save":
        bpy.ops.wm.save_mainfile()
    elif word == "quit":
        break
scene_link.unregister()
time.sleep(0.1)
