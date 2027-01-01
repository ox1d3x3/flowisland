"""The island comes in, says hello, and goes back to normal. And it starts again should something
go wrong while it comes in: python greet.py FlowIsland.exe"""
import base64, ctypes, io, json, os, pathlib, subprocess, sys, time
from PIL import ImageChops, ImageGrab

u = ctypes.windll.user32
u.SetProcessDPIAware()
data = pathlib.Path(os.environ["LOCALAPPDATA"], "FlowIsland")
data.mkdir(exist_ok=True)
(data / "settings.json").write_text(json.dumps({"welcomed": True, "weather": False, "idle": "Bright", "name": "Sam", "pixel_shift": False}))
w, h = u.GetSystemMetrics(0), u.GetSystemMetrics(1)
u.SetCursorPos(300, h - 300)
u.mouse_event(1, 1, 0, 0, 0)  # Somebody is there.
bad = []
def check(what, ok):
    print("ok  " if ok else "BAD ", what, flush=True)
    if not ok: bad.append(what)
def look(): return ImageGrab.grab((w // 2 - 200, 0, w // 2 + 200, 80)).convert("RGB")
def tell(name, im):
    b = io.BytesIO(); im.save(b, "PNG")
    print(f"picture {name}: data:image/png;base64," + base64.b64encode(b.getvalue()).decode(), flush=True)
bare = look()
def box(): return ImageChops.difference(bare, look()).getbbox()
def big(b): return b is not None and b[3] > 54  # As tall as a greeting.

p = subprocess.Popen([sys.argv[1], "--seconds", "14"])
start = time.time()
while not box() and time.time() - start < 8: pass
first = time.time()
check(f"it begins to come in {first - start:.2f} s after it was opened", first - start < 3)
seen, n = set(), 0
while not big(box()) and time.time() - first < 5:
    im = look(); seen.add(im.tobytes()); n += 1
    if n % 12 == 5: tell(f"opening{n}", im)
hello = time.time()
check(f"it says hello {hello - first:.1f} s later", 1.0 < hello - first < 2.6)
check(f"and moves smoothly until then, {len(seen)} different pictures of {n}", len(seen) > n * 0.5)
time.sleep(1.5); tell("greeting", look())
while big(box()) and time.time() - hello < 12: time.sleep(0.05)
check(f"and goes back after {time.time() - hello:.1f} s", 3.0 < time.time() - hello < 6)
p.wait(60)

print(*(data / "log.txt").read_text(errors="replace").splitlines()[-6:], sep="\n")
p = subprocess.Popen([sys.argv[1], "--fault", "1.2"])
p.wait(20); time.sleep(2)
there = u.FindWindowW("FlowIslandWindow", None)
check("after a fault while it comes in, it is back", there and box())
if there:
    pid = ctypes.c_ulong(); u.GetWindowThreadProcessId(there, ctypes.byref(pid))
    subprocess.run(["taskkill", "/f", "/pid", str(pid.value)])
# A taskbar that is hidden, or belongs to another program, is nothing to wait for.
bar = u.FindWindowW("Shell_TrayWnd", None)
u.ShowWindow(bar, 0)
try:
    time.sleep(1); bare = look()
    p = subprocess.Popen([sys.argv[1], "--seconds", "6"])
    start = time.time()
    while not box() and time.time() - start < 6: pass
    check(f"with the taskbar hidden it comes in after {time.time() - start:.2f} s", time.time() - start < 3)
    p.wait(60)
finally:
    u.ShowWindow(bar, 5)
log = data / "log.txt"
log.write_text("".join(l for l in log.read_text(errors="replace").splitlines(True) if "as a test" not in l))  # Others look for faults in it.
(data / "settings.json").unlink()
sys.exit(len(bad))
