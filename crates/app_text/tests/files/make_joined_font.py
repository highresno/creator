"""Makes joined.ttf, a font of our own with one Arabic letter that has another width where it is joined. Needs fonttools."""

from fontTools.feaLib.builder import addOpenTypeFeaturesFromString
from fontTools.fontBuilder import FontBuilder
from fontTools.pens.ttGlyphPen import TTGlyphPen

widths = {".notdef": 1000, "alone": 1000, "first": 300, "middle": 200, "last": 600}


def box(width):
    pen = TTGlyphPen(None)
    pen.moveTo((0, 0))
    for point in ((0, 500), (width, 500), (width, 0)):
        pen.lineTo(point)
    pen.closePath()
    return pen.glyph()


font = FontBuilder(1000, isTTF=True)
font.setupGlyphOrder(list(widths))
font.setupCharacterMap({0x628: "alone"})
font.setupGlyf({name: box(width) for name, width in widths.items()})
font.setupHorizontalMetrics({name: (width, 0) for name, width in widths.items()})
font.setupHorizontalHeader(ascent=800, descent=-200)
font.setupNameTable({"familyName": "Test Joined", "styleName": "Regular", "psName": "TestJoined-Regular"})
font.setupOS2(sTypoAscender=800, sTypoDescender=-200)
font.setupPost()
places = {"init": "first", "medi": "middle", "fina": "last"}
features = "".join(f"feature {tag} {{ sub alone by {to}; }} {tag};\n" for tag, to in places.items())
addOpenTypeFeaturesFromString(font.font, "languagesystem DFLT dflt;\nlanguagesystem arab dflt;\n" + features)
font.save("joined.ttf")
