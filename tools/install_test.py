"""Installs FlowIsland with a click on its first card, looks at what Windows then knows about it, and
removes it again: python install_test.py FlowIsland.exe SHOTS"""
import ctypes, json, os, pathlib, subprocess, sys, time, winreg
from ctypes import wintypes
from PIL import ImageGrab

u, k32 = ctypes.windll.user32, ctypes.windll.kernel32
u.SetProcessDPIAware()
u.FindWindowW.restype = wintypes.HWND
u.GetDpiForWindow.argtypes = [wintypes.HWND]
local, roaming = (pathlib.Path(os.environ[n]) for n in ("LOCALAPPDATA", "APPDATA"))
home, data = local / "Programs/FlowIsland", local / "FlowIsland"
exe, link = home / "FlowIsland.exe", roaming / "Microsoft/Windows/Start Menu/Programs/FlowIsland.lnk"
base = r"Software\Microsoft\Windows\CurrentVersion" + "\\"
def value(key, name=""):
    try:
        with winreg.OpenKey(winreg.HKEY_CURRENT_USER, base + key) as k: return winreg.QueryValueEx(k, name)[0]
    except OSError: return None
def window(): return u.FindWindowW("FlowIslandWindow", None)
def path_of(h):
    pid, b, n = wintypes.DWORD(), ctypes.create_unicode_buffer(600), wintypes.DWORD(600)
    u.GetWindowThreadProcessId(wintypes.HWND(h), ctypes.byref(pid))
    p = k32.OpenProcess(0x1000, False, pid.value)
    k32.QueryFullProcessImageNameW(wintypes.HANDLE(p), 0, b, ctypes.byref(n)); k32.CloseHandle(wintypes.HANDLE(p))
    return pathlib.Path(b.value)
def wait(f, secs=12):
    end = time.time() + secs
    while not f() and time.time() < end: time.sleep(0.2)
    return f()
bad = []
def check(what, ok):
    print("ok  " if ok else "BAD ", what, flush=True)
    if not ok: bad.append(what)

data.mkdir(exist_ok=True)
(data / "settings.json").write_text(json.dumps({"welcomed": True, "weather": False}))
subprocess.Popen([sys.argv[1], "--offer", "--seconds", "20"])
time.sleep(5)
w, k = u.GetSystemMetrics(0), u.GetDpiForWindow(window()) / 96
ImageGrab.grab((w // 2 - 260, 0, w // 2 + 260, 220)).save(f"{sys.argv[2]}/screen-install.png")
x, y = int(w / 2 - 125 * k), int(136 * k)
for d in (3, 1, 0): u.SetCursorPos(x - d, y); time.sleep(0.1)
u.mouse_event(2, 0, 0, 0, 0); time.sleep(0.05); u.mouse_event(4, 0, 0, 0, 0)
check("one click installs it", wait(lambda: exe.exists() and link.exists()))
check("the installed copy takes over", wait(lambda: window() and path_of(window()) == exe))
print("   version", value(r"Uninstall\FlowIsland", "DisplayVersion"), "remove with", value(r"Uninstall\FlowIsland", "UninstallString"))
check("it is in Windows' list of apps", value(r"Uninstall\FlowIsland", "DisplayName") == "FlowIsland" and value(r"Uninstall\FlowIsland", "Publisher") == "Ox1d3x3")
check("it starts with Windows", (value("Run", "FlowIsland") or "").strip('"') == str(exe))
check("it starts by name", value(r"App Paths\FlowIsland.exe") == str(exe))
apps = subprocess.run(["powershell", "-NoProfile", "-Command", "(Get-StartApps FlowIsland).AppID"], capture_output=True, text=True).stdout.strip()
check(f"Start knows it as {apps}", apps == "Ox1d3x3.FlowIsland")
time.sleep(2)
code = subprocess.run(value(r"Uninstall\FlowIsland", "QuietUninstallString"), timeout=60).returncode
check(f"removing it starts well: {code}", code == 0)
wait(lambda: not home.exists(), 20)
check("it is no longer running", not window())
check("nothing is left of the program", not home.exists() and not link.exists() and all(value(*v) is None for v in ((r"Uninstall\FlowIsland", "DisplayName"), ("Run", "FlowIsland"), (r"App Paths\FlowIsland.exe",))))
check("the settings are still there", (data / "settings.json").exists())
(data / "settings.json").unlink(missing_ok=True)
sys.exit(len(bad))
