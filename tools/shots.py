"""Turns the raw images from `FlowIsland.exe --snapshot DIR` into PNGs over a sample wallpaper."""
import os
import pathlib
import re
import sys

import numpy as np
from PIL import Image

folder = pathlib.Path(sys.argv[1])
files = sorted(folder.glob("*.bgra"))
if not files:
    sys.exit("no snapshots were drawn")
for f in files:
    w, h = map(int, re.search(r"-(\d+)x(\d+)$", f.stem).groups())
    a = np.frombuffer(f.read_bytes(), np.uint8).reshape(h, w, 4).astype(float)
    if a[..., 3].max() == 0:
        sys.exit(f"{f.name} is blank")
    if "opening" in f.name and os.name == "nt":
        # Content must stay inside the island while it grows. Wine doesn't clip, so only Windows can tell.
        solid = np.nonzero(a[:, w // 2, 3] > 250)[0].max()
        if a[solid + 8 :, :, 3].max() > 0:
            sys.exit(f"{f.name}: something is drawn outside the island")
    y, x = np.mgrid[0:h, 0:w]
    wall = np.stack([70 + 60 * x / w, 110 + 50 * y / h, 150 + 60 * (1 - y / h)], -1)
    out = np.clip(a[..., 2::-1] + wall * (1 - a[..., 3:] / 255), 0, 255).astype(np.uint8)
    bottom = np.nonzero(a[..., 3].max(1))[0].max() + 24
    Image.fromarray(out[:bottom]).save(folder / (re.sub(r"-\d+x\d+$", "", f.stem) + ".png"))
    f.unlink()
print(len(files), "states drawn")
