"""What is copied waits on the island and can be copied again, but nothing that was marked as
private: python clipboard.py FlowIsland.exe"""
import base64, ctypes, io, json, os, pathlib, struct, subprocess, sys, time
from ctypes import wintypes
from PIL import Image, ImageChops, ImageGrab

u, k = ctypes.windll.user32, ctypes.windll.kernel32
u.SetProcessDPIAware()
k.GlobalAlloc.restype = k.GlobalLock.restype = u.GetClipboardData.restype = ctypes.c_void_p
k.GlobalAlloc.argtypes = [wintypes.UINT, ctypes.c_size_t]
k.GlobalLock.argtypes = k.GlobalUnlock.argtypes = [ctypes.c_void_p]
u.SetClipboardData.argtypes = [wintypes.UINT, ctypes.c_void_p]
u.OpenClipboard.argtypes = [wintypes.HWND]
u.CreateWindowExW.restype = u.GetOpenClipboardWindow.restype = wintypes.HWND
me = wintypes.HWND(u.CreateWindowExW(0, "STATIC", "copy", 0, 0, 0, 0, 0, None, None, None, None))
data = pathlib.Path(os.environ["LOCALAPPDATA"], "FlowIsland")
data.mkdir(exist_ok=True)
settings = data / "settings.json"
settings.write_text(json.dumps({"welcomed": True, "weather": False, "idle": "Bright", "greet": False, "pixel_shift": False, "detailed_log": True, "keys": {"on": True}}))
w, h = u.GetSystemMetrics(0), u.GetSystemMetrics(1)
bad = []
msg = wintypes.MSG()
def rest(s):
    """A program that owns the clipboard is told when another one takes it, and has to answer."""
    end = time.time() + s
    while True:
        while u.PeekMessageW(ctypes.byref(msg), None, 0, 0, 1): u.DispatchMessageW(ctypes.byref(msg))
        if time.time() >= end: return
        time.sleep(0.01)
def check(what, ok):
    print("ok  " if ok else "BAD ", what, flush=True)
    if not ok: bad.append(what)
def opened():
    for _ in range(40):
        if u.OpenClipboard(me): return
        rest(0.05)
    who, name = wintypes.HWND(u.GetOpenClipboardWindow()), ctypes.create_unicode_buffer(64)
    u.GetClassNameW(who, name, 64)
    sys.exit(f"the clipboard doesn't open, {name.value or 'nobody'} has it")
def copy(*forms, held=0):
    opened(); u.EmptyClipboard()
    for f, b in forms:
        m = k.GlobalAlloc(2, len(b)); ctypes.memmove(k.GlobalLock(m), b, len(b)); k.GlobalUnlock(m)
        if not u.SetClipboardData(f, m): print("could not put", f)
    u.CloseClipboard()
    if held: opened(); rest(held); u.CloseClipboard()  # Nobody else can look at it meanwhile.
    rest(0.8 + held)
def text():
    opened()
    m = u.GetClipboardData(13)
    s = ctypes.wstring_at(k.GlobalLock(m)) if m else None
    if m: k.GlobalUnlock(m)
    u.CloseClipboard()
    return s
plain = lambda s: (13, (s + "\0").encode("utf-16-le"))
def look(): return ImageGrab.grab((w // 2 - 220, 0, w // 2 + 220, 600)).convert("RGB")
def tell(name, im):
    b = io.BytesIO(); im.save(b, "PNG")
    print(f"picture {name}: data:image/png;base64," + base64.b64encode(b.getvalue()).decode(), flush=True)
def deep():
    b = ImageChops.difference(bare, look()).getbbox()
    return b[3] if b else 0
def press(*keys):
    for c in keys: u.keybd_event(c, 0, 0, 0); rest(0.03)
    for c in reversed(keys): u.keybd_event(c, 0, 2, 0); rest(0.03)
    rest(1.5)
def row(n):
    u.SetCursorPos(w // 2 - 40, 8 + 50 + 46 * n + 23); rest(0.3)
    u.mouse_event(2, 0, 0, 0, 0); u.mouse_event(4, 0, 0, 0, 0); rest(1.2)
    u.SetCursorPos(300, h - 200); rest(1.5)
SHOW = (0x11, 0x12, ord("C"))

u.SetCursorPos(300, h - 200)
copy(plain("from before the start"))
bare = look()
p = subprocess.Popen([sys.argv[1], "--seconds", "37"])
rest(5)
copy(plain("the first text"))
copy(plain("a second one\nwith two lines"), held=1)
copy(plain("a password"), (u.RegisterClipboardFormatW("ExcludeClipboardContentFromMonitorProcessing"), b"\0\0\0\0"))
copy(plain("another password"), (u.RegisterClipboardFormatW("CanIncludeInClipboardHistory"), b"\0\0\0\0"))
head = struct.pack("<IiiHHIIiiII", 40, 64, 32, 1, 32, 0, 64 * 32 * 4, 0, 0, 0, 0)
copy((8, head + bytes([40, 120, 220, 0]) * (64 * 32)))
press(*SHOW)
d = deep()
tell("list", look().crop((0, 0, 440, 300)))
check(f"the list has three things: {d} deep", abs(d - (8 + 50 + 3 * 46 + 40 + 14)) < 6)
row(2)
check("the oldest is copied again", text() == "the first text")
check("and the list closes", deep() < 60)
press(*SHOW)
row(1)
i = ImageGrab.grabclipboard()
check(f"the picture is copied again: {i}", isinstance(i, Image.Image) and i.size == (64, 32) and i.convert("RGB").getpixel((5, 5)) == (220, 120, 40))
press(*SHOW)
d = deep()
check(f"and nothing is there twice: {d} deep", abs(d - (8 + 50 + 3 * 46 + 40 + 14)) < 6)
p.wait(60)
words = "".join((data / n).read_text(errors="replace") for n in ("trace.txt", "log.txt", "settings.json"))
check("nothing of it is written down", not any(s in words for s in ("first text", "second one", "password")))
for n in ("trace.txt", "settings.json"): (data / n).unlink(missing_ok=True)
sys.exit(len(bad))
