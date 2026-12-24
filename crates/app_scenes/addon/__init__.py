# SPDX-License-Identifier: GPL-3.0-or-later
"""In the Blender he works in: tells the video app when a scene it shows has changed, also before it is saved.

It never makes pictures here and never saves his file. It writes a copy of the scene to a folder of the app, and a
Blender without a window makes the pictures from that. So his Blender is never busy with them.
"""

import json
import os
import threading
import time
import uuid

import bpy
from bpy.app.handlers import persistent

from . import wire

LOOK_EVERY = 0.25
# So long nothing must have changed before a copy is written.
QUIET = 0.6
# A copy that takes long to write is written less often: at most this part of his time goes to it.
SHARE = 0.1
# Something that is held or dragged is waited for, but not for ever.
LONGEST_HOLD = 10.0
SEARCH_EVERY = 2.0


def link_folder():
    own = os.environ.get("SCENE_LINK_FOLDER")
    if own:
        return own
    home = os.environ.get("APPDATA") or os.environ.get("XDG_DATA_HOME") or os.path.expanduser("~/.local/share")
    return os.path.join(home, "scene_link")


class App:
    """One running video app."""

    def __init__(self, sock):
        self.sock = sock
        # As we compare them, and as the app writes them.
        self.watched = {}
        self.copies = None
        self.is_gone = False
        self.is_new = False
        threading.Thread(target=self.listen, daemon=True).start()

    def listen(self):
        while (word := wire.receive(self.sock)) is not None:
            if word["say"] == "watch":
                self.copies = word["copies"]
                self.watched = {same(path): path for path in word["files"]}
                self.is_new = True
        self.is_gone = True

    def tell(self, say, file, state=None):
        if not file or same(file) not in self.watched:
            return
        try:
            wire.send(self.sock, {"say": say, "file": self.watched[same(file)], "state": state})
        except OSError:
            self.is_gone = True

    def close(self):
        self.is_gone = True
        try:
            self.sock.close()
        except OSError:
            pass


class Link:
    def __init__(self):
        self.apps = {}
        self.found = {}
        self.searching = None
        self.searched = 0.0
        self.changed = None
        self.first_change = None
        self.sent = None
        self.wait = QUIET
        self.look_of_scenes = None
        self.is_writing = False

    # What happens in Blender.

    def on_change(self):
        now = time.monotonic()
        self.changed = now
        self.first_change = self.first_change or now

    def on_saved(self):
        """What is on the disk is now what he sees. What was made from the copy stays good if nothing came after it."""
        state = None if self.changed is not None else self.sent
        self.forget_changes()
        self.tell_all("saved", bpy.data.filepath, state)

    def on_other_file(self, path):
        self.forget_changes()
        self.tell_all("left", path)

    def forget_changes(self):
        self.changed = self.first_change = self.sent = None

    # Every now and then.

    def look(self):
        now = time.monotonic()
        self.search(now)
        self.apps = {name: app for name, app in self.apps.items() if not app.is_gone}
        path = bpy.data.filepath
        mine = [app for app in self.apps.values() if app.copies and path and same(path) in app.watched]
        for app in mine:
            # An app that has just come knows nothing of what is not saved.
            if app.is_new and self.changed is None and bpy.data.is_dirty:
                self.on_change()
            app.is_new = False
        if not mine or self.changed is None or now - self.changed < self.wait:
            return
        if self.is_busy() and now - self.first_change < LONGEST_HOLD:
            return
        state = "e" + uuid.uuid4().hex
        self.changed = self.first_change = None
        began = time.monotonic()
        for app in mine:
            copy = os.path.join(app.copies, state + ".blend")
            if self.write(copy):
                app.tell("changed", path, state)
                self.sent = state
        self.wait = max(QUIET, (time.monotonic() - began) / SHARE)

    def is_busy(self):
        if bpy.app.is_job_running("RENDER"):
            return True
        windows = bpy.context.window_manager.windows
        held = [operator.bl_idname for window in windows for operator in getattr(window, "modal_operators", [])]
        return any(name.startswith(("TRANSFORM_OT", "SCULPT_OT", "PAINT_OT", "GPENCIL_OT")) for name in held)

    def write(self, copy):
        self.is_writing = True
        try:
            windows = bpy.context.window_manager.windows
            with bpy.context.temp_override(window=windows[0] if windows else None):
                bpy.ops.wm.save_as_mainfile(
                    filepath=copy, copy=True, relative_remap=True, compress=False, check_existing=False
                )
            return os.path.isfile(copy)
        except RuntimeError as why:
            print("scene_link: no copy could be written:", why)
            return False
        finally:
            self.is_writing = False

    def tell_all(self, say, file, state=None):
        for app in self.apps.values():
            app.tell(say, file, state)

    def search(self, now):
        """Looks for apps on a thread of its own, so a slow disk or a dead app never holds Blender up."""
        for name, app in list(self.found.items()):
            self.apps[name] = app
            del self.found[name]
        if now - self.searched < SEARCH_EVERY or (self.searching and self.searching.is_alive()):
            return
        self.searched = now
        known = set(self.apps)
        self.searching = threading.Thread(target=self.search_now, args=(known,), daemon=True)
        self.searching.start()

    def search_now(self, known):
        folder = link_folder()
        try:
            names = [name for name in os.listdir(folder) if name.endswith(".json") and name not in known]
        except OSError:
            return
        for name in names:
            try:
                with open(os.path.join(folder, name), encoding="utf-8") as file:
                    where = json.load(file)
                sock = wire.connect(
                    where["port"], where["token"], "open", program=bpy.app.version_string, path=bpy.app.binary_path
                )
            except (OSError, ValueError, KeyError):
                continue
            self.found[name] = App(sock)

    def close(self):
        for app in [*self.apps.values(), *self.found.values()]:
            app.close()
        self.apps, self.found = {}, {}


def same(path):
    return os.path.normcase(os.path.realpath(path))


def look_of(scene):
    """What decides the picture and is not told about when it changes: picking an object looks the same to Blender."""
    render = scene.render
    parts = [scene.name, scene.camera and scene.camera.name, scene.frame_start, scene.frame_end]
    for group in (render, getattr(scene, "eevee", None), getattr(scene, "cycles", None), scene.view_settings):
        if group is None:
            continue
        for prop in group.bl_rna.properties:
            if prop.type in {"BOOLEAN", "INT", "FLOAT", "ENUM", "STRING"} and not getattr(prop, "is_array", False):
                parts.append(getattr(group, prop.identifier, None))
    return parts


link = Link()


@persistent
def on_update(scene, graph):
    if any(u.is_updated_geometry or u.is_updated_transform or u.is_updated_shading for u in graph.updates):
        link.on_change()
        return
    # Only a scene was touched: settings, or just another object picked.
    looks = [look_of(each) for each in bpy.data.scenes]
    if link.look_of_scenes is not None and looks != link.look_of_scenes:
        link.on_change()
    link.look_of_scenes = looks


@persistent
def on_undo(*_):
    link.on_change()


@persistent
def on_save(*_):
    if not link.is_writing:
        link.on_saved()


@persistent
def before_load(*_):
    link.on_other_file(bpy.data.filepath)


@persistent
def after_load(*_):
    link.look_of_scenes = [look_of(each) for each in bpy.data.scenes]
    for app in link.apps.values():
        app.is_new = True


def look():
    try:
        link.look()
    except Exception as why:
        # Whatever it is, it must not stop the timer, and never disturb his work.
        print("scene_link:", type(why).__name__, why)
    return LOOK_EVERY


HANDLERS = (
    ("depsgraph_update_post", on_update),
    ("undo_post", on_undo),
    ("redo_post", on_undo),
    ("save_post", on_save),
    ("load_pre", before_load),
    ("load_post", after_load),
)


def register():
    # The Blender the app starts for itself has his add-ons too.
    if bpy.app.background:
        return
    listen()
    bpy.app.timers.register(look, first_interval=1.0, persistent=True)


def listen():
    for name, handler in HANDLERS:
        getattr(bpy.app.handlers, name).append(handler)


def unregister():
    for name, handler in HANDLERS:
        those = getattr(bpy.app.handlers, name)
        if handler in those:
            those.remove(handler)
    if bpy.app.timers.is_registered(look):
        bpy.app.timers.unregister(look)
    link.close()
