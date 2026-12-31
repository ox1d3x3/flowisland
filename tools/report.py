import ctypes, json, os, subprocess, sys, time
from ctypes import wintypes
u=ctypes.windll.user32; u.SetProcessDPIAware(); u.FindWindowW.restype=wintypes.HANDLE
d=os.path.join(os.environ["LOCALAPPDATA"],"FlowIsland")
json.dump({"weather":False,"welcomed":True,"detailed_log":True,"place":{"name":"Smallville","lat":1.0,"lon":2.0}},open(os.path.join(d,"settings.json"),"w"))
p=subprocess.Popen([sys.argv[1],"--settings"]); time.sleep(5)
w=wintypes.HANDLE(u.FindWindowW("FlowIslandSettings",None)); r,o=wintypes.RECT(),wintypes.POINT(0,0)
u.GetClientRect(w,ctypes.byref(r)); u.ClientToScreen(w,ctypes.byref(o)); k=r.right/880
def click(x,y):
    u.SetCursorPos(int(o.x+x*k),int(o.y+y*k)); time.sleep(.2); u.mouse_event(2,0,0,0,0); time.sleep(.05); u.mouse_event(4,0,0,0,0); time.sleep(1.2)
click(90,480)  # Updates
click(778,331) # Make a report
time.sleep(30)
f=os.path.join(d,"FlowIsland report.txt")
s=open(f,encoding="utf-8",errors="replace").read() if os.path.exists(f) else "NO REPORT"
print("REPORT", len(s), "user name in it:", os.environ["USERNAME"].lower() in s.lower(), "town:", "Smallville" in s)
for l in s.splitlines()[-60:]+s.splitlines()[:12]: print("R>", l[:260])
p.terminate()
