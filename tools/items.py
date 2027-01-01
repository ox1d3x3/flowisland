"""Drags a thing to another place in Settings > Island, sets one to Always, and looks whether both
last and the island grows: python items.py FlowIsland.exe SHOTS"""
import ctypes, json, os, pathlib, subprocess, sys, time
from tabs import TABS
from ctypes import wintypes
from PIL import ImageGrab

u = ctypes.windll.user32
u.SetProcessDPIAware()
u.FindWindowW.restype = wintypes.HWND
file = pathlib.Path(os.environ["LOCALAPPDATA"], "FlowIsland", "settings.json")
file.parent.mkdir(exist_ok=True)
# Switches as a version before 1.16 kept them.
file.write_text(json.dumps({"welcomed": True, "weather": False, "load_net": True}))
p = subprocess.Popen([sys.argv[1], "--demo", "--calm", "--settings", "--seconds", "22"])
time.sleep(5)
wnd, r, o = wintypes.HWND(u.FindWindowW("FlowIslandSettings", None)), wintypes.RECT(), wintypes.POINT(0, 0)
if not wnd or not u.GetClientRect(wnd, ctypes.byref(r)) or not u.ClientToScreen(wnd, ctypes.byref(o)):
    sys.exit("there is no settings window")
k = r.right / 880
def at(x, y): u.SetCursorPos(int(o.x + x * k), int(o.y + y * k))
def look(name): ImageGrab.grab((o.x, o.y, o.x + r.right, o.y + r.bottom)).save(f"{sys.argv[2]}/screen-items-{name}.png")
def click(x, y):
    at(x, y); time.sleep(0.2); u.mouse_event(2, 0, 0, 0, 0); u.mouse_event(4, 0, 0, 0, 0); time.sleep(0.8)
click(90, TABS["Island"])
line = lambda n: 245 + 54 * n
at(245, line(0)); time.sleep(0.2)
u.mouse_event(2, 0, 0, 0, 0)
for y in range(line(0), line(3) + 1, 6): at(245, y); time.sleep(0.02)
look("held")
u.mouse_event(4, 0, 0, 0, 0)
time.sleep(0.8)
click(655, line(3))  # Always, for the time in its new place
look("moved")
p.wait(40)
got = [(i["what"], i["when"]) for i in json.loads(file.read_text())["items"]]
print(got)
file.unlink()
want = [("Date", "Needed"), ("Weather", "Off"), ("Batteries", "Always"), ("Time", "Always")]
sys.exit(not (got[:4] == want and ("Network", "Always") in got and len(got) == 11))
