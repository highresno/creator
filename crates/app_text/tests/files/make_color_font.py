"""Makes color.ttf, a font of our own with two letters in colours. Needs fonttools."""

from fontTools.fontBuilder import FontBuilder
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.ttLib.tables import otTables as ot


def box(x0, y0, x1, y1):
    pen = TTGlyphPen(None)
    pen.moveTo((x0, y0))
    for point in ((x0, y1), (x1, y1), (x1, y0)):
        pen.lineTo(point)
    pen.closePath()
    return pen.glyph()


names = [".notdef", "new", "old", "whole", "half"]
font = FontBuilder(1000, isTTF=True)
font.setupGlyphOrder(names)
font.setupCharacterMap({0x1F600: "new", 0x1F601: "old"})
whole, half = box(0, 0, 1000, 1000), box(0, 0, 500, 1000)
font.setupGlyf({".notdef": box(100, 0, 900, 700), "new": whole, "old": whole, "whole": whole, "half": half})
font.setupHorizontalMetrics({name: (1000, 0) for name in names})
font.setupHorizontalHeader(ascent=800, descent=-200)
font.setupNameTable({"familyName": "Test Color", "styleName": "Regular", "psName": "TestColor-Regular"})
font.setupOS2(sTypoAscender=800, sTypoDescender=-200)
font.setupPost()
font.setupCPAL([[(1.0, 0.8, 0.0, 1.0), (0.0, 0.0, 1.0, 1.0), (1.0, 0.0, 0.0, 1.0)]])
solid = {"Format": ot.PaintFormat.PaintSolid, "PaletteIndex": 0, "Alpha": 1.0}
stops = [{"StopOffset": 0.0, "PaletteIndex": 1, "Alpha": 1.0}, {"StopOffset": 1.0, "PaletteIndex": 2, "Alpha": 0.5}]
line = {"x0": 0, "y0": 0, "x1": 0, "y1": 1000, "x2": 1000, "y2": 0}
gradient = {
    "Format": ot.PaintFormat.PaintLinearGradient,
    "ColorLine": {"Extend": "pad", "ColorStop": stops},
    **line,
}
glyph = ot.PaintFormat.PaintGlyph
right = {
    "Format": ot.PaintFormat.PaintTranslate,
    "Paint": {"Format": glyph, "Glyph": "half", "Paint": gradient},
    "dx": 500,
    "dy": 0,
}
layers = [{"Format": glyph, "Glyph": "whole", "Paint": solid}, right]
font.setupCOLR({"new": {"Format": ot.PaintFormat.PaintColrLayers, "Layers": layers}, "old": [("whole", 0), ("half", 0xFFFF)]})
font.save("color.ttf")
