"""How far text in our window is from the same text in the prototype, in pixels.

    cargo test -p video_app --test window
    python3 reference/compare.py one_solid 84,8,134,32 1270,77,1320,96

Each box is x0,y0,x1,y1 around something in reference/pictures/<name>.png. Needs numpy and pillow.
"""

import sys
from pathlib import Path

import numpy as np
from PIL import Image

root = Path(__file__).resolve().parent.parent
name, boxes = sys.argv[1], sys.argv[2:]
files = [root / "reference/pictures" / f"{name}.png", root / "target/window" / f"{name}.png"]
theirs, ours = [np.asarray(Image.open(f).convert("L")).astype(float) for f in files]
for box in boxes:
    x0, y0, x1, y1 = map(int, box.split(","))
    wanted = theirs[y0:y1, x0:x1]
    far = [
        (np.abs(wanted - ours[y0 + y : y1 + y, x0 + x : x1 + x]).mean(), x, y)
        for y in range(-3, 4)
        for x in range(-5, 6)
    ]
    left, x, y = min(far)
    print(f"{box}: move ours by {-x}, {-y} (then {left:.1f} grey levels are left)")
