"""Watches the bubble for installations of a running island (with --demo --calm --installing): python bubble.py [FOLDER]
It has to come out beside the island, count up, leave the island alone when the pointer is on it, and go back in."""
import ctypes, sys, time
from ctypes import wintypes
from PIL import ImageGrab

u = ctypes.windll.user32
u.SetProcessDPIAware()
u.FindWindowW.restype = wintypes.HWND
u.GetDpiForWindow.argtypes = [wintypes.HWND]
start = time.time()
wnd = None
while not wnd and time.time() - start < 15:
    wnd = u.FindWindowW("FlowIslandWindow", None); time.sleep(0.02)
born = time.time()
k = u.GetDpiForWindow(wnd) / 96
w = u.GetSystemMetrics(0)
box = (int(w / 2 - 350 * k), 0, int(w / 2 + 350 * k), int(220 * k))
grab = lambda: ImageGrab.grab(box).convert("L")
def edges(im, y=22):
    """Where the dark stretches begin and end along the middle of the island."""
    row = [im.getpixel((x, int(y * k))) for x in range(im.width)]
    out, on = [], None
    for x, v in enumerate(row + [255]):
        # A gap of a few pixels is writing, not the end.
        dark = v < 12
        if dark and on is None: on = x
        if not dark and on is not None and all(p >= 12 for p in row[x:x + int(5 * k)]):
            if x - on > 3 * k: out.append((round(on / k), round(x / k)))
            on = None
    return out
u.SetCursorPos(w // 2, u.GetSystemMetrics(1) - 5)
seen = []
while time.time() - born < 4:
    im = grab(); seen.append((time.time() - born, im)); time.sleep(0.02)
if len(sys.argv) > 1:
    for i, (t, im) in enumerate(seen): im.save(f"{sys.argv[1]}/bubble-{i:03}-{t:.2f}.png")
bad = []
def check(what, ok):
    print("ok  " if ok else "BAD ", what, flush=True)
    if not ok: bad.append(what)
last = seen[-1][1]
right = max(e for _, e in edges(last))
check(f"it is out beside the island: {edges(last)}", right > 350 + 80)
check(f"it moved in {len({im.tobytes() for _, im in seen})} different pictures of {len(seen)}", len({im.tobytes() for _, im in seen}) > 10)
def low(im): return sum(im.getpixel((int(x * k), int(120 * k))) < 40 for x in range(250, 450, 10))
x = int(w / 2 + (right - 350 - 20) * k)
for d in (4, 2, 0): u.SetCursorPos(x - d, int(24 * k)); time.sleep(0.05)
time.sleep(1.2)
named = grab()
check("the island stays closed with the pointer on it", abs(low(named) - low(last)) < 5)
check(f"it says what it is: {edges(named)}", max(e for _, e in edges(named)) > right + 15)
u.SetCursorPos(w // 2, u.GetSystemMetrics(1) - 5)
while time.time() - born < 16: time.sleep(0.2)
check(f"it is gone after it was done: {edges(grab())}", max(e for _, e in edges(grab())) < right - 30)
sys.exit(len(bad))
