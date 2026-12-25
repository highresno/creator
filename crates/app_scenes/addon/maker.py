# SPDX-License-Identifier: GPL-3.0-or-later
"""Runs in a Blender without a window that the video app starts for itself. Makes the pictures it asks for.

The files are only read. Nothing here saves a scene, and outputs that would write files beside the wanted one are off.
"""

import math
import os
import queue
import sys
import threading
import traceback

import bpy

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import wire  # noqa: E402

# What the app calls a pass, and the switch it has on a view layer.
PASSES = {
    "depth": "use_pass_z",
    "mist": "use_pass_mist",
    "normal": "use_pass_normal",
    "surface_color": "use_pass_diffuse_color",
    "glow": "use_pass_emit",
    "occlusion": "use_pass_ambient_occlusion",
    "background": "use_pass_environment",
}


class Refused(Exception):
    """Something the app can tell him about. The code is one of those in `fault.rs`."""

    def __init__(self, code, about):
        super().__init__(about)
        self.code = code


class Maker:
    def __init__(self):
        self.loaded = None
        self.own = {}
        self.missing = []

    def answer(self, ask):
        self.load(ask["open"], ask["state"])
        return {**getattr(self, "do_" + ask["do"])(ask), "missing": self.missing}

    def load(self, path, state):
        if self.loaded == (path, state):
            return
        self.loaded = None
        self.own = {}
        if not os.path.isfile(path):
            raise Refused("missing", path)
        try:
            bpy.ops.wm.open_mainfile(filepath=path, load_ui=False)
        except RuntimeError as why:
            raise Refused("damaged", str(why).strip()) from why
        for scene in bpy.data.scenes:
            self.own[scene.name] = settings_of(scene)
            only_the_picture(scene)
        for tree in bpy.data.node_groups:
            for node in tree.nodes:
                if node.bl_idname == "CompositorNodeOutputFile":
                    node.mute = True
        self.missing = missing_files()
        self.loaded = (path, state)

    def scene(self, ask):
        scene = bpy.data.scenes.get(ask["scene"])
        if scene is None:
            raise Refused("no_scene", ask["scene"])
        own = self.own[scene.name]
        scene.camera = own["camera"]
        for marker, camera in zip(scene.timeline_markers, own["cuts"]):
            marker.camera = camera
        name = ask.get("camera")
        if name is not None:
            camera = scene.objects.get(name)
            if camera is None or camera.type != "CAMERA":
                raise Refused("no_camera", name)
            scene.camera = camera
            # Markers would go over to another camera on the way.
            for marker in scene.timeline_markers:
                marker.camera = None
        elif scene.camera is None and not any(m.camera for m in scene.timeline_markers):
            has_one = any(thing.type == "CAMERA" for thing in scene.objects)
            raise Refused("no_camera" if has_one else "without_camera", scene.name)
        for window in bpy.context.window_manager.windows:
            window.scene = scene
        return scene

    def do_scenes(self, _):
        return {"scenes": [facts_of(scene) for scene in bpy.data.scenes]}

    def do_picture(self, ask):
        scene = self.scene(ask)
        own = self.own[scene.name]
        render = scene.render
        longest = max(render.resolution_x, render.resolution_y)
        # A preview is never larger than what he has asked Blender for.
        side = ask.get("side")
        smaller = own["percent"] if side is None else math.ceil(side * 100 / longest)
        render.resolution_percentage = max(1, min(own["percent"], smaller))
        most = ask.get("samples")
        samples = own["samples"] if most is None else min(own["samples"], most)
        if render.engine == "CYCLES":
            scene.cycles.samples = samples
            # Few samples without it are only noise.
            scene.cycles.use_denoising = own["denoise"] or samples < own["samples"]
        elif hasattr(scene, "eevee"):
            scene.eevee.taa_render_samples = samples
        shown = next((layer for layer in scene.view_layers if layer.use), None)
        for name in ask["passes"]:
            if shown is not None and name in PASSES:
                setattr(shown, PASSES[name], True)
        # Under another name until it is whole: a picture that is there can always be read.
        part = ask["to"] + ".part.exr"
        render.filepath = part
        scene.frame_set(ask["frame"])
        try:
            bpy.ops.render.render(write_still=True, scene=scene.name)
        except RuntimeError as why:
            raise Refused("failed", str(why).strip()) from why
        if not os.path.isfile(part):
            raise Refused("failed", part)
        os.replace(part, ask["to"])
        return {}

    def do_tracks(self, ask):
        scene = self.scene(ask)
        camera, things = [], {}
        for frame in range(ask["first"], ask["last"] + 1):
            scene.frame_set(frame)
            graph = bpy.context.evaluated_depsgraph_get()
            camera.append(lens_of(scene, graph))
            for thing in scene.objects:
                if thing.type == "EMPTY":
                    at = things.setdefault(thing.name, [])
                    at.append(rows(thing.evaluated_get(graph).matrix_world))
        return {"camera": camera, "things": [{"name": n, "at": at} for n, at in things.items()]}


def missing_files():
    """Pictures and libraries the file uses that are not on the disk. Without a word they come out pink, or not at all."""
    gone = [bpy.path.abspath(library.filepath, library=library.parent) for library in bpy.data.libraries]
    for image in bpy.data.images:
        if image.source in {"FILE", "SEQUENCE", "MOVIE", "TILED"} and image.filepath and image.packed_file is None:
            path = bpy.path.abspath(image.filepath, library=image.library)
            tiles = [str(tile.number) for tile in image.tiles] if image.source == "TILED" else ["1001"]
            gone.append(path.replace("<UDIM>", tiles[0]))
    return sorted({os.path.basename(path) for path in gone if not os.path.isfile(path)})


def settings_of(scene):
    """As it is in the file. One ask changes some of it, and the next must not notice."""
    own = {
        "camera": scene.camera,
        "cuts": [marker.camera for marker in scene.timeline_markers],
        "percent": scene.render.resolution_percentage,
    }
    if scene.render.engine == "CYCLES":
        return {**own, "samples": scene.cycles.samples, "denoise": scene.cycles.use_denoising}
    samples = getattr(getattr(scene, "eevee", None), "taa_render_samples", 1)
    return {**own, "samples": samples, "denoise": False}


def only_the_picture(scene):
    """Linear light with the colours of Rec.709, all passes in one file, and nothing cut away or written on it."""
    render = scene.render
    render.use_sequencer = False
    render.use_border = False
    render.use_multiview = False
    render.use_stamp = False
    render.use_file_extension = False
    render.use_overwrite = True
    render.use_placeholder = False
    render.use_persistent_data = True
    kind = render.image_settings
    kind.media_type = "MULTI_LAYER_IMAGE"
    kind.file_format = "OPEN_EXR_MULTILAYER"
    kind.color_depth = "16"
    kind.exr_codec = "ZIP"
    kind.color_management = "OVERRIDE"
    kind.linear_colorspace_settings.name = "Linear Rec.709"


def facts_of(scene):
    render = scene.render
    return {
        "name": scene.name,
        "cameras": [thing.name for thing in scene.objects if thing.type == "CAMERA"],
        # In whole numbers, as Blender counts them itself.
        "size": [max(1, side * render.resolution_percentage // 100) for side in (render.resolution_x, render.resolution_y)],
        "fps": [render.fps * 1000, round(render.fps_base * 1000)],
        "first": scene.frame_start,
        "last": scene.frame_end,
        "clear": render.film_transparent,
        "agx": scene.view_settings.view_transform == "AgX",
    }


def rows(matrix):
    return [number for row in matrix for number in row]


def lens_of(scene, graph):
    camera = scene.camera.evaluated_get(graph)
    render, data = scene.render, camera.data
    seen = camera.calc_matrix_camera(
        graph,
        x=render.resolution_x,
        y=render.resolution_y,
        scale_x=render.pixel_aspect_x,
        scale_y=render.pixel_aspect_y,
    )
    focus = data.dof.focus_distance
    if data.dof.focus_object is not None:
        target = data.dof.focus_object.evaluated_get(graph).matrix_world.translation
        focus = -(camera.matrix_world.inverted() @ target).z
    return {
        "at": rows(camera.matrix_world),
        # How far away a thing as wide as the picture is, in its widths. Holds for every kind of sensor.
        "reach": seen[0][0] / 2,
        "shift": [seen[0][2] / 2, seen[1][2] / 2],
        "flat": data.type == "ORTHO",
        "focus": focus if data.dof.use_dof else None,
        "f_stop": data.dof.aperture_fstop,
    }


def run(port, token):
    # Cycles is an add-on, and may be off in a Blender that is only a library.
    import addon_utils

    if not hasattr(bpy.types.Scene, "cycles"):
        addon_utils.enable("cycles")
    sock = wire.connect(port, token, "maker", program=bpy.app.version_string)
    asks = queue.Queue()

    def listen():
        while (ask := wire.receive(sock)) is not None:
            asks.put(ask)
        # The app is gone. A picture that nobody waits for is not made to its end.
        os._exit(0)

    threading.Thread(target=listen, daemon=True).start()
    maker = Maker()
    while True:
        ask = asks.get()
        try:
            reply = {"say": "done", "id": ask["id"], "answer": maker.answer(ask)}
        except Refused as why:
            reply = {"say": "failed", "id": ask["id"], "code": why.code, "about": str(why)}
        except Exception as why:
            traceback.print_exc()
            reply = {"say": "failed", "id": ask["id"], "code": "failed", "about": f"{type(why).__name__}: {why}"}
        wire.send(sock, reply)


if __name__ == "__main__":
    port, token = os.environ.pop("SCENE_LINK").split(":")
    run(int(port), token)
