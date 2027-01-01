"""The search in its own bar in the middle of the screen: it comes, unfolds, answers, goes, and gives the
keyboard back: python bar.py FlowIsland.exe"""
import base64, ctypes, io, json, os, pathlib, re, subprocess, sys, time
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
# Where the search opens is left out: the middle is what comes without a choice.
settings.write_text(json.dumps({"welcomed": True, "weather": False, "idle": "Bright", "greet": False, "pixel_shift": False, "detailed_log": True, "hover": False, "keys": {"on": False}}))
w, h = u.GetSystemMetrics(0), u.GetSystemMetrics(1)
s = ctypes.windll.user32.GetDpiForSystem() / 96
bad = []
def check(what, ok):
    print("ok  " if ok else "BAD ", what, flush=True)
    if not ok: bad.append(what)
def grab(): return ImageGrab.grab((0, 0, w, h)).convert("RGB")
def tell(name, im):
    b = io.BytesIO(); im.save(b, "PNG")
    print(f"picture {name}: data:image/png;base64," + base64.b64encode(b.getvalue()).decode(), flush=True)
def box(im=None, top=70):
    """Where the screen is different below the island: left, top, right, bottom. The shadow is too faint to count."""
    d = ImageChops.difference(bare, im or grab()).convert("L").point(lambda v: 255 * (v > 40)).crop((0, top, w, h - 60)).getbbox()
    return d and (d[0], d[1] + top, d[2], d[3] + top)
def until(ok, most=3):
    end = time.time() + most
    while time.time() < end:
        if ok(): return True
        time.sleep(0.03)
    return False
def press(*keys):
    for c in keys: u.keybd_event(c, 0, 0, 0); time.sleep(0.03)
    for c in reversed(keys): u.keybd_event(c, 0, 2, 0); time.sleep(0.03)
def write(t):
    for c in t:
        v = u.VkKeyScanW(ord(c)); press(*([0x10] if v >> 8 & 1 else []), v & 0xff)
    time.sleep(0.7)
def click(x, y):
    u.SetCursorPos(int(x), int(y)); time.sleep(0.15)
    u.mouse_event(2, 0, 0, 0, 0); u.mouse_event(4, 0, 0, 0, 0); time.sleep(0.5)
def text():
    for _ in range(40):
        if u.OpenClipboard(None): break
        time.sleep(0.05)
    m = u.GetClipboardData(13)
    t = ctypes.wstring_at(k.GlobalLock(m)) if m else None
    if m: k.GlobalUnlock(m)
    u.CloseClipboard()
    return t
ENTER, ESC = 0x0D, 0x1B
bar = lambda: u.FindWindowW("FlowIslandSearch", None)
ours = lambda: bool(bar()) and u.GetForegroundWindow() == bar()
gone = lambda: not bar()
def ask(wait=0.8):
    press(0x11, 0x12, 0x20); ok = until(ours, 2); time.sleep(wait); return ok
deep = lambda: (lambda b: (b[3] - b[1]) / s if b else 0)(box())
def near(x, y, by): return abs(x - y) <= by

# One plain colour behind everything, so that only the bar can make a difference.
pad = subprocess.Popen([sys.executable, "-c", "import tkinter as t; r = t.Tk(); r.overrideredirect(1); r.configure(bg='#8090a0'); r.geometry('%dx%d+0+0' % (r.winfo_screenwidth(), r.winfo_screenheight() - 60)); r.update(); r.focus_force(); r.mainloop()"])
time.sleep(3)
p = subprocess.Popen([sys.argv[1], "--seconds", "75"])
time.sleep(4)
click(60, 190)
u.SetCursorPos(20, h - 90); time.sleep(0.5)
before = u.GetForegroundWindow()
bare = grab()

press(0x11, 0x12, 0x20)
way = []
end = time.time() + 1.0
while time.time() < end: way.append(box())
wide = sorted({b[2] - b[0] for b in way if b})
print("     widths on its way:", wide)
check("the shortcut opens a bar that has the keyboard", ours())
check("it grows on its way in", len(wide) > 2 and wide[0] < 0.9 * wide[-1])
time.sleep(0.5)
b = box(); tell("folded", grab().resize((w // 2, h // 2)))
check(f"it is in the middle: {b}", b and near((b[0] + b[2]) / 2, w / 2, 3) and near(b[2] - b[0], 700 * s, 6) and h * 0.08 < b[1] < h * 0.5)
check(f"only the field shows: {deep():.0f} high", near(deep(), 64, 4))
press(ENTER); time.sleep(0.7)
check(f"Enter opens nothing that is not seen, but shows what there is: {deep():.0f}", ours() and deep() > 150)
press(ESC)
check("Escape closes it", until(gone, 2))
check("and gives the keyboard back", until(lambda: u.GetForegroundWindow() == before, 1))
time.sleep(0.3); check("nothing is left on the screen", box() is None)

ask(); write("12*12+1%")
b2 = box(); tell("sum", grab().crop((b2[0] - 40, b2[1] - 40, b2[2] + 40, b2[3] + 40)) if b2 else grab())
check(f"results unfold: {deep():.0f}", deep() > 150)
check("while the field stays where it was", b2 and near(b2[1], b[1], 2))
for _ in range(8): press(8)
time.sleep(0.8); check(f"and fold up with the last letter: {deep():.0f}", near(deep(), 64, 4))
write("12*12+1%"); press(ENTER)
check("Enter closes it", until(gone, 2))
time.sleep(0.3); check(f"the sum is copied: {text()}", text() == "145.44")
check("and the keyboard is back again", u.GetForegroundWindow() == before)

time.sleep(2)
ask(0); press(ESC); time.sleep(0.06); press(0x11, 0x12, 0x20); time.sleep(1)
check("called back on its way out, it stays", ours() and near(deep(), 64, 4))
press(0x11, 0x12, 0x20)
check("the shortcut closes it, too", until(gone, 2))

ask(); click(b[2] - 60 * s, (b[1] + b[3]) / 2)
check(f"a click shows suggestions: {deep():.0f}", ours() and deep() > 150)
click(b[0] + 390 * s, b[1] + 78 * s)  # Windows' settings
tell("settings", grab().crop((b[0] - 40, b[1] - 40, b[2] + 40, min(h, b[1] + 560))))
full = deep(); check(f"a click on a kind shows all of it: {full:.0f}", full > 400)
one = grab(); u.mouse_event(0x0800, 0, 0, ctypes.c_uint32(-360).value, 0); time.sleep(0.8)
check("the wheel moves the list", ImageChops.difference(one, grab()).crop((b[0], b[1] + int(120 * s), b[2], b[1] + int(440 * s))).getbbox() is not None)
click(60, 190)
check("a click elsewhere closes it", until(gone, 2))

u.SetCursorPos(20, h - 90); time.sleep(0.5)
ask(); write("weather")
press(ENTER); time.sleep(1.2)
island = box(top=0)
check(f"a page of the island opens there, and the bar is gone: {island}", gone() and island and island[1] < 60 and island[3] > 100)
p.wait(90); pad.kill()
check("it ends well", p.returncode == 0)
words = trace.read_text(errors="replace") + (data / "log.txt").read_text(errors="replace")
print(*[l for l in words.splitlines() if any(x in l for x in ("search bar: made", "slow:", "stuck:", "no search bar"))], sep="\n")
check("it was made each time", "no search bar" not in words)
made = [int(x) for x in re.findall(r"search bar: made in (\d+) ms", words)]
check(f"and quickly: {made} ms", made and sorted(made)[len(made) // 2] < 120)
for f in (settings, trace): f.unlink(missing_ok=True)
sys.exit(len(bad))
