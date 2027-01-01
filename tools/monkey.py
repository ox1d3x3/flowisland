"""Clicks and drags all over the settings window of a running island (with --demo --calm --settings), and checks
that it always answers: python monkey.py SEED SECONDS"""
import ctypes, random, sys, time
from tabs import TABS
from ctypes import wintypes
u = ctypes.windll.user32
u.SetProcessDPIAware()
u.FindWindowW.restype = u.GetForegroundWindow.restype = wintypes.HWND
random.seed(int(sys.argv[1]))
time.sleep(4)
h = wintypes.HWND(u.FindWindowW("FlowIslandSettings", None))
r, p = wintypes.RECT(), wintypes.POINT(0, 0)
u.GetClientRect(h, ctypes.byref(r)); u.ClientToScreen(h, ctypes.byref(p))
k = r.right / 880
def go(x, y, flood=0.0):
    x, y = int(p.x + x * k), int(p.y + y * k)
    end = time.perf_counter() + flood
    while time.perf_counter() < end:
        u.SetCursorPos(x + random.randint(-40, 40), y + random.randint(-20, 20))
        t = time.perf_counter() + 0.0003
        while time.perf_counter() < t: pass
    u.SetCursorPos(x, y)
def down(): u.mouse_event(2, 0, 0, 0, 0)
def up(): u.mouse_event(4, 0, 0, 0, 0)
def front():
    b = ctypes.create_unicode_buffer(99); u.GetWindowTextW(wintypes.HWND(u.GetForegroundWindow()), b, 99)
    return repr(b.value)
end, n, worst, what = time.time() + float(sys.argv[2]), 0, 0.0, []
while time.time() < end:
    n += 1
    if not u.FindWindowW("FlowIslandSettings", None):
        print("window closed after", what[-3:]); break
    a = random.random()
    if a < 0.14:
        x, y = 90, random.choice(list(TABS.values())[1:]); go(x, y, 0.05); down(); up(); what.append(("tab", y))
    elif a < 0.3:
        x, y = random.randint(230, 850), random.randint(150, 600); go(x, y, 0.05); down()
        s = random.choice([-3, 3])
        for i in range(60): go(x + i * s, y + i // 4); time.sleep(0.004)
        up(); what.append(("drag", x, y))
    elif a < 0.42:
        go(550, 420); u.mouse_event(0x800, 0, 0, random.choice([-240, 240, -480]), 0); what.append(("wheel",))
    else:
        x, y = random.randint(230, 860), random.randint(150, 600); go(x, y, random.choice([0, 0.1])); down(); up(); what.append(("click", x, y))
    t = time.perf_counter()
    ok = u.SendMessageTimeoutW(h, 0, 0, 0, 2, 8000, None)
    took = time.perf_counter() - t
    worst = max(worst, took)
    if took > 0.4 or not ok:
        print(f"{'NO ANSWER' if not ok else 'late'} {took:.2f}s after {what[-3:]}, in front: {front()}", flush=True)
        if not ok: u.keybd_event(0x1B, 0, 0, 0); u.keybd_event(0x1B, 0, 2, 0)
    # For a moment there may be none, while Windows passes it on. Escape would then close the settings themselves.
    if u.GetForegroundWindow() != h.value and (time.sleep(0.1) or u.GetForegroundWindow() != h.value):
        print("in front now:", front(), "after", what[-1], flush=True)
        u.keybd_event(0x1B, 0, 0, 0); u.keybd_event(0x1B, 0, 2, 0)
        time.sleep(0.2); u.SetForegroundWindow(h)
    time.sleep(random.choice([0, 0.02, 0.15]))
print(f"{n} actions, worst answer {worst:.2f}s")
sys.exit(n < 50 or worst > 1.5)
