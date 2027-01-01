"""Starting with Windows: after a move, after a no in Task Manager, and the switch itself: python startup.py FlowIsland.exe"""
import ctypes, json, os, pathlib, shutil, subprocess, sys, time, winreg as r
from ctypes import wintypes

u = ctypes.windll.user32
u.SetProcessDPIAware()
u.FindWindowW.restype = wintypes.HWND
RUN = r"Software\Microsoft\Windows\CurrentVersion\Run"
ALLOWED = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run"
home = pathlib.Path(r"C:\FlowIsland test"); home.mkdir(exist_ok=True)
exe = home / "FlowIsland.exe"; shutil.copy(sys.argv[1], exe)
data = pathlib.Path(os.environ["LOCALAPPDATA"], "FlowIsland"); data.mkdir(exist_ok=True)
(data / "settings.json").write_text(json.dumps({"welcomed": True, "weather": False, "greet": False}))
def get(key):
    try:
        with r.OpenKey(r.HKEY_CURRENT_USER, key) as k: return r.QueryValueEx(k, "FlowIsland")[0]
    except FileNotFoundError: return None
def put(key, kind, v):
    with r.CreateKey(r.HKEY_CURRENT_USER, key) as k: r.SetValueEx(k, "FlowIsland", 0, kind, v)
NAME = f"FlowIsland start ({os.environ['USERNAME']})"
def job():
    """What the job at sign-in starts."""
    r = subprocess.run(["schtasks", "/query", "/tn", NAME, "/xml"], capture_output=True, text=True, errors="replace")
    return r.stdout if r.returncode == 0 else ""
bad = []
def check(what, ok):
    print("ok  " if ok else "BAD ", what, flush=True)
    if not ok: bad.append(what)

put(RUN, r.REG_SZ, r'"C:\gone\FlowIsland.exe"')
put(ALLOWED, r.REG_BINARY, bytes([3] + [0] * 11))
p = subprocess.Popen([exe, "--settings", "--seconds", "16"])
time.sleep(5)
check("the entry follows the program", get(RUN) == f'"{exe}"')
check("no job while Task Manager says no", not job())
check("a no in Task Manager stays", get(ALLOWED)[0] == 3)
wnd, c, o = u.FindWindowW("FlowIslandSettings", None), wintypes.RECT(), wintypes.POINT(0, 0)
u.GetClientRect(wintypes.HWND(wnd), ctypes.byref(c)); u.ClientToScreen(wintypes.HWND(wnd), ctypes.byref(o)); k = c.right / 880
def switch():
    for d in (3, 1, 0): u.SetCursorPos(int(o.x + 818 * k) - d, int(o.y + at * k)); time.sleep(0.1)
    u.mouse_event(2, 0, 0, 0, 0); time.sleep(0.05); u.mouse_event(4, 0, 0, 0, 0); time.sleep(1)
for at in (274, 288, 260):  # The text above it takes one line more or less, depending on the font.
    switch()
    if get(ALLOWED) is None: break
check("the switch showed off, and on lifts the no", get(ALLOWED) is None and get(RUN) == f'"{exe}"')
check("and sets the job up", str(exe) in job() and "LogonTrigger" in job())
switch()
check("without it, no job", not job())
check("off takes the entry away", get(RUN) is None)
p.wait(30)
p = subprocess.Popen([exe, "--seconds", "4"]); p.wait(30)
check("and it stays off", get(RUN) is None)
old = pathlib.Path.home() / "Downloads" / "FlowIsland.exe"
old.parent.mkdir(exist_ok=True); shutil.copy(sys.argv[1], old)
put(RUN, r.REG_SZ, f'"{old}"')
p = subprocess.Popen([exe, "--seconds", "4"]); p.wait(30)
check("an old copy in Downloads gives way", get(RUN) == f'"{exe}"')
p = subprocess.Popen([old, "--seconds", "4"]); p.wait(30)
check("but never takes over", get(RUN) == f'"{exe}"')
old.unlink()
p = subprocess.Popen([exe, "--seconds", "4"]); p.wait(30)
check("the job is there again", str(exe) in job())
def island():
    wnd, n = u.FindWindowW("FlowIslandWindow", None), ctypes.c_ulong()
    if wnd: u.GetWindowThreadProcessId(wintypes.HWND(wnd), ctypes.byref(n))
    return n.value
def run_job(): subprocess.run(["schtasks", "/run", "/tn", NAME], check=True); time.sleep(5)
run_job()
n = island()
check("the job starts it", n)
p = subprocess.Popen([exe]); time.sleep(2)
check("and when Windows' list does as well, there is still one", p.poll() == 0 and island() == n)
if n: subprocess.run(["taskkill", "/f", "/pid", str(n)]); time.sleep(1)
put(ALLOWED, r.REG_BINARY, bytes([3] + [0] * 11))
run_job()
check("not after a no in Task Manager", not island())
with r.OpenKey(r.HKEY_CURRENT_USER, ALLOWED, 0, r.KEY_SET_VALUE) as k: r.DeleteValue(k, "FlowIsland")
subprocess.run(["schtasks", "/delete", "/f", "/tn", NAME])
with r.OpenKey(r.HKEY_CURRENT_USER, RUN, 0, r.KEY_SET_VALUE) as k: r.DeleteValue(k, "FlowIsland")
shutil.rmtree(home, ignore_errors=True)
(data / "settings.json").unlink()
sys.exit(len(bad))
