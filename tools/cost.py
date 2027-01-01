"""What a running island costs: python cost.py FlowIsland.exe
Processor time, memory and handles while idle, with music, and after Settings was opened many times."""
import ctypes, json, os, subprocess, sys, time
from ctypes import wintypes

k, u, p = ctypes.WinDLL("kernel32"), ctypes.windll.user32, ctypes.windll.psapi
u.SetProcessDPIAware()
u.FindWindowW.restype = wintypes.HANDLE
class Memory(ctypes.Structure):
    _fields_ = [("cb", wintypes.DWORD), ("faults", wintypes.DWORD)] + [(n, ctypes.c_size_t) for n in ("peak", "set", "a", "b", "c", "d", "page", "peakpage", "private")]
class Run:
    def __init__(s, *a):
        s.p = subprocess.Popen([sys.argv[1], *a]); s.h = wintypes.HANDLE(int(s.p._handle)); time.sleep(6)
    def cpu(s):
        t = [wintypes.FILETIME() for _ in range(4)]
        k.GetProcessTimes(s.h, *map(ctypes.byref, t))
        return sum(x.dwHighDateTime << 32 | x.dwLowDateTime for x in t[2:]) / 1e7
    def part(s, secs=12):
        a = s.cpu(); time.sleep(secs); return f"{(s.cpu() - a) / secs * 100:.2f}% of one core"
    def holds(s):
        m = Memory(); m.cb = ctypes.sizeof(m); p.GetProcessMemoryInfo(s.h, ctypes.byref(m), m.cb)
        n = wintypes.DWORD(); k.GetProcessHandleCount(s.h, ctypes.byref(n))
        return m.private >> 20, n.value, u.GetGuiResources(s.h, 0), u.GetGuiResources(s.h, 1)
    def end(s): s.p.terminate(); s.p.wait(); time.sleep(1)

d = os.path.join(os.environ["LOCALAPPDATA"], "FlowIsland"); os.makedirs(d, exist_ok=True)
keep = os.path.join(d, "settings.json")
def settings(**a): open(keep, "w").write(json.dumps({"weather": False, "welcomed": True, "sound": False, "greet": False, **a}))
w = u.GetSystemMetrics(0)
def key(c): u.keybd_event(c, 0, 0, 0); time.sleep(0.03); u.keybd_event(c, 0, 2, 0); time.sleep(0.15)
u.SetCursorPos(5, u.GetSystemMetrics(1) // 2)

settings(); r = Run(); print("idle:", r.part(30), "MB, handles, GDI, USER:", r.holds(), flush=True); r.end()
settings(load=True, load_gpu=True, load_memory=True, load_net=True)
r = Run(); print("idle with all four readings:", r.part(30), r.holds(), flush=True); r.end()
settings(); r = Run("--demo", "--calm"); print("with music:", r.part(), r.holds(), flush=True)
def menu(): u.SetCursorPos(w // 2, 24); time.sleep(0.2); u.PostMessageW(wintypes.HANDLE(u.FindWindowW("FlowIslandWindow", None)), 0x8002, 0, 0x205); time.sleep(0.4)
for n in (5, 10, 10):
    for i in range(n): menu(); key(0x1B); time.sleep(0.2)
    print("menu opened and closed, USER objects by kind:", r.holds(), flush=True)
bad = 0
for i in range(30):
    menu()
    key(0x26); key(0x26); key(0x26); key(0x0D); time.sleep(0.4)  # Third from below.
    h = u.FindWindowW("FlowIslandSettings", None)
    if not h: bad += 1
    else: u.PostMessageW(wintypes.HANDLE(h), 0x10, 0, 0)
    u.SetCursorPos(5, u.GetSystemMetrics(1) // 2); time.sleep(0.3)
    if i in (4, 14, 29): time.sleep(1); print(f"Settings opened {i + 1} times ({bad} did not):", r.holds(), flush=True)
r.end()
