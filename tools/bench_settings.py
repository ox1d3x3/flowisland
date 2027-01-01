import ctypes, json, os, pathlib, subprocess, sys, time
from ctypes import wintypes
u=ctypes.windll.user32; u.SetProcessDPIAware(); u.FindWindowW.restype=wintypes.HWND
p=ctypes.windll.psapi; k=ctypes.WinDLL("kernel32")
class M(ctypes.Structure): _fields_=[("cb",wintypes.DWORD),("f",wintypes.DWORD)]+[(n,ctypes.c_size_t) for n in ("pk","set","a","b","c","d","page","pp","private")]
d=pathlib.Path(os.environ["LOCALAPPDATA"],"FlowIsland"); d.mkdir(exist_ok=True)
def mem(q):
    m=M(); m.cb=ctypes.sizeof(m); p.GetProcessMemoryInfo(wintypes.HANDLE(int(q._handle)),ctypes.byref(m),m.cb); return m.private>>20
for turn in range(2):
  for exe in sys.argv[1:]:
    (d/"settings.json").write_text(json.dumps({"welcomed":True,"weather":False,"detailed_log":True}))
    for f in d.glob("*.txt"): f.unlink()
    q=subprocess.Popen([exe,"--demo","--seconds","40"]); time.sleep(5); a=mem(q); got=[]
    h=wintypes.HWND(u.FindWindowW("FlowIslandWindow",None)); w=u.GetSystemMetrics(0)
    for i in range(6):
        u.SetCursorPos(w//2,24); time.sleep(.3); u.PostMessageW(h,0x8002,0,0x205); time.sleep(.6)
        u.keybd_event(0x28,0,0,0); u.keybd_event(0x28,0,2,0); time.sleep(.1)
        u.keybd_event(0x0D,0,0,0); u.keybd_event(0x0D,0,2,0); time.sleep(1.2)
        s=u.FindWindowW("FlowIslandSettings",None); got.append(mem(q))
        if i<5 and s: u.PostMessageW(wintypes.HWND(s),0x10,0,0)
        time.sleep(.5)
    for i in range(20):  # the island opens and closes beside the settings
        u.SetCursorPos(w//2,24) if i%2==0 else u.SetCursorPos(5,700); time.sleep(.6)
    q.wait(60)
    print("==",exe,"memory before",a,"with settings",got)
    for f in d.glob("*.txt"):
        for l in f.read_text(errors="replace").splitlines():
            if "opening settings" in l or "late and" in l: print("  ",l,flush=True)
