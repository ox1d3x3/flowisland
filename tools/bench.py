import ctypes, sys, time
u = ctypes.windll.user32
ctypes.windll.winmm.timeBeginPeriod(1)
w, h = u.GetSystemMetrics(0), u.GetSystemMetrics(1)
fast = "fast" in sys.argv
time.sleep(5)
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
