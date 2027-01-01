"""Plays a browser that downloads a file, and looks for it on the island.

    python tools/downloads.py FlowIsland.exe SHOTS
"""
import ctypes
import os
import pathlib
import subprocess
import sys
import time

from PIL import ImageChops, ImageGrab

exe, shots = sys.argv[1:]
ctypes.windll.user32.SetProcessDPIAware()
ctypes.windll.user32.SetCursorPos(200, 600)
folder = pathlib.Path.home() / "Downloads"
folder.mkdir(exist_ok=True)
data = pathlib.Path(os.environ["LOCALAPPDATA"], "FlowIsland")
data.mkdir(exist_ok=True)
# The last picture comes about when an unused island would dim.
(data / "settings.json").write_text('{"welcomed": true, "weather": false, "idle": "Bright", "greet": false}')


def look(name=None):
    im = ImageGrab.grab().convert("RGB")
    im = im.crop((im.width // 4, 0, im.width * 3 // 4, 90))
    if name:
        im.save(f"{shots}/screen-{name}.png")
    return im


def wide(a, b):
    """How much of the strip is different."""
    box = ImageChops.difference(a, b).point(lambda v: 255 if v > 24 else 0).getbbox()
    return box[2] - box[0] if box else 0


part, whole = folder / "FlowIsland test.bin.crdownload", folder / "FlowIsland test.bin"
# The clock must not move on between the pictures: another digit can make the whole island narrower.
if time.time() % 60 > 36:
    time.sleep(61 - time.time() % 60)
p = subprocess.Popen([exe, "--seconds", "24"])
time.sleep(5)
idle = look()
with open(part, "wb") as f:
    for _ in range(25):
        f.write(bytes(400_000))
        f.flush()
        time.sleep(0.1)
    during = look("download")
part.rename(whole)
time.sleep(1.6)
done = look("downloaded")
green = sum(abs(r - 77) < 9 and abs(g - 217) < 9 and abs(b - 115) < 9 for r, g, b in done.getdata())
time.sleep(9)
after = look("download-over")
whole.unlink()
p.wait(30)
(data / "settings.json").unlink()
print("different while it runs:", wide(idle, during), "green when done:", green, "different later:", wide(idle, after))
sys.exit(not (wide(idle, during) > 60 and green > 15 and wide(idle, after) < 60))
