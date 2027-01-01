"""Opens and closes everything over and over, and checks that nothing is left behind each time and that
doing nothing costs next to nothing: python soak.py FlowIsland.exe [ROUNDS]"""
import ctypes, json, os, pathlib, subprocess, sys, time
from ctypes import wintypes

k, u, ps = ctypes.WinDLL("kernel32"), ctypes.windll.user32, ctypes.windll.psapi
u.SetProcessDPIAware()
u.FindWindowW.restype = wintypes.HWND
class Memory(ctypes.Structure):
    _fields_ = [("cb", wintypes.DWORD), ("faults", wintypes.DWORD)] + [(n, ctypes.c_size_t) for n in ("peak", "set", "a", "b", "c", "d", "page", "peakpage", "private")]
data = pathlib.Path(os.environ["LOCALAPPDATA"], "FlowIsland"); data.mkdir(exist_ok=True)
settings, log = data / "settings.json", data / "log.txt"
settings.write_text(json.dumps({"welcomed": True, "weather": False, "greet": False, "sound": False, "pixel_shift": False, "keys": {"on": True}}))
old = len(log.read_text(errors="replace")) if log.exists() else 0
rounds = int(sys.argv[2]) if len(sys.argv) > 2 else 24
w, h = u.GetSystemMetrics(0), u.GetSystemMetrics(1)
bad = []
def check(what, ok):
    print("ok  " if ok else "BAD ", what, flush=True)
    if not ok: bad.append(what)
def find(name): return u.FindWindowW(name, None)
def away(): u.SetCursorPos(300, h - 300)
def press(*keys):
    for c in keys: u.keybd_event(c, 0, 0, 0); time.sleep(0.02)
    for c in reversed(keys): u.keybd_event(c, 0, 2, 0); time.sleep(0.02)
def until(f, s=3):
    end = time.time() + s
    while time.time() < end:
        if f(): return True
        time.sleep(0.02)
    return False

away()
p = subprocess.Popen([sys.argv[1]])
here = wintypes.HANDLE(int(p._handle))
begun = time.time(); time.sleep(12)
def holds():
    m = Memory(); m.cb = ctypes.sizeof(m); ps.GetProcessMemoryInfo(here, ctypes.byref(m), m.cb)
    n = wintypes.DWORD(); k.GetProcessHandleCount(here, ctypes.byref(n))
    return {"MB": m.private / 2**20, "handles": n.value, "GDI": u.GetGuiResources(here, 0), "USER": u.GetGuiResources(here, 1)}
def cpu():
    t = [wintypes.FILETIME() for _ in range(4)]
    k.GetProcessTimes(here, *map(ctypes.byref, t))
    return sum(x.dwHighDateTime << 32 | x.dwLowDateTime for x in t[2:]) / 1e7
def show(d): return ", ".join(f"{v:.0f} {n}" for n, v in d.items())
opened = [0, 0, 0, 0]
def round_():
    for x in (3, 0): u.SetCursorPos(w // 2 - x, 24); time.sleep(0.05)  # The open island.
    time.sleep(0.5); away(); time.sleep(0.7)
    press(0x11, 0x12, ord("C")); time.sleep(0.4); press(0x11, 0x12, ord("C")); time.sleep(0.3)  # A page of it.
    press(0x11, 0x12, 0x20); opened[2] += until(lambda: find("FlowIslandSearch") and u.GetForegroundWindow() == find("FlowIslandSearch"))  # The search.
    for c in "NO": press(ord(c)); time.sleep(0.15)
    time.sleep(0.4); press(0x1B); opened[3] += until(lambda: not find("FlowIslandSearch")); time.sleep(0.1)
    u.PostMessageW(find("FlowIslandWindow"), 0x8002, 0, 0x205)  # The menu, as from the taskbar.
    opened[0] += until(lambda: find("FlowIslandMenu") and u.IsWindowVisible(find("FlowIslandMenu"))); time.sleep(0.2)
    for c in (0x26, 0x26, 0x26, 0x0D): press(c)  # Settings, third from below.
    opened[1] += until(lambda: find("FlowIslandSettings")); time.sleep(0.3)
    if find("FlowIslandSettings"): u.PostMessageW(find("FlowIslandSettings"), 0x10, 0, 0)
    until(lambda: not find("FlowIslandSettings")); time.sleep(0.2)

for _ in range(6): round_()  # What is kept for later is there after a few.
# Windows' index of files takes about 110 handles once, some two minutes after it was first asked, and then no more.
time.sleep(max(4, begun + 210 - time.time())); first = holds()
print("     after 6 rounds:", show(first), flush=True)
for _ in range(rounds): round_()
time.sleep(4); last = holds()
print(f"     after {rounds} more:", show(last), flush=True)
check(f"the menu, the settings and the search opened, and the search went, each time: {opened} of {rounds + 6}", min(opened) >= rounds + 4)
for name, room in (("MB", 10), ("handles", rounds), ("GDI", rounds // 3), ("USER", rounds // 3)):
    check(f"{name} stay as they are: {last[name] - first[name]:+.1f}", last[name] - first[name] <= room)
before = cpu(); time.sleep(20); part = (cpu() - before) / 20 * 100
check(f"at rest it takes {part:.2f}% of one processor core", part < 2)
check("it still runs", p.poll() is None)
subprocess.run(["taskkill", "/f", "/pid", str(p.pid)], capture_output=True)
new = log.read_text(errors="replace")[old:]
check("nothing got stuck", not any(s in new for s in ("stuck:", "no answer for", "crash")))
if bad: print(new[-3000:])
settings.unlink(missing_ok=True)
sys.exit(len(bad))
