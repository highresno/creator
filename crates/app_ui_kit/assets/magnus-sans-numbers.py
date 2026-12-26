"""Makes the two files of Magnus Sans in the app from the one he draws: `python3 magnus-sans-numbers.py MagnusSans.woff2`.

egui can not switch on what a font can do, so the numbers have a file in which the digits that are equally wide are the
plain ones. Needs `pip install fonttools brotli`.
"""

import sys
from pathlib import Path

from fontTools.ttLib import TTFont

here = Path(__file__).parent
font = TTFont(sys.argv[1], recalcTimestamp=False)
font.flavor = None
font.save(here / "../../app_text/assets/magnus-sans.ttf")

table = font["GSUB"].table
even = {}
for record in table.FeatureList.FeatureRecord:
    if record.FeatureTag == "tnum":
        for index in record.Feature.LookupListIndex:
            for part in table.LookupList.Lookup[index].SubTable:
                even.update(getattr(part, "ExtSubTable", part).mapping)
for letters in font["cmap"].tables:
    letters.cmap = {code: even.get(name, name) for code, name in letters.cmap.items()}
font.save(here / "magnus-sans-numbers.ttf")
