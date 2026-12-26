Does a list of changes as one: all of them, or none. Each is an object with "do" and its own fields (a ? = may be left out). "as": "title" gives what is made a name, and later changes in the same list can write "$title" for it. The answer says the reference of everything made.

Comps and tracks
- add_comp {name?, size? [w,h], fps?, length?, as?} – the changes after it are in this comp
- set_comp {comp?, size?, fps?, start?, end?, color_view? standard|agx|hdr_pq|hdr_hlg}
- add_track {comp?, above? track or layer, name?, as?}; set_track {track, muted?, color?, place? 0 = lowest}

Layers
- add_layer {kind: solid|empty|adjustment|text|vector|paint|camera, or from: media or comp reference; comp?, track?, above? layer, start?, end?, name?, values? {value: ...}, as?} – on a track of its own when track is left out. A text: {"do":"add_layer","kind":"text","values":{"text":"Hello","font_size":120}}
- set_layer {layer, muted?, sound_off?, fade_in? fade_out? in seconds, color? label colour or none, time? [[second from the start of the clip, second of its film, softness in seconds?], ...]} – time is how fast, backwards, frozen and jumps: [[0,10],[2,14],[3,14],[5,12]] = double speed, stands still, backwards. The clip gets as long as its last point, but stops at the next one on its track. Two points at the same second = a jump
- move {layers[], by? | to?, track?}; trim {layer, start?, end?}; split {layer, at, as?}; slip {layer, by}
- parent {layers[], to? layer (left out = none), at?}; copy {layer, by?, track?, as?}; nest {layers[], name?, as?} – into a comp of their own
- source {layer, from} – shows another file or comp

Values
- set {on: owner, values: {value: ...}, at?} – at = the frame that gets a keyframe, for a value that has them
- key {value: "layer:12/position", keys: [{at, to, ease? linear|in|out|both|hold|spring|bounce, strength? 0..1}]} – in = arrives softly, out = leaves softly, spring and bounce = on the way to the next one
- move_keys {value, by, at?[]}; remove_keys {value, at[]}; clear_keys {value, at?}
- reset {value}; expression {value, code? (left out = none)} – JavaScript with the After Effects names
- follow {value, source? value (left out = no more), component?, source_component?}

Parts of layers
- add_part {on: layer or mask, kind: an effect such as gaussian_blur, or on a vector layer or mask rectangle|ellipse|polygon|star|path, values?, place? 0 = first, as?}
- animate_text {layer, what: opacity|position|scale|..., part? an animator that is there, at?, values?, as?} – letters one after the other. The animator's own values decide how; key its values to move it
- add_mask {layers[], mask? one to share, as?} – then add_part on the mask for its shape. What he has painted is a mask too, with "paints": shared the same way
- set_part {part, enabled}; copy_part {part, as?}; order {parts[] all of one list, first = worked out first}

Graphs (node effects, and films in Render)
- add_graph {name?, makes_files?, as?}; add_node {graph, kind, position? [x,y], group? graph, values?, as?} Kind "repeat" gives both its ends: the name you gave, and that name with _end.
- add_line {node, shows?} – one more comp (comp_source), file (media_source), rule (film_name, file_output) or menu entry. The answer says its key.
- A film is made of one chain: comp_source or media_source, then picture nodes (crop_frame, resize, effects), encode, film_name, and file_output last. One film for each line of the source. film_name can also stand before encode. In a rule, the value of the line is its kind, and its own values are <line>.words and so on.
- connect {from: "part:7/out", to: "part:9/in" or a value, component?}; disconnect {to, component?}; expose {value, name?} – as an input of the graph
- A layer uses a graph through the effect effect_nodes, in its value graph.

The rest
- remove {things[]}; rename {thing, name}; marker {on? comp or layer, at, length?, name?, color?, as?}; group {layers[], name?, as?}
- add_bin {name?, inside?, as?}; file {things[] media or comps, bin? (left out = none)}
