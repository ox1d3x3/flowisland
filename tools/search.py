"""The quick search: its shortcut takes the keyboard, a sum is copied, a timer starts, an app from the
Start menu opens, and the keyboard goes back: python search.py FlowIsland.exe"""
import base64, ctypes, io, json, os, pathlib, subprocess, sys, time
from ctypes import wintypes
from PIL import ImageChops, ImageGrab

u, k = ctypes.windll.user32, ctypes.windll.kernel32
u.SetProcessDPIAware()
for f in (u.FindWindowW, u.GetForegroundWindow): f.restype = wintypes.HWND
k.GlobalLock.restype = u.GetClipboardData.restype = ctypes.c_void_p
k.GlobalLock.argtypes = k.GlobalUnlock.argtypes = [ctypes.c_void_p]
data = pathlib.Path(os.environ["LOCALAPPDATA"], "FlowIsland")
data.mkdir(exist_ok=True)
settings, trace = data / "settings.json", data / "trace.txt"
trace.unlink(missing_ok=True)
settings.write_text(json.dumps({"welcomed": True, "weather": False, "idle": "Bright", "greet": False, "pixel_shift": False, "detailed_log": True, "keys": {"on": True}}))
done = pathlib.Path(os.environ["TEMP"], "zebra-was-here.txt")
done.unlink(missing_ok=True)
link = pathlib.Path(os.environ["APPDATA"], "Microsoft/Windows/Start Menu/Programs/Zebra crossing.lnk")
link.parent.mkdir(parents=True, exist_ok=True)
subprocess.run(["powershell", "-NoProfile", "-Command", f"$s = (New-Object -ComObject WScript.Shell).CreateShortcut('{link}'); $s.TargetPath = \"$env:windir\\System32\\cmd.exe\"; $s.Arguments = '/c echo here> \"{done}\"'; $s.Save()"], check=True)
w, h = u.GetSystemMetrics(0), u.GetSystemMetrics(1)
bad = []
def check(what, ok):
    print("ok  " if ok else "BAD ", what, flush=True)
    if not ok: bad.append(what)
def look(): return ImageGrab.grab((w // 2 - 220, 0, w // 2 + 220, 500)).convert("RGB")
def tell(name, im):
    b = io.BytesIO(); im.save(b, "PNG")
    print(f"picture {name}: data:image/png;base64," + base64.b64encode(b.getvalue()).decode(), flush=True)
def deep():
    b = ImageChops.difference(bare, look()).getbbox()
    return b[3] if b else 0
def until(ok, most):
    end = time.time() + most
    while time.time() < end:
        if ok(): return True
        time.sleep(0.1)
    return False
def press(*keys):
    for c in keys: u.keybd_event(c, 0, 0, 0); time.sleep(0.03)
    for c in reversed(keys): u.keybd_event(c, 0, 2, 0); time.sleep(0.03)
def write(s):
    for c in s:
        v = u.VkKeyScanW(ord(c)); press(*([0x10] if v >> 8 & 1 else []), v & 0xff)
    time.sleep(0.6)
def text():
    for _ in range(40):
        if u.OpenClipboard(None): break
        time.sleep(0.05)
    m = u.GetClipboardData(13)
    s = ctypes.wstring_at(k.GlobalLock(m)) if m else None
    if m: k.GlobalUnlock(m)
    u.CloseClipboard()
    return s
ENTER, ESC = 0x0D, 0x1B
island = lambda: u.FindWindowW("FlowIslandWindow", None)
ours = lambda: u.GetForegroundWindow() == island()
def ask(): press(0x11, 0x12, 0x20); return until(ours, 2)

u.SetCursorPos(300, h - 200); time.sleep(1)
bare = look()
# Something that has the keyboard first.
pad = subprocess.Popen([sys.executable, "-c", "import tkinter as t; r = t.Tk(); r.geometry('300x200+60+400'); r.focus_force(); r.mainloop()"])
time.sleep(3)
p = subprocess.Popen([sys.argv[1], "--seconds", "45"])
time.sleep(4)
u.SetCursorPos(200, 520); u.mouse_event(2, 0, 0, 0, 0); u.mouse_event(4, 0, 0, 0, 0); time.sleep(0.5)
before = u.GetForegroundWindow()
check("the shortcut takes the keyboard", ask())
time.sleep(0.6)
check(f"the search is open: {deep()} deep", 100 < deep() < 170)
press(ESC); time.sleep(0.8)
check("Escape closes it", deep() < 60)
check("and gives the keyboard back", u.GetForegroundWindow() == before)
ask(); write("12*12+1%")
tell("sum", look().crop((0, 0, 440, 180)))
press(ENTER); time.sleep(0.8)
check(f"a sum is copied: {text()}", text() == "145.44")
check("and the keyboard is back again", u.GetForegroundWindow() == before)
time.sleep(2)
ask(); write("zebra"); time.sleep(1.5)
tell("app", look().crop((0, 0, 440, 260)))
press(ENTER)
check("an app from the Start menu opens", until(done.exists, 8))
time.sleep(1)
ask(); write("10 min")
tell("timer", look().crop((0, 0, 440, 180)))
press(ENTER); time.sleep(1.2)
check("a timer runs on the closed island", 20 < deep() < 60)
tell("running", look().crop((100, 0, 340, 60)))
ask(); write("canc"); press(ENTER); time.sleep(0.8)
ask(); time.sleep(0.5)
check("it is open again", deep() > 100)
u.SetCursorPos(200, 520); u.mouse_event(2, 0, 0, 0, 0); u.mouse_event(4, 0, 0, 0, 0)
check("a click elsewhere closes it", until(lambda: deep() < 60, 3))
p.wait(60); pad.kill()
used = json.loads(settings.read_text()).get("used")
check(f"the app is counted once: {used}", used and list(used.values()) == [1])
words = trace.read_text(errors="replace") + (data / "log.txt").read_text(errors="replace")
check("nothing typed is in a log", "zebra" not in words.lower() and "12*12" not in words)
print([l for l in words.splitlines() if " apps in " in l][:1])
for f in (settings, trace, link, done): f.unlink(missing_ok=True)
sys.exit(len(bad))
