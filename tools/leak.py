"""Which handles grow when the search is used: python leak.py FlowIsland.exe"""
import collections, ctypes, json, os, pathlib, subprocess, sys, time
from ctypes import wintypes
k, u, nt = ctypes.WinDLL("kernel32"), ctypes.windll.user32, ctypes.windll.ntdll
k.OpenProcess.restype = k.GetCurrentProcess.restype = wintypes.HANDLE
k.GetCurrentProcess.argtypes = []
u.FindWindowW.restype = wintypes.HWND
data = pathlib.Path(os.environ["LOCALAPPDATA"], "FlowIsland"); data.mkdir(exist_ok=True)
h = u.GetSystemMetrics(1)
names = {}
def kinds(pid):
    p = wintypes.HANDLE(k.OpenProcess(0x0440, False, pid))
    size = 1 << 20; b = ctypes.create_string_buffer(size); n = wintypes.ULONG()
    r = nt.NtQueryInformationProcess(p, 51, b, size, ctypes.byref(n))
    if r: print("query failed", hex(r & 0xffffffff)); return collections.Counter()
    q = ctypes.cast(b, ctypes.POINTER(ctypes.c_size_t)); c = collections.Counter()
    for i in range(q[0]):
        at = 16 + i * 40
        handle = ctypes.c_size_t.from_buffer(b, at).value
        kind = wintypes.ULONG.from_buffer(b, at + 28).value
        if kind not in names:
            d = wintypes.HANDLE()
            if k.DuplicateHandle(p, wintypes.HANDLE(handle), wintypes.HANDLE(k.GetCurrentProcess()), ctypes.byref(d), 0, False, 2):
                t = ctypes.create_string_buffer(2048); nt.NtQueryObject(d, 2, t, 2048, None); k.CloseHandle(d)
                ln = wintypes.USHORT.from_buffer(t, 0).value; names[kind] = ctypes.wstring_at(ctypes.c_size_t.from_buffer(t, 8).value, ln // 2)
        c[names.get(kind, str(kind))] += 1
    k.CloseHandle(p); return c
def press(*keys):
    for c in keys: u.keybd_event(c, 0, 0, 0); time.sleep(0.02)
    for c in reversed(keys): u.keybd_event(c, 0, 2, 0); time.sleep(0.02)
def search(s):
    press(0x11, 0x12, 0x20); time.sleep(0.5)
    for c in s: press(ord(c)); time.sleep(0.15)
    time.sleep(0.4); press(0x1B); time.sleep(0.4)
def show(what, a, b): print(f"{what}: {sum(a.values())} -> {sum(b.values())}", {x: b[x] - a[x] for x in b if b[x] != a[x]}, flush=True)
for what, text, rounds, rest in (("only opened", "", 24, 0), ("nothing with pictures", "QXQX", 24, 0), ("files and pictures", "NO", 24, 0), ("index opened anew", "QXQX", 3, 66)):
    (data / "settings.json").write_text(json.dumps({"welcomed": True, "weather": False, "greet": False, "sound": False, "pixel_shift": False, "detailed_log": True, "keys": {"on": True}}))
    (data / "trace.txt").unlink(missing_ok=True)
    u.SetCursorPos(300, h - 300)
    p = subprocess.Popen([sys.argv[1]]); time.sleep(10)
    begin = kinds(p.pid)
    for _ in range(3): search(text)
    time.sleep(rest or 3); a = kinds(p.pid); show(what + ", first 3", begin, a)
    for _ in range(rounds): search(text); time.sleep(rest)
    time.sleep(3); b = kinds(p.pid); show(f"{what}, {rounds} more", a, b)
    if not rest:
        time.sleep(66); show("   a minute later", b, kinds(p.pid))
    subprocess.run(["taskkill", "/f", "/pid", str(p.pid)], capture_output=True)
    print(*[l for l in (data / "trace.txt").read_text(errors="replace").splitlines() if " apps in" in l or "index" in l], sep="\n", flush=True)
