# 13. Nodes

Accepted, 2026-12-24 (decided by the thread that built it).

- A graph is one thing in the project. A layer uses it through the effect `effect_nodes`, a graph uses it through a node
  `group`. A group is not a kind of its own: it is a graph with a list of outputs.
- An effect is a node by itself. Nothing is written twice: `schema::item(Family::Node, ..)` falls back to the effects.
- Everything that goes through a wire is a number, and a picture is a number per pixel: black 0, white 1. What a value
  makes of it is worked out in one place, `graph/carry.rs`, so a new node needs no rule of its own.
- Numbers on the processor (`graph/numbers.rs`) and pictures on the card (`app_render/src/graph`) walk the same `Flat`.
  Whether something is a number or a picture is asked in one place, `ports.rs`.
- What a user of a graph has of values is settled after every change, in one place (`settle_graphs`). So no command can
  forget a layer, and a file from a newer or older graph opens.
- All Inputs nodes of a graph show the same inputs. What one of them hides is on that node.
- A graph's keyframes count in the frames of the comp it is seen in.
