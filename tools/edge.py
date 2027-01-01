"""A pointer that rests at the end of a wide island opens it once, not over and over, and can follow it
inside: python edge.py FlowIsland.exe"""
import ctypes, json, os, pathlib, subprocess, sys, time
from PIL import ImageChops, ImageGrab

u = ctypes.windll.user32
u.SetProcessDPIAware()
data = pathlib.Path(os.environ["LOCALAPPDATA"], "FlowIsland")
data.mkdir(exist_ok=True)
settings, trace = data / "settings.json", data / "trace.txt"
ALL = ("Time", "Date", "Batteries", "Processor", "Graphics", "Memory", "Network", "Disk", "Volume")
settings.write_text(json.dumps({"welcomed": True, "weather": False, "notch": True, "idle": "Bright", "greet": False, "pixel_shift": False, "detailed_log": True, "items": [{"what": a, "when": "Always"} for a in ALL]}))
trace.unlink(missing_ok=True)
w, h = u.GetSystemMetrics(0), u.GetSystemMetrics(1)
bad = []
def check(what, ok):
    print("ok  " if ok else "BAD ", what, flush=True)
    if not ok: bad.append(what)
def look(): return ImageGrab.grab((0, 0, w, 400)).convert("RGB")
def box(): return ImageChops.difference(bare, look()).getbbox() or (0, 0, 0, 0)
def deep(): return box()[3]
def watch(seconds):
    """How often it opens in that time."""
    n, was, end = 0, False, time.time() + seconds
    while time.time() < end:
        now = deep() > 150
        n, was = n + (now and not was), now
        time.sleep(0.03)
    return n, was
def away(): u.SetCursorPos(w // 2, h - 200)

away(); time.sleep(1)
bare = look()
p = subprocess.Popen([sys.argv[1], "--seconds", "45"])
time.sleep(5)
b = box()
print(f"     closed, it goes from {b[0]} to {b[2]} of {w}")
check("closed, it is wider than the open panel", b[2] - b[0] > 474)
u.SetCursorPos(b[2] - 20, 14); time.sleep(0.03); u.SetCursorPos(b[2] - 14, 14)
n, still = watch(9)
check(f"a pointer resting at its end opens it {n} times", n == 1)
check("and it is closed in the end", not still)
u.SetCursorPos(b[2] - 60, 14)
check("it opens again once the pointer moves", watch(1)[0] == 1)
u.SetCursorPos(w // 2 + 60, 60)
n, still = watch(4)
check("and stays open for a pointer that follows it", still)
away(); time.sleep(2)
check("then it closes", deep() < 60)
u.SetCursorPos(b[2] + 30, 14); time.sleep(0.03); u.SetCursorPos(b[2] + 24, 14)
check("beside it, nothing opens", watch(2)[0] == 0)
away()
p.wait(60)
print(*[l for l in trace.read_text(errors="replace").splitlines() if " now " in l or "pointer left" in l][:30], sep="\n")
for f in (settings, trace): f.unlink(missing_ok=True)
sys.exit(len(bad))
