import ctypes, sys, time
u = ctypes.windll.user32
ctypes.windll.winmm.timeBeginPeriod(1)
w, h = u.GetSystemMetrics(0), u.GetSystemMetrics(1)
fast = "fast" in sys.argv
time.sleep(5)
if "settings" in sys.argv:
    from ctypes import wintypes
    u.FindWindowW.restype = wintypes.HWND
    h = wintypes.HWND(u.FindWindowW("FlowIslandSettings", None))
    r, p = wintypes.RECT(), wintypes.POINT(0, 0)
    print("window", h.value, u.GetClientRect(h, ctypes.byref(r)), u.ClientToScreen(h, ctypes.byref(p)), r.right, r.bottom, flush=True)
    k = r.right / 880
    for n in range(14):
        tab = 200 + n % 7 * 20
        end = time.perf_counter() + 1.0
        i = 0
        while time.perf_counter() < end:
            i += 1
            u.SetCursorPos(int(p.x + (250 + i // 4 % 500) * k), int(p.y + (300 + i % 7) * k))
            t = time.perf_counter() + 0.00015
            while time.perf_counter() < t: pass
        u.SetCursorPos(int(p.x + 90 * k), int(p.y + (120 + n % 7 * 40) * k))
        u.mouse_event(2, 0, 0, 0, 0); u.mouse_event(4, 0, 0, 0, 0)
        ok = u.SendMessageTimeoutW(h, 0, 0, 0, 2, 800, None)
        print("answers" if ok else "HUNG", n, flush=True)
        time.sleep(0.4)
    sys.exit()
for n in range(6):
    u.SetCursorPos(w // 2, 20)
    end = time.perf_counter() + 1.3
    i = 0
    while time.perf_counter() < end:
        if fast:
            i += 1
            u.SetCursorPos(w // 2 + i % 9, 20 + i % 3)
            t = time.perf_counter() + 0.00015
            while time.perf_counter() < t: pass
        else:
            time.sleep(0.05)
    u.SetCursorPos(w // 2, h - 100)
    time.sleep(1.6)
