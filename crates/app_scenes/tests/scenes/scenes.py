# SPDX-License-Identifier: GPL-3.0-or-later
"""Makes the scenes the tests look at. In "Count" the brightness is the number of the frame."""

import math
import sys

import bpy

# The library brings this one with it.
import addon_utils

addon_utils.enable("cycles")
bpy.ops.wm.read_factory_settings(use_empty=True)


def light(name, color):
    material = bpy.data.materials.new(name)
    material.use_nodes = True
    nodes = material.node_tree.nodes
    nodes.clear()
    shine, out = nodes.new("ShaderNodeEmission"), nodes.new("ShaderNodeOutputMaterial")
    shine.inputs["Color"].default_value = (*color, 1)
    material.node_tree.links.new(shine.outputs[0], out.inputs[0])
    return material, shine.inputs["Strength"]


def camera(scene, name, at, turn):
    thing = bpy.data.objects.new(name, bpy.data.cameras.new(name))
    thing.location, thing.rotation_euler = at, turn
    scene.collection.objects.link(thing)
    return thing


def settle(scene, size, first, last):
    render = scene.render
    render.engine = "CYCLES"
    scene.cycles.samples, scene.cycles.use_denoising, scene.cycles.device = 4, False, "CPU"
    render.film_transparent = True
    render.resolution_x, render.resolution_y = size
    scene.frame_start, scene.frame_end = first, last


count = bpy.context.scene
count.name = "Count"
count.view_settings.view_transform = "AgX"
settle(count, (64, 36), 101, 140)
count.render.fps, count.render.fps_base = 24, 1.001
mesh = bpy.data.meshes.new("Left half")
mesh.from_pydata([(-20, 0, -20), (0, 0, -20), (0, 0, 20), (-20, 0, 20)], [], [(0, 1, 2, 3)])
half = bpy.data.objects.new("Left half", mesh)
count.collection.objects.link(half)
material, strength = light("Count", (1, 0.5, 0.25))
mesh.materials.append(material)
for frame in range(101, 141):
    strength.default_value = frame / 100
    strength.keyframe_insert("default_value", frame=frame)
count.camera = camera(count, "Front", (0, -10, 0), (math.pi / 2, 0, 0))
camera(count, "Away", (0, -10, 0), (-math.pi / 2, 0, 0))


def marked(name, shift):
    """A camera and an empty that both move, with a ball where the empty is."""
    scene = bpy.data.scenes.new(name)
    settle(scene, (320, 180), 1, 3)
    eye = scene.camera = camera(scene, "Eye", (3, -9, 2.5), (1.35, 0.2, 0.3))
    eye.data.lens = 40
    eye.data.shift_x, eye.data.shift_y = shift
    eye.data.dof.use_dof, eye.data.dof.aperture_fstop = True, 1000
    eye.keyframe_insert("location", frame=1)
    eye.location.x = 3.6
    eye.keyframe_insert("location", frame=3)
    empty = bpy.data.objects.new("Mark", None)
    scene.collection.objects.link(empty)
    eye.data.dof.focus_object = empty
    for frame, at in ((1, (0, 0, 1)), (3, (1, 2, 0.5))):
        empty.location = at
        empty.keyframe_insert("location", frame=frame)
    with bpy.context.temp_override(scene=scene, view_layer=scene.view_layers[0], collection=scene.collection):
        bpy.ops.mesh.primitive_uv_sphere_add(radius=0.12, location=(0, 0, 0))
    ball = next(thing for thing in scene.objects if thing.type == "MESH")
    ball.parent = empty
    ball.data.materials.append(light("Mark", (1, 1, 1))[0])


marked("Marks", (0, 0))
marked("Shifted", (0.1, -0.05))
small = bpy.data.scenes.new("Half")
settle(small, (65, 36), 1, 2)
small.render.resolution_percentage = 50
small.view_settings.view_transform = "Standard"
small.camera = camera(small, "Still", (0, -10, 0), (math.pi / 2, 0, 0))

bpy.ops.wm.save_as_mainfile(filepath=sys.argv[1])
