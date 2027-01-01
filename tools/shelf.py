"""Drags a file onto the island and out of it again, with the real mouse.

    python tools/shelf.py FlowIsland.exe SHOTS
"""
import ctypes
import json
import os
import pathlib
import subprocess
import sys
import tempfile
import time

from PIL import ImageGrab

exe, shots = sys.argv[1:]
u = ctypes.windll.user32
u.SetProcessDPIAware()
w = u.GetSystemMetrics(0)
data = pathlib.Path(os.environ["LOCALAPPDATA"], "FlowIsland")
data.mkdir(exist_ok=True)
settings = data / "settings.json"
settings.write_text('{"welcomed": true, "weather": false, "greet": false}')
tmp = pathlib.Path(tempfile.mkdtemp())
file, got = tmp / "Shelf test.txt", tmp / "got.txt"
file.write_text("hello")


def glide(a, b, n=30):
    for i in range(n + 1):
        u.SetCursorPos(int(a[0] + (b[0] - a[0]) * i / n), int(a[1] + (b[1] - a[1]) * i / n))
        u.mouse_event(1, 0, 0, 0, 0)
        time.sleep(0.015)


def shot(name):
    ImageGrab.grab().crop((0, 0, w, 420)).save(f"{shots}/screen-{name}.png")


def drag(a, b, name):
    u.SetCursorPos(*a), time.sleep(0.3)
    u.mouse_event(2, 0, 0, 0, 0), time.sleep(0.2)
    glide(a, b), time.sleep(1.2)
    shot(name)
    u.mouse_event(4, 0, 0, 0, 0), time.sleep(1.5)


form = subprocess.Popen(["powershell", "-NoProfile", "-STA", "-ExecutionPolicy", "Bypass", "-File", str(pathlib.Path(__file__).with_name("shelf.ps1")), str(file), str(got)])
# The window to drag from can take its time on a busy machine, and without it nothing is dragged.
began = time.time()
while not u.FindWindowW(None, "FlowIsland shelf test") and time.time() - began < 60:
    time.sleep(0.2)
print(f"the window to drag from was there after {time.time() - began:.1f}s")
time.sleep(2)
p = subprocess.Popen([exe, "--seconds", "24"])
time.sleep(5)
mine = (160, 520)
drag(mine, (w // 2, 20), "shelf-over")
kept = json.loads(settings.read_text()).get("shelf", [])
# The page is open under the pointer, with the file in its first row.
drag((w // 2 - 60, 88), mine, "shelf-out")
out = got.read_text("utf-8-sig").split("\n")[0].strip() if got.exists() else ""
form.kill(), p.wait(40)
print("on the shelf:", kept, "dragged out:", out)
print(*(data / "log.txt").read_text(errors="replace").splitlines()[-4:], sep="\n")
settings.unlink()
sys.exit(not (kept == [str(file)] and os.path.basename(out) == file.name and file.exists()))
