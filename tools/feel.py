"""Clicks each choice of Settings > Advanced > Feel on a running island, and looks at what the screen does."""
import ctypes, sys, time
from ctypes import wintypes
src = open("tools/follow.py").read().split("limit, worst =")[0]
exec(src)
time.sleep(5)
w, h = u.GetSystemMetrics(0), u.GetSystemMetrics(1)
wnd = H(u.FindWindowW("FlowIslandSettings", None))
isl = H(u.FindWindowW("FlowIslandWindow", None))
r, o = wintypes.RECT(), wintypes.POINT(0, 0)
u.GetClientRect(wnd, ctypes.byref(r)); u.ClientToScreen(wnd, ctypes.byref(o)); k = r.right / 880
def ask(what):
    for n, x in (("settings", wnd), ("island", isl)):
        t = time.perf_counter(); ok = u.SendMessageTimeoutW(x, 0, 0, 0, 2, 5000, None); d = time.perf_counter() - t
        if d > 0.1 or not ok: print("  NO ANSWER" if not ok else "  late", n, f"{d:.2f}s after", what, flush=True)
click(o.x + 90 * k, o.y + 440 * k); time.sleep(0.8)
from PIL import ImageGrab
ImageGrab.grab((o.x, o.y, o.x + r.right, o.y + r.bottom)).save("feel.png")
bar = Eye(o.x + 560 * k, o.y + 126 * k - 14 * k, 290 * k, 28 * k)
title = Eye(o.x + 226 * k, o.y + 14 * k, 200 * k, 40 * k)
def seen(n):
    import io, base64
    i = ImageGrab.grab().convert("RGB").resize((683, 512)); b = io.BytesIO(); i.save(b, "JPEG", quality=55)
    p = wintypes.POINT(); u.GetCursorPos(ctypes.byref(p)); u.WindowFromPoint.restype = H
    c = ctypes.create_unicode_buffer(99); u.GetClassNameW(H(u.WindowFromPoint(p)), c, 99)
    f = ctypes.create_unicode_buffer(99); u.GetWindowTextW(H(u.GetForegroundWindow()), f, 99)
    print(f"{n}: pointer {p.x},{p.y} over {c.value}, in front {f.value!r}"); print("picture", n, base64.b64encode(b.getvalue()).decode(), flush=True)
seen("start")
for n in range(1):
    for name, x in (("Calm", 640), ("Fluid", 693), ("Lively", 748), ("Quick", 806)):
        was = bar.look(); t = time.perf_counter(); click(o.x + x * k, o.y + 126 * k)
        while bar.look() == was and time.perf_counter() - t < 4: pass
        a = time.perf_counter() - t; ask(name); seen(name)
        path = (o.x + 500 * k, o.y + 126 * k, 300 * k, 60 * k); time.sleep(0.8); s = still(Eye(o.x + 226 * k, o.y + 60 * k, 600 * k, 120 * k), 1)[0]; rest()
        was = title.look(); t = time.perf_counter(); click(o.x + 90 * k, o.y + 400 * k)
        while title.look() == was and time.perf_counter() - t < 4: pass
        b = time.perf_counter() - t; time.sleep(0.4); click(o.x + 90 * k, o.y + 440 * k); time.sleep(0.8)
        u.SetCursorPos(w // 2, 18); time.sleep(1.2); u.SetCursorPos(w // 2, h - 5); time.sleep(1.6); ask(name + " and hover")
        print(f"{name:7} shows after {1000*a:4.0f} ms, still {1000*s:4.0f} ms, next page after {1000*b:4.0f} ms", flush=True)
