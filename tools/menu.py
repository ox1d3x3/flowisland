"""The taskbar icon's menu goes away on a click elsewhere, and a page chosen there waits for the pointer:
python menu.py FlowIsland.exe"""
import base64, ctypes, io, json, os, pathlib, subprocess, sys, time
from ctypes import wintypes
from PIL import ImageChops, ImageGrab

u = ctypes.windll.user32
u.SetProcessDPIAware()
u.FindWindowW.restype = wintypes.HWND
u.SendMessageW.restype = ctypes.c_void_p
data = pathlib.Path(os.environ["LOCALAPPDATA"], "FlowIsland")
data.mkdir(exist_ok=True)
(data / "settings.json").write_text(json.dumps({"welcomed": True, "weather": False, "idle": "Bright"}))
p = subprocess.Popen([sys.argv[1], "--seconds", "55"])
time.sleep(9)  # Until after the greeting.
w, h = u.GetSystemMetrics(0), u.GetSystemMetrics(1)
bad = []
def tell(name, im):
    """A small picture in the log itself, where it can be looked at without downloading anything."""
    b = io.BytesIO(); im.save(b, "JPEG", quality=50)
    print(f"picture {name}: data:image/jpeg;base64,{base64.b64encode(b.getvalue()).decode()}", flush=True)
def check(what, ok):
    print("ok  " if ok else "BAD ", what, flush=True)
    if not ok:
        bad.append(what)
        tell("closed", closed); tell("now", look()); tell("screen", ImageGrab.grab().convert("RGB").reduce(2))
def menu():
    m = u.FindWindowW("FlowIslandMenu", None)
    return m if m and u.IsWindowVisible(wintypes.HWND(m)) else None
def click(x, y):
    u.SetCursorPos(x, y); time.sleep(0.15); u.mouse_event(2, 0, 0, 0, 0); time.sleep(0.03); u.mouse_event(4, 0, 0, 0, 0)
def choose():
    # WM_APP + 2 is what the taskbar tells the island. Sent from here, Windows may give the menu no keyboard.
    u.SetCursorPos(w - 20, h - 300)  # Where the menu is not over the open island.
    u.PostMessageW(wintypes.HWND(u.FindWindowW("FlowIslandWindow", None)), 0x8002, 0, 0x205); time.sleep(0.7)
def entry(x, up):
    """Clicks this far from the left and the lower edge of the menu, in its own units."""
    r = wintypes.RECT(); u.GetWindowRect(wintypes.HWND(menu()), ctypes.byref(r)); k = (r.right - r.left) / 284
    click(int(r.left + x * k), int(r.bottom - up * k))
def page(): choose(); entry(200, 211)  # This PC, seven lines and two gaps from below.
def look(): return ImageGrab.grab((w // 2 - 120, 70, w // 2 + 120, 190)).convert("RGB")
closed = look()
def is_open(): return ImageChops.difference(closed, look()).getbbox() is not None
def until_closed(begin):
    while is_open() and time.time() - begin < 10: time.sleep(0.1)
    return time.time() - begin

choose()
check("the menu opens", menu())
click(200, h - 300)
time.sleep(0.4)
check("a click on the desktop closes it", not menu())
choose()
tell("menu", ImageGrab.grab((w - 720, max(0, h - 1000), w, h)).convert("RGB"))
entry(210, 367); time.sleep(0.5)
check("it stays open after a switch", menu())
u.PostMessageW(wintypes.HWND(menu()), 0x100, 0x1B, 0); time.sleep(0.4)
check("Escape closes it", not menu())
time.sleep(1.2)
check("the switch did its work", json.loads((data / "settings.json").read_text()).get("greet") is False)
# What the closed island looks like by now: what is behind it can have changed since the start.
first, closed = closed, look()
if change := ImageChops.difference(first, closed).getbbox():
    print("     the closed picture changed since the start, at", change, flush=True)
    tell("first", first); tell("later", closed)
page(); begin = time.time(); time.sleep(0.5)
u.SetCursorPos(300, h - 300)
time.sleep(0.5)
check("a page from the menu opens", is_open() and not menu())
t = until_closed(begin)
check(f"it waits for the pointer: {t:.1f} s", 4.5 < t < 6.5)
time.sleep(1)
page(); time.sleep(1)
for x in (3, 0): u.SetCursorPos(w // 2 - x, 60); time.sleep(0.1)
time.sleep(6)
check("with the pointer on it, it stays", is_open())
u.SetCursorPos(300, h - 300); begin = time.time()
t = until_closed(begin)
check(f"and closes as always once that left: {t:.1f} s", t < 3)
p.wait(60)
(data / "settings.json").unlink()
if bad: print((data / "log.txt").read_text(errors="replace")[-3000:])
sys.exit(len(bad))
