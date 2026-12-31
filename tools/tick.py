import ctypes, time
ctypes.windll.user32.SystemParametersInfoW(0x1043, 0, ctypes.c_void_p(1), 0)
f=ctypes.windll.dwmapi.DwmFlush
t=[time.perf_counter()]
for i in range(400): f(); t.append(time.perf_counter())
g=sorted((b-a)*1000 for a,b in zip(t,t[1:]))
print("tick p1 %.1f p50 %.1f p90 %.1f p99 %.1f late %d of 400"%(g[4],g[200],g[360],g[396],sum(x>23.4 for x in g)))
