"""Checks the settings window of a running island (with --demo --calm --settings): it is drawn, a click on a
theme changes it, and Escape closes it."""
import ctypes, sys, time
from tabs import TABS
from ctypes import wintypes
from PIL import ImageChops, ImageGrab, ImageStat

u = ctypes.windll.user32
u.SetProcessDPIAware()
u.FindWindowW.restype = wintypes.HWND
find = lambda: u.FindWindowW("FlowIslandSettings", None)
time.sleep(5)
h = wintypes.HWND(find())
r, p = wintypes.RECT(), wintypes.POINT(0, 0)
if not h or not u.GetClientRect(h, ctypes.byref(r)) or not u.ClientToScreen(h, ctypes.byref(p)):
    sys.exit("there is no settings window")
k = r.right / 880
def look(name):
    i = ImageGrab.grab((p.x, p.y, p.x + r.right, p.y + r.bottom)).convert("RGB")
    i.save(f"{sys.argv[1]}/screen-settings-{name}.png")
    return i
def click(x, y):
    u.SetCursorPos(int(p.x + x * k), int(p.y + y * k))
    time.sleep(0.2)
    u.mouse_event(2, 0, 0, 0, 0)
    u.mouse_event(4, 0, 0, 0, 0)
    time.sleep(1.2)
click(90, TABS["Themes"])
first = look("a")
click(456, 368)  # Sunset
second = look("b")
click(90, TABS["Alerts"])
look("c")
changed = ImageStat.Stat(ImageChops.difference(first, second)).mean
side = second.getpixel((int(100 * k), int(545 * k)))
print(f"window {r.right}x{r.bottom}, change {changed}, side {side}")
u.keybd_event(0x1B, 0, 0, 0)
u.keybd_event(0x1B, 0, 2, 0)
time.sleep(1)
if find():
    sys.exit("Escape does not close it")
# Sunset is a dark purple red.
sys.exit(not (sum(changed) > 6 and side[0] > side[1] + 8))
