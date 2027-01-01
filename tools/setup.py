"""Presses "Set it up" on the first start and "Put it back" in the settings, and asks Windows whether
its pop-ups really stop and come back: python setup.py FlowIsland.exe"""
import ctypes, json, os, pathlib, subprocess, sys, time
from tabs import TABS
from ctypes import wintypes

u, n = ctypes.windll.user32, ctypes.windll.ntdll
u.SetProcessDPIAware()
u.FindWindowW.restype = wintypes.HWND
u.GetDpiForWindow.argtypes = [wintypes.HWND]
u.GetClientRect.argtypes = [wintypes.HWND, ctypes.c_void_p]
u.ClientToScreen.argtypes = [wintypes.HWND, ctypes.c_void_p]
data = pathlib.Path(os.environ["LOCALAPPDATA"], "FlowIsland"); data.mkdir(exist_ok=True)
file = data / "settings.json"
def now():
    """What Windows does at this moment: 0 pop-ups, 1 only important ones, 2 only alarms."""
    name, stamp, size, b = ctypes.c_uint64(0x0D83063EA3BF1C75), wintypes.DWORD(), wintypes.DWORD(4), (ctypes.c_ubyte * 4)()
    n.NtQueryWnfStateData(ctypes.byref(name), None, None, ctypes.byref(stamp), b, ctypes.byref(size))
    return b[0]
def click(x, y):
    for d in (3, 1, 0): u.SetCursorPos(int(x) - d, int(y)); time.sleep(0.1)
    u.mouse_event(2, 0, 0, 0, 0); time.sleep(0.05); u.mouse_event(4, 0, 0, 0, 0); time.sleep(1.5)
def becomes(want):
    """Windows follows about half a second later, and the first time on a fresh machine much later."""
    begin = time.time()
    while now() != want and time.time() < begin + 15: time.sleep(0.1)
    print(f"     {now()} after {time.time() - begin:.1f} s", flush=True)
    time.sleep(0.5); return now() == want
bad = []
def check(what, ok):
    print("ok  " if ok else "BAD ", what, flush=True)
    if not ok: bad.append(what)

# With the weather on, as at anyone's first start: Windows' question about the place must not cover the card.
file.unlink(missing_ok=True)
print("before", now())
p = subprocess.Popen([sys.argv[1], "--seconds", "12"])
time.sleep(5)
k = u.GetDpiForWindow(u.FindWindowW("FlowIslandWindow", None)) / 96
click(u.GetSystemMetrics(0) / 2 - 125 * k, 136 * k)
check(f"one press on the first card stops Windows' pop-ups: {now()}", becomes(1))
p.wait(30)
print(*(data / "log.txt").read_text(errors="replace").splitlines()[-6:], sep="\n")
s = json.loads(file.read_text())
check(f"it remembers what was there: {s.get('popups_before')}", bool(s.get("popups_before")) and s.get("welcomed"))
next(i for i in s["items"] if i["what"] == "Weather")["when"] = "Off"; file.write_text(json.dumps(s))
p = subprocess.Popen([sys.argv[1], "--settings", "--seconds", "24"])
time.sleep(5)
wnd, r, o = u.FindWindowW("FlowIslandSettings", None), wintypes.RECT(), wintypes.POINT(0, 0)
u.GetClientRect(wnd, ctypes.byref(r)); u.ClientToScreen(wnd, ctypes.byref(o)); k = r.right / 880
click(o.x + 78 * k, o.y + TABS["Alerts"] * k)
click(o.x + 795 * k, o.y + 126 * k)
check(f"another press brings them back: {now()}", becomes(0))
click(o.x + 795 * k, o.y + 126 * k)
check(f"and the next stops them again: {now()}", becomes(1))
click(o.x + 795 * k, o.y + 126 * k)
check(f"and brings them back: {now()}", becomes(0))
p.wait(30)
check("and it is forgotten", json.loads(file.read_text()).get("popups_before") is None)
print(*(data / "log.txt").read_text(errors="replace").splitlines()[-8:], sep="\n")
file.unlink()
sys.exit(len(bad))
