"""Installs FlowIsland the way people do, looks at what Windows then knows about it, and removes it
again: python install_test.py FlowIsland.exe SHOTS

From Downloads it goes to Program Files without a question. From a folder of the user's own it asks."""
import ctypes, json, os, pathlib, shutil, subprocess, sys, time, winreg
from ctypes import wintypes
from PIL import ImageGrab

u, k32 = ctypes.windll.user32, ctypes.windll.kernel32
u.SetProcessDPIAware()
u.FindWindowW.restype = wintypes.HWND
k32.OpenProcess.restype = wintypes.HANDLE
data = pathlib.Path(os.environ["LOCALAPPDATA"], "FlowIsland")
menu = r"Microsoft\Windows\Start Menu\Programs\FlowIsland.lnk"
ours, all_users = pathlib.Path(os.environ["APPDATA"], menu), pathlib.Path(os.environ["ProgramData"], menu)
usual = pathlib.Path(os.environ["ProgramFiles"], "FlowIsland", "FlowIsland.exe")
ME, ALL = winreg.HKEY_CURRENT_USER, winreg.HKEY_LOCAL_MACHINE
ENTRY, NAMED = r"Uninstall\FlowIsland", r"App Paths\FlowIsland.exe"
def value(root, key, name=""):
    try:
        with winreg.OpenKey(root, r"Software\Microsoft\Windows\CurrentVersion" + "\\" + key) as k: return winreg.QueryValueEx(k, name)[0]
    except OSError: return None
def window(name="FlowIslandWindow"): return u.FindWindowW(name, None)
def path_of(h):
    pid, b, n = wintypes.DWORD(), ctypes.create_unicode_buffer(600), wintypes.DWORD(600)
    u.GetWindowThreadProcessId(wintypes.HWND(h), ctypes.byref(pid))
    p = k32.OpenProcess(0x1000, False, pid.value)
    k32.QueryFullProcessImageNameW(wintypes.HANDLE(p), 0, b, ctypes.byref(n)); k32.CloseHandle(wintypes.HANDLE(p))
    return pathlib.Path(b.value or "nothing")
def wait(f, secs=15):
    end = time.time() + secs
    while not f() and time.time() < end: time.sleep(0.2)
    return f()
def jobs(): return [not subprocess.run(["schtasks", "/query", "/tn", n], capture_output=True).returncode for n in ("FlowIsland update", "FlowIsland undo")]
def click(x, y):
    h, r, o = wintypes.HWND(window("FlowIslandSettings")), wintypes.RECT(), wintypes.POINT(0, 0)
    u.GetClientRect(h, ctypes.byref(r)), u.ClientToScreen(h, ctypes.byref(o))
    for d in (3, 0): u.SetCursorPos(int(o.x + x * r.right / 880) - d, int(o.y + y * r.right / 880)); time.sleep(0.15)
    u.mouse_event(2, 0, 0, 0, 0); time.sleep(0.05); u.mouse_event(4, 0, 0, 0, 0); time.sleep(1)
bad = []
def check(what, ok):
    print("ok  " if ok else "BAD ", what, flush=True)
    if not ok: bad.append(what)
def start(folder):
    folder.mkdir(parents=True, exist_ok=True)
    shutil.copy(sys.argv[1], folder / "FlowIsland.exe")
    # Anyone may put a file beside a download. Windows' own must be used, or this would not start.
    (folder / "dwrite.dll").write_bytes(b"not a library")
    data.mkdir(exist_ok=True)
    (data / "settings.json").write_text(json.dumps({"welcomed": True, "weather": False, "greet": False}))
    p = subprocess.Popen([folder / "FlowIsland.exe", "--settings", "--seconds", "60"])
    check(f"it runs from {folder}", wait(lambda: window("FlowIslandSettings")))
    time.sleep(2)
    return p
def remove(root, exe):
    quiet = value(root, ENTRY, "QuietUninstallString")
    code = subprocess.run(quiet, timeout=60).returncode
    check(f"{quiet} starts well: {code}", code == 0)
    gone = wait(lambda: not exe.exists(), 40)
    time.sleep(2)
    check("nothing is left of the program", gone and not window() and not ours.exists() and not all_users.exists() and not any(jobs())
          and all(value(r, *v) is None for r in (ME, ALL) for v in ((ENTRY, "DisplayName"), (NAMED,))) and value(ME, "Run", "FlowIsland") is None)
    check("the settings are still there", (data / "settings.json").exists())

loads = pathlib.Path.home() / "Downloads" / "FlowIsland test"
start(loads)
click(770, 127)  # Install permanently
check("from Downloads it goes to Program Files at once", wait(lambda: usual.exists() and all_users.exists()))
check("that copy takes over", wait(lambda: window() and path_of(window()) == usual))
check("its settings open again", wait(lambda: window("FlowIslandSettings") and path_of(window("FlowIslandSettings")) == usual))
time.sleep(1.5)
ImageGrab.grab().save(f"{sys.argv[2]}/screen-installed.png")
print("   version", value(ALL, ENTRY, "DisplayVersion"))
check("it is in Windows' list of apps", value(ALL, ENTRY, "DisplayName") == "FlowIsland" and value(ALL, ENTRY, "Publisher") == "Ox1d3x3")
check("it starts with Windows", (value(ME, "Run", "FlowIsland") or "").strip('"') == str(usual))
check("it starts by name", value(ALL, NAMED) == str(usual))
check(f"Windows can update it: {jobs()}", all(jobs()))
# Asked of the entry itself: Start's own list only follows after a while.
ask = f"(New-Object -ComObject Shell.Application).NameSpace('{all_users.parent}').ParseName('FlowIsland.lnk').ExtendedProperty('System.AppUserModel.ID')"
apps = subprocess.run(["powershell", "-NoProfile", "-Command", ask], capture_output=True, text=True).stdout.strip()
check(f"Start knows it as {apps}", apps == "Ox1d3x3.FlowIsland")
remove(ALL, usual)
shutil.rmtree(loads, ignore_errors=True)

own = pathlib.Path(os.environ["SystemDrive"] + "\\", "Own apps", "FlowIsland")
p = start(own)
click(770, 127)
ImageGrab.grab().save(f"{sys.argv[2]}/screen-where.png")
check("from another folder it asks first", not usual.exists() and value(ME, ENTRY, "DisplayName") is None)
click(440, 351)  # This folder
exe = own / "FlowIsland.exe"
check("it is installed where it is", wait(lambda: value(ME, ENTRY, "InstallLocation") == str(own)) and ours.exists() and not usual.exists() and p.poll() is None)
check("and starts with Windows from there", (value(ME, "Run", "FlowIsland") or "").strip('"') == str(exe))
remove(ME, exe)
shutil.rmtree(own.parent, ignore_errors=True)
(data / "settings.json").unlink(missing_ok=True)
sys.exit(len(bad))
