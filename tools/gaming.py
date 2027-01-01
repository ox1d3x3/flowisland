"""The small view over a game: it comes only for what Windows knows as a game, lets clicks through,
stays when asked for over any app, and goes away again: python gaming.py FlowIsland.exe"""
import base64, ctypes, io, json, os, pathlib, subprocess, sys, time, winreg
from ctypes import wintypes
from PIL import Image, ImageChops, ImageGrab

u = ctypes.windll.user32
u.SetProcessDPIAware()
u.FindWindowW.restype = wintypes.HWND
data = pathlib.Path(os.environ["LOCALAPPDATA"], "FlowIsland")
data.mkdir(exist_ok=True)
settings, trace = data / "settings.json", data / "trace.txt"
clicks = pathlib.Path(os.environ["TEMP"], "game-clicks.txt")
w, h = u.GetSystemMetrics(0), u.GetSystemMetrics(1)
bad = []
def check(what, ok):
    print("ok  " if ok else "BAD ", what, flush=True)
    if not ok: bad.append(what)
def choose(**more): settings.write_text(json.dumps({"welcomed": True, "weather": False, "idle": "Bright", "greet": False, "pixel_shift": False, "detailed_log": True, **more}))
def look(): return ImageGrab.grab((w // 2 - 220, 0, w // 2 + 220, 400)).convert("RGB")
def tell(name, im):
    b = io.BytesIO(); im.save(b, "PNG")
    print(f"picture {name}: data:image/png;base64," + base64.b64encode(b.getvalue()).decode(), flush=True)
GREEN = (20, 90, 60)
def box():
    """What is not the game's own plain colour."""
    im = look()
    return ImageChops.difference(im, Image.new("RGB", im.size, GREEN)).point(lambda v: 255 if v > 12 else 0).getbbox() or (0, 0, 0, 0)
def size(): b = box(); return b[2] - b[0], b[3] - b[1]
def until(ok, most):
    end = time.time() + most
    while time.time() < end:
        if ok(): return True
        time.sleep(0.2)
    return False
GAME = f"""
import tkinter as t, ctypes
ctypes.windll.user32.SetProcessDPIAware()
r = t.Tk(); r.attributes('-fullscreen', True); r.configure(bg='#145a3c')
r.bind('<Button-1>', lambda e: open(r'{clicks}', 'a').write(f'{{e.x}},{{e.y}} '))
r.after(300, r.focus_force); r.mainloop()
"""
def play(): return subprocess.Popen([sys.executable, "-c", GAME])
def stop(p): p.kill(); p.wait()
def small(): a, b = size(); return 40 < a < 330 and 24 <= b <= 28

# Python is no game to begin with, and then Windows knows it as one.
KEY = r"System\GameConfigStore\Children\{f10a15a0-0000-4000-8000-000000000001}"
real = getattr(sys, "_base_executable", sys.executable)
clicks.unlink(missing_ok=True); trace.unlink(missing_ok=True)
u.SetCursorPos(300, h - 200)
choose()
p = subprocess.Popen([sys.argv[1], "--seconds", "50"])
time.sleep(4)
g = play(); time.sleep(8)
usual = size()
check(f"over an app that is no game, the island is as always: {usual}", not small())
stop(g)
with winreg.CreateKey(winreg.HKEY_CURRENT_USER, KEY) as k: winreg.SetValueEx(k, "MatchedExeFullPath", 0, winreg.REG_SZ, real)
p.terminate(); p.wait(); time.sleep(1)
p = subprocess.Popen([sys.argv[1], "--seconds", "45"])
time.sleep(4)
g = play()
check("over a game it becomes the small view", until(small, 9))
time.sleep(3)
print("     its size:", size()); tell("small", look().crop((0, 0, 440, 50)))
u.SetCursorPos(w // 2, 20); time.sleep(0.6)
check("the pointer doesn't open it", small())
u.mouse_event(2, 0, 0, 0, 0); u.mouse_event(4, 0, 0, 0, 0); time.sleep(0.8)
hit = clicks.read_text() if clicks.exists() else ""
check(f"a click goes through to the game: {hit}", hit.startswith(f"{w // 2},20"))
check("and the small view is still there", small())
stop(g)
u.SetCursorPos(300, h - 200); time.sleep(5)
g = subprocess.Popen([sys.executable, "-c", GAME.replace("r.attributes('-fullscreen', True)", f"r.overrideredirect(True); r.geometry('{w}x{h - 150}+0+0')")]); time.sleep(3)
print("     over a window:", size())
check("after the game the island is as before", not small())
u.SetCursorPos(w // 2, 20); time.sleep(1.2)
check(f"and opens again: {size()}", size()[1] > 100)
u.SetCursorPos(300, h - 200)
stop(g); p.wait(60)
winreg.DeleteKey(winreg.HKEY_CURRENT_USER, KEY)

choose(gaming="Any")
p = subprocess.Popen([sys.argv[1], "--seconds", "16"]); time.sleep(4)
g = play()
check("where it is asked for, it comes over every app", until(small, 9))
stop(g); p.wait(60)
print([l for l in trace.read_text(errors="replace").splitlines() if "full screen:" in l])
for f in (settings, trace, clicks): f.unlink(missing_ok=True)
sys.exit(len(bad))
