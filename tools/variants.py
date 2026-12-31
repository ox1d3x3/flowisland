import json, os, subprocess, sys, base64, io, time
path = os.path.expandvars(r"%LOCALAPPDATA%\FlowIsland\settings.json")
os.makedirs(os.path.dirname(path), exist_ok=True)
src = open("tools/follow.py").read()
src = src.replace("u.mouse_event(8, 0, 0, 0, 0); u.mouse", "shot('before'); u.mouse_event(8, 0, 0, 0, 0); u.mouse").replace("time.sleep(0.5)\nworst[\"music", "time.sleep(0.5); shot('after')\nworst[\"music")
src = "born = __import__('time').time()\n" + src.replace("limit, worst =", '''def shot(n):
    from PIL import ImageGrab; import io, base64
    a = time.time() - born; i = ImageGrab.grab((300, 0, 724, 200)); b = io.BytesIO(); i.save(b, "JPEG", quality=60)
    p = wintypes.POINT(); u.GetCursorPos(ctypes.byref(p)); u.WindowFromPoint.restype = H
    c = ctypes.create_unicode_buffer(99); u.GetClassNameW(H(u.WindowFromPoint(p)), c, 99)
    f = ctypes.create_unicode_buffer(99); u.GetClassNameW(H(u.GetForegroundWindow()), f, 99)
    print(f"{n} at {a:.1f}s pointer {p.x},{p.y} over {c.value} in front {f.value}"); print("picture", n, base64.b64encode(b.getvalue()).decode())
limit, worst =''')
open("tools/follow3.py", "w").write(src)
base = {"welcomed": True}
for name, more in [("plain", {}), ("hover off", {"hover": False}), ("hover off again", {"hover": False}), ("minimise", {"minimise_fullscreen": True}), ("both", {"hover": False, "minimise_fullscreen": True}), ("low", {"gap": 26, "scale_percent": 135})]:
    json.dump({**base, **more}, open(path, "w"))
    p = subprocess.Popen(["target/release/FlowIsland.exe", "--demo", "--calm", "--settings", "--seconds", "45"])
    print("=== variant", name, flush=True)
    r = subprocess.run([sys.executable, "tools/follow3.py"]).returncode
    print("=== result", r, "still running", p.poll() is None, flush=True)
    p.wait(60)
