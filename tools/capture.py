"""Clicks beside the choices in the settings window of a running island (with --demo --calm --settings), then tries the
island and the window's own cross: python capture.py
A window that keeps the mouse to itself after a click makes everything else of the program look frozen."""
import ctypes, sys, time
from ctypes import wintypes

u, g = ctypes.windll.user32, ctypes.windll.gdi32
u.SetProcessDPIAware()
for f in (u.FindWindowW, u.GetDC, u.GetCapture): f.restype = wintypes.HANDLE
H = wintypes.HANDLE
screen = H(u.GetDC(None))
def find(name): return u.FindWindowW(name, None)
def click(x, y):
    u.SetCursorPos(int(x), int(y)); time.sleep(0.15)
    u.mouse_event(2, 0, 0, 0, 0); time.sleep(0.03); u.mouse_event(4, 0, 0, 0, 0); time.sleep(0.3)
class Info(ctypes.Structure):
    _fields_ = [("size", wintypes.DWORD), ("flags", wintypes.DWORD)] + [(n, wintypes.HWND) for n in ("active", "focus", "capture", "menu", "move", "caret")] + [("rc", wintypes.RECT)]
def holder(wnd):
    i = Info(); i.size = ctypes.sizeof(i)
    u.GetGUIThreadInfo(u.GetWindowThreadProcessId(H(wnd), None), ctypes.byref(i))
    return i.capture

time.sleep(5)
bad, wnd = [], find("FlowIslandSettings")
def check(what, ok):
    print("ok  " if ok else "BAD ", what, flush=True)
    if not ok: bad.append(what)
r, o = wintypes.RECT(), wintypes.POINT(0, 0)
u.GetClientRect(H(wnd), ctypes.byref(r)); u.ClientToScreen(H(wnd), ctypes.byref(o)); k = r.right / 880
at = lambda x, y: (o.x + x * k, o.y + y * k)
click(*at(90, 440))  # Advanced
time.sleep(0.5)
for name, x, y in (("Quick", 806, 126), ("the edge of Quick", 837, 126), ("below Quick", 806, 141.5), ("nothing at all", 500, 560)):
    click(*at(x, y))
    check(f"a click on {name} lets go of the mouse", not holder(wnd))
click(*at(500, 560))
w = u.GetSystemMetrics(0)
u.SetCursorPos(w // 2, u.GetSystemMetrics(1) - 5); time.sleep(1.5)
look = lambda: [g.GetPixel(screen, w // 2 + dx, 200) for dx in range(-150, 151, 25)]
before = look()
u.SetCursorPos(w // 2 - 3, 22); time.sleep(0.2); u.SetCursorPos(w // 2, 24); time.sleep(1.5)
check("the island opens under the pointer after it", look() != before)
u.SetCursorPos(w // 2, u.GetSystemMetrics(1) - 5); time.sleep(1.5)
click(*at(500, 560))
f = wintypes.RECT(); u.GetWindowRect(H(wnd), ctypes.byref(f))
click(f.right - 25 * k, f.top + 16 * k)
time.sleep(1)
check("the cross closes the window", not find("FlowIslandSettings"))
sys.exit(len(bad))
