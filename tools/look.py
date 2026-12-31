import ctypes, sys, time, subprocess, json, os, pathlib, io, base64
sys.argv = sys.argv[:2]
from PIL import ImageGrab
src = open("tools/setup.py").read().split("\nbad = []")[0]
exec(src)
def shot(name):
    i = ImageGrab.grab(); w, h = i.size
    i = i.crop((w - 420, h - 420, w, h)).resize((280, 280)); f = io.BytesIO(); i.convert("RGB").save(f, "JPEG", quality=45)
    print("picture", name, base64.b64encode(f.getvalue()).decode(), flush=True)
def trail(what, secs=6):
    s = ""
    for _ in range(int(secs * 4)): s += str(now()); time.sleep(0.25)
    print(what, s, flush=True)
def toast(name):
    print(subprocess.run(["powershell", "-NoProfile", "-File", "tools/pop.ps1", name], capture_output=True, text=True).stdout.strip())
    time.sleep(1.5); shot(name); time.sleep(8)
file.write_text('{"weather": false}')
trail("before"); toast("before")
p = subprocess.Popen([sys.argv[1], "--seconds", "50"]); time.sleep(5)
trail("running")
k = u.GetDpiForWindow(u.FindWindowW("FlowIslandWindow", None)) / 96
click(u.GetSystemMetrics(0) / 2 - 125 * k, 136 * k)
trail("pressed", 12); toast("pressed"); trail("later"); p.wait(60)
p = subprocess.Popen([sys.argv[1], "--settings", "--seconds", "45"]); time.sleep(5)
trail("settings")
wnd, r, o = u.FindWindowW("FlowIslandSettings", None), wintypes.RECT(), wintypes.POINT(0, 0)
u.GetClientRect(wnd, ctypes.byref(r)); u.ClientToScreen(wnd, ctypes.byref(o)); k = r.right / 880
click(o.x + 78 * k, o.y + 201 * k); click(o.x + 795 * k, o.y + 126 * k)
trail("back", 12); toast("back"); p.wait(60)
print(*(data / "log.txt").read_text(errors="replace").splitlines()[-9:], sep="\n")
