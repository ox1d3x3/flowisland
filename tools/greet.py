"""A minute after the start the island says hello, and then goes back: python greet.py FlowIsland.exe"""
import base64, ctypes, io, json, os, pathlib, subprocess, sys, time
from PIL import ImageChops, ImageGrab

u = ctypes.windll.user32
u.SetProcessDPIAware()
data = pathlib.Path(os.environ["LOCALAPPDATA"], "FlowIsland")
data.mkdir(exist_ok=True)
(data / "settings.json").write_text(json.dumps({"welcomed": True, "weather": False, "idle": "Bright", "name": "Sam", "pixel_shift": False}))
w, h = u.GetSystemMetrics(0), u.GetSystemMetrics(1)
u.SetCursorPos(300, h - 300)
p = subprocess.Popen([sys.argv[1], "--seconds", "75"])
start = time.time()
bad = []
def check(what, ok):
    print("ok  " if ok else "BAD ", what, flush=True)
    if not ok: bad.append(what)
def look(): return ImageGrab.grab((w // 2 - 200, 0, w // 2 + 200, 80)).convert("RGB")
# Below the closed island, and within the greeting.
def is_open(a): return ImageChops.difference(a, look()).crop((100, 46, 300, 64)).getbbox() is not None
time.sleep(54)
u.mouse_event(1, 1, 0, 0, 0)  # Somebody is there.
closed = look()
while not is_open(closed) and time.time() - start < 68: time.sleep(0.02)
begin = time.time()
check(f"it says hello after {begin - start:.0f} s", 58 < begin - start < 66)
seen, n = set(), 0
while time.time() - begin < 1.2: seen.add(look().tobytes()); n += 1
check(f"and comes in smoothly, {len(seen)} different pictures of {n}", len(seen) > n * 0.5)
b = io.BytesIO(); look().save(b, "PNG")
print("picture greeting: data:image/png;base64," + base64.b64encode(b.getvalue()).decode(), flush=True)
while is_open(closed) and time.time() - begin < 10: time.sleep(0.05)
check(f"and goes back after {time.time() - begin:.1f} s", 3.5 < time.time() - begin < 6)
p.wait(60)
(data / "settings.json").unlink()
sys.exit(len(bad))
