"""Watches the screen itself while a fast mouse moves over a running island (with --demo --calm --settings): does the
picture keep changing, how long after a click does Settings change, and does it close? python follow.py [LIMIT]
Drawing quickly is not enough: a picture that Windows never shows looks like a frozen program."""
import ctypes, math, sys, threading, time
from tabs import TABS
from ctypes import wintypes

u, g = ctypes.windll.user32, ctypes.windll.gdi32
u.SetProcessDPIAware()
for f in (u.FindWindowW, u.GetDC, u.GetForegroundWindow): f.restype = wintypes.HANDLE
for f in (g.CreateCompatibleDC, g.CreateCompatibleBitmap, g.SelectObject): f.restype = wintypes.HANDLE
H = wintypes.HANDLE
screen = H(u.GetDC(None))
class Eye:
    """Looks at one part of the screen."""
    def __init__(s, x, y, w, h):
        s.at, s.dc = (int(x), int(y), int(w), int(h)), H(g.CreateCompatibleDC(screen))
        s.bmp = H(g.CreateCompatibleBitmap(screen, s.at[2], s.at[3])); g.SelectObject(s.dc, s.bmp)
        s.buf = ctypes.create_string_buffer(s.at[2] * s.at[3] * 4)
    def look(s):
        x, y, w, h = s.at
        g.BitBlt(s.dc, 0, 0, w, h, screen, x, y, 0x00CC0020)
        g.GetBitmapBits(s.bmp, len(s.buf), s.buf)
        return hash(s.buf.raw)

path, moves, idle = None, 0, threading.Event()
def rest():
    """Stops the hand, and waits until it has made its last move."""
    global path
    path = None; idle.clear(); idle.wait(1)
def hand():
    """Moves the pointer as a fast mouse does, thousands of times a second."""
    global moves
    while True:
        p = path
        if p is None: idle.set(); time.sleep(0.002); continue
        x, y, rx, ry = p
        a = time.perf_counter() * 7
        u.SetCursorPos(int(x + rx * math.cos(a)), int(y + ry * math.sin(a * 1.3))); moves += 1
        t = time.perf_counter() + 0.00012
        while time.perf_counter() < t: pass
threading.Thread(target=hand, daemon=True).start()
def click(x, y):
    u.SetCursorPos(int(x), int(y)); u.mouse_event(2, 0, 0, 0, 0); time.sleep(0.03); u.mouse_event(4, 0, 0, 0, 0)
def still(eye, secs):
    """The longest time the picture did not change."""
    last, t0, worst, n = eye.look(), time.perf_counter(), 0.0, 0
    since = t0
    while time.perf_counter() - t0 < secs:
        now = eye.look(); t = time.perf_counter(); n += 1
        worst = max(worst, t - since)
        if now != last: last, since = now, t
    return worst, n

limit, worst = float(sys.argv[1]) if len(sys.argv) > 1 else 0.35, {}
time.sleep(5)
w, h = u.GetSystemMetrics(0), u.GetSystemMetrics(1)
wnd = H(u.FindWindowW("FlowIslandSettings", None))
r, o = wintypes.RECT(), wintypes.POINT(0, 0)
u.GetClientRect(wnd, ctypes.byref(r)); u.ClientToScreen(wnd, ctypes.byref(o))
k = r.right / 880

# Settings: pages one after the other, with the pointer never at rest.
title, late = Eye(o.x + 226 * k, o.y + 14 * k, 200 * k, 40 * k), []
for i in range(14):
    path = (o.x + 90 * k, o.y + 220 * k, 60 * k, 120 * k); time.sleep(0.35); rest()
    before = title.look(); t = time.perf_counter()
    click(o.x + 90 * k, o.y + list(TABS.values())[(i * 3 + 1) % 7] * k)
    path = (o.x + 90 * k, o.y + 220 * k, 60 * k, 120 * k)
    while title.look() == before and time.perf_counter() - t < 4: pass
    late.append(time.perf_counter() - t)
worst["click until the page changes"] = max(late)
print("clicks", " ".join(f"{1000 * x:.0f}" for x in late), "ms")
side = Eye(o.x + 12 * k, o.y + 56 * k, 176 * k, 290 * k)
worst["Settings under the pointer"], a = still(side, 4)

# Closing it, as its cross does.
path = (o.x + 400 * k, o.y + 300 * k, 200, 150); time.sleep(0.4)
t = time.perf_counter(); u.PostMessageW(wnd, 0x10, 0, 0)
while u.FindWindowW("FlowIslandSettings", None) and time.perf_counter() - t < 8: time.sleep(0.005)
worst["closing Settings"] = time.perf_counter() - t

# The island: the light under the pointer has to follow it.
rest(); time.sleep(0.3)
body = Eye(w / 2 - 150, 90, 300, 200); before = body.look(); t = time.perf_counter()
path = (w / 2, 22, 6, 4)
while body.look() == before and time.perf_counter() - t < 4: pass
worst["pointer on the island until it opens"] = time.perf_counter() - t
time.sleep(0.8)
path = (w / 2, 190, 140, 90)
worst["the open island under the pointer"], b = still(body, 6)

# The menu of its icon must open, and not hold the island up. WM_APP + 2 is what the taskbar tells the island.
rest(); u.SetCursorPos(w // 2, 22); time.sleep(0.6)
u.SetCursorPos(w - 200, h - 200)  # Where the taskbar has it. The menu keeps the island open.
u.PostMessageW(wintypes.HWND(u.FindWindowW("FlowIslandWindow", None)), 0x8002, 0, 0x205)
t = time.perf_counter()
while not u.FindWindowW("FlowIslandMenu", None) and time.perf_counter() - t < 4: time.sleep(0.005)
worst["click on the icon until the menu opens"] = time.perf_counter() - t
time.sleep(0.5)
worst["music in the island beside its menu"] = max(0, still(Eye(w / 2 - 180, 60, 170, 110), 3)[0] - 0.25)  # Its time moves four times a second.
u.keybd_event(0x1B, 0, 0, 0); u.keybd_event(0x1B, 0, 2, 0); time.sleep(0.5)
u.SetCursorPos(w // 2, int(h * 0.8))  # An island with the pointer on it never counts as unused.
print("menu closed:", not u.FindWindowW("FlowIslandMenu", None))
print(f"looked {a} and {b} times, moved the pointer {moves} times")
for n, s in worst.items(): print(f"{'BAD ' if s > limit else 'ok  '}{1000 * s:5.0f} ms  {n}")
sys.exit(max(worst.values()) > limit)
