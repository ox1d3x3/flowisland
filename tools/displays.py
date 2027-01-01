"""The displays: the night light through its shortcut and its switch ends up where Windows reads it, the page opens
from the taskbar menu, and the display found has its real size and rate: python displays.py FlowIsland.exe"""
import base64, ctypes, io, json, os, pathlib, subprocess, sys, time, winreg
from ctypes import wintypes
from PIL import ImageChops, ImageGrab

sys.stdout.reconfigure(encoding="utf-8")
u = ctypes.windll.user32
u.SetProcessDPIAware()
u.FindWindowW.restype = wintypes.HWND
data = pathlib.Path(os.environ["LOCALAPPDATA"], "FlowIsland")
data.mkdir(exist_ok=True)
settings = data / "settings.json"
settings.write_text(json.dumps({"welcomed": True, "weather": False, "idle": "Bright", "greet": False, "pixel_shift": False, "detailed_log": True, "keys": {"on": True}}))
ROOM = r"Software\Microsoft\Windows\CurrentVersion\CloudStore\Store\DefaultAccount\Current\default$windows.data.bluelightreduction."
STATE, STRENGTH = (ROOM + f"{n}\\windows.data.bluelightreduction.{n}" for n in ("bluelightreductionstate", "settings"))
w, h = u.GetSystemMetrics(0), u.GetSystemMetrics(1)
bad = []
def check(what, ok):
    print("ok  " if ok else "BAD ", what, flush=True)
    if not ok: bad.append(what)
def value(key):
    try:
        with winreg.OpenKey(winreg.HKEY_CURRENT_USER, key) as k: return winreg.QueryValueEx(k, "Data")[0]
    except OSError: return None
def put(key, b):
    with winreg.CreateKey(winreg.HKEY_CURRENT_USER, key) as k: winreg.SetValueEx(k, "Data", 0, winreg.REG_BINARY, b)
def lit():
    """Read another way than the program does: the mark for "on" comes first in the inner part."""
    b = value(STATE)
    return None if b is None else b[b.index(b"CB\1\0", 4) + 4:][:2] == b"\x10\0"
def until(ok, most=3):
    end = time.time() + most
    while time.time() < end:
        if ok(): return True
        time.sleep(0.1)
    return False
def look(): return ImageGrab.grab((w // 2 - 220, 0, w // 2 + 220, 600)).convert("RGB")
def tell(name, im):
    b = io.BytesIO(); im.save(b, "PNG")
    print(f"picture {name}: data:image/png;base64," + base64.b64encode(b.getvalue()).decode(), flush=True)
def press(*keys):
    for c in keys: u.keybd_event(c, 0, 0, 0); time.sleep(0.03)
    for c in reversed(keys): u.keybd_event(c, 0, 2, 0); time.sleep(0.03)
def click(x, y):
    u.SetCursorPos(x, y); time.sleep(0.3); u.mouse_event(2, 0, 0, 0, 0); time.sleep(0.03); u.mouse_event(4, 0, 0, 0, 0)

before = value(STATE), value(STRENGTH)
print("     night light at first:", *(b.hex(" ") if b else "nothing" for b in before), flush=True)
subprocess.run([sys.argv[1], "--report"], timeout=120)
report = (data / "report.txt").read_text("utf-8", errors="replace")
part = report[report.index("Displays\n"):].split("\n\n")[0]
print(part, flush=True)
class Mode(ctypes.Structure):
    _fields_ = [("name", wintypes.WCHAR * 32), ("v", wintypes.WORD * 4), ("fields", wintypes.DWORD), ("union", ctypes.c_byte * 16), ("s", wintypes.SHORT * 5), ("form", wintypes.WCHAR * 32), ("log", wintypes.WORD), ("bits", wintypes.DWORD), ("w", wintypes.DWORD), ("h", wintypes.DWORD), ("flags", wintypes.DWORD), ("hz", wintypes.DWORD), ("rest", wintypes.DWORD * 8)]
m = Mode(); m.v[2] = ctypes.sizeof(Mode)
u.EnumDisplaySettingsW(None, -1, ctypes.byref(m))
check(f"the report has the display with {m.w} x {m.h} at {m.hz} Hz", f"{m.w} × {m.h}" in part and f"{m.hz} Hz" in part)

u.SetCursorPos(300, h - 200)
time.sleep(1)
p = subprocess.Popen([sys.argv[1], "--seconds", "45"])
time.sleep(6)
closed = look()
def deep():
    b = ImageChops.difference(closed, look()).getbbox()
    return b[3] if b else 0
was = bool(lit())
press(0x11, 0x12, ord("L"))
check("the shortcut switches the night light", until(lambda: lit() is (not was)))
time.sleep(0.5); tell("switched", look().crop((0, 0, 440, 70)))
print("     now:", (value(STATE) or b"").hex(" "), flush=True)
time.sleep(1)
press(0x11, 0x12, ord("L"))
check("and back", until(lambda: lit() is was))
time.sleep(3)
u.SetCursorPos(w - 20, h - 300)
u.PostMessageW(wintypes.HWND(u.FindWindowW("FlowIslandWindow", None)), 0x8002, 0, 0x205); time.sleep(0.8)
r = wintypes.RECT(); menu = wintypes.HWND(u.FindWindowW("FlowIslandMenu", None))
u.GetWindowRect(menu, ctypes.byref(r)); k = (r.right - r.left) / 284
click(int(r.left + 200 * k), int(r.bottom - 310 * k))  # Above the quick search and This PC.
time.sleep(1.2)
check(f"the page opens from the menu: {deep()} deep", deep() > 150)
tell("page", look())
# The switch of the night light: the first line, at the right end.
s = ctypes.windll.user32.GetDpiForSystem() / 96
click(int(w / 2 + 170 * s), int(80 * s))
check("the switch on the page works", until(lambda: lit() is (not was)))
time.sleep(0.8); tell("on", look())
if not was:
    strength = value(STRENGTH)
    click(int(w / 2 + 100 * s), int(130 * s))
    check("and so does its strength", until(lambda: value(STRENGTH) != strength))
    print("     strength:", (value(STRENGTH) or b"").hex(" "), flush=True)
    time.sleep(0.5); tell("strength", look())
check("the program still runs", p.poll() is None)
p.wait(60)
check("and ends well", p.returncode == 0)
for key, b in zip((STATE, STRENGTH), before):
    if b: put(key, b)
    elif value(key) is not None:
        with winreg.OpenKey(winreg.HKEY_CURRENT_USER, key, 0, winreg.KEY_SET_VALUE) as k: winreg.DeleteValue(k, "Data")
if bad: print((data / "log.txt").read_text(errors="replace")[-3000:])
settings.unlink(missing_ok=True)
sys.exit(len(bad))
