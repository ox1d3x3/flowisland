"""Checks keyboard shortcuts, quiet hours and app rules on a running island: python keys.py ISLAND.exe DIR
Starts it with sample content and its own settings, which are removed again."""
import ctypes, json, os, subprocess, sys, time
from tabs import TABS
from ctypes import wintypes
from PIL import ImageChops, ImageGrab, ImageStat

u = ctypes.windll.user32
u.SetProcessDPIAware()
u.FindWindowW.restype = wintypes.HWND
path = os.path.expandvars(r"%LOCALAPPDATA%\FlowIsland\settings.json")
json.dump({"welcomed": True, "weather": False, "keys": {"on": True}, "apps": {"sample.Bank": {"name": "Bank", "rule": "Block"}, "sample.Teams": {"name": "Teams", "rule": "Silent"}}}, open(path, "w"))
bad = []
def check(what, ok):
    print("ok  " if ok else "BAD ", what, flush=True)
    if not ok: bad.append(what)
def press(*keys):
    for k in keys: u.keybd_event(k, 0, 0, 0); time.sleep(0.03)
    for k in reversed(keys): u.keybd_event(k, 0, 2, 0); time.sleep(0.03)
def saved():
    time.sleep(2.3)  # Written once a second.
    return json.load(open(path))
size = ImageGrab.grab().size
u.SetCursorPos(size[0] // 2, size[1] - 5)
def look(name):
    i = ImageGrab.grab((size[0] // 2 - 260, 0, size[0] // 2 + 260, 600)).convert("RGB")
    i.save(f"{sys.argv[2]}/screen-keys-{name}.png")
    return i.convert("L").crop((80, 120, 440, 300))
def differs(a, b): return ImageStat.Stat(ImageChops.difference(a, b)).mean[0]
CTRL, ALT, SHIFT = 0x11, 0x12, 0x10

p = subprocess.Popen([sys.argv[1], "--demo", "--calm", "--seconds", "26"])
time.sleep(4)
closed = look("closed")
press(CTRL, ALT, ord("I")); time.sleep(1.5)
check("a shortcut opens the island", differs(closed, look("open")) > 5)
time.sleep(2)
check("it stays open for a while", differs(closed, look("still")) > 5)
press(CTRL, ALT, ord("I")); time.sleep(1.5)
check("and closes it", differs(closed, look("shut")) < 2)
press(CTRL, ALT, ord("Q")); time.sleep(0.5); look("quiet")
check("quiet on", saved()["quiet"]["now"])
press(CTRL, ALT, ord("Q"))
check("quiet off", not saved()["quiet"]["now"])
p.wait(40)
check("ends well", p.returncode == 0)

p = subprocess.Popen([sys.argv[1], "--demo", "--settings", "--seconds", "42"])
time.sleep(3)
look("rules")  # The code is blocked and Teams is silent, so the reminder comes first.
time.sleep(2)
h = wintypes.HWND(u.FindWindowW("FlowIslandSettings", None))
r, o = wintypes.RECT(), wintypes.POINT(0, 0)
u.GetClientRect(h, ctypes.byref(r)); u.ClientToScreen(h, ctypes.byref(o))
k = r.right / 880
def click(x, y):
    u.SetCursorPos(int(o.x + x * k), int(o.y + y * k)); time.sleep(0.2)
    u.mouse_event(2, 0, 0, 0, 0); u.mouse_event(4, 0, 0, 0, 0); time.sleep(0.8)
click(90, TABS["Search and keys"])
click(780, 404)  # The first one
press(CTRL, ALT, ord("Q"))  # In use for something else until now.
s = saved()["keys"]["map"]
check(f"new keys are taken over: {s}", s.get("Island", {}).get("key") == ord("Q") and s["Island"]["alt"] and "Quiet" not in s)
click(780, 404)
press(SHIFT, ord("A"))
time.sleep(0.3)
ImageGrab.grab((o.x, o.y, o.x + r.right, o.y + r.bottom)).save(f"{sys.argv[2]}/screen-keys-settings.png")
press(0x08)
check("Backspace removes them", "Island" not in saved()["keys"]["map"])
click(570, 152)
got = saved()["keys"]["map"].get("Search", {})
check("one click takes Alt + Space for the search", got.get("alt") and not got.get("ctrl") and got.get("key") == 32)
click(660, 152)
click(770, 152)
press(ALT, 0x20)
got = saved()["keys"]["map"].get("Search", {})
check(f"Alt + Space can be pressed in, too: {got}", got.get("alt") and not got.get("ctrl") and got.get("key") == 32)
check("and the window's own menu stays closed", not u.FindWindowW("#32768", None))
click(90, TABS["Quiet hours"])
click(810, 97)
check("quiet by the switch", saved()["quiet"]["now"])
click(90, TABS["Sound"])
click(790, 144)
check("a sound profile is saved", [q["name"] for q in saved()["profiles"]] == ["Arctis Nova 7"])
p.wait(40)
check("ends well again", p.returncode == 0)
os.remove(path)
sys.exit(len(bad))
