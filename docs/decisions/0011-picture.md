# 11. How a picture is made

Status: Accepted (2026-12-24, decided by the thread that built it, from what Magnus decided about colour)

**Decision.** Everything is worked out in linear light with Rec.709 colours, 16 bit float, premultiplied alpha, with no
end upwards. Only the last step makes display values. One `Renderer` makes the picture for the viewer, small pictures and
the export. It runs on a thread of its own and always takes the newest thing asked for.

**Why.** Blur, glow and motion blur look right only in linear light, and light above white must survive until the end.
Magnus chose linear mixing for the prototype. 16 bit float is what cards do at full speed. One renderer means the export
can not differ from what he saw.

**So.** An effect is a shader that is handed linear, premultiplied pictures and gives one back. If its formula is made for
display values (curves, overlay), it converts on its own with `to_display` and `to_light`. A picture knows its origin and
its detail: an effect may add room around a layer, and a preview may be drawn at half size. Never assume one texel is
one pixel.
