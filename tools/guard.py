"""It comes back after a fault, goes back a version if a new one doesn't run, and stays when a shutdown is called off: python guard.py FlowIsland.exe"""
import ctypes, json, os, pathlib, shutil, subprocess, sys, time
from ctypes import wintypes

u = ctypes.windll.user32
u.FindWindowW.restype = wintypes.HWND
u.SendMessageTimeoutW.argtypes = [wintypes.HWND, wintypes.UINT, ctypes.c_size_t, ctypes.c_ssize_t, wintypes.UINT, wintypes.UINT, ctypes.POINTER(ctypes.c_size_t)]
data = pathlib.Path(os.environ["LOCALAPPDATA"], "FlowIsland"); data.mkdir(exist_ok=True)
home = pathlib.Path(r"C:\FlowIsland guard"); home.mkdir(exist_ok=True)
exe, old, log = home / "FlowIsland.exe", home / "FlowIsland.old.exe", data / "log.txt"
before = log.read_text(errors="replace") if log.exists() else ""
new = pathlib.Path(sys.argv[1]).read_bytes()
bad = []
def check(what, ok):
    print("ok  " if ok else "BAD ", what, flush=True)
    if not ok: bad.append(what)
def island():
    w, n = u.FindWindowW("FlowIslandWindow", None), ctypes.c_ulong()
    if w: u.GetWindowThreadProcessId(w, ctypes.byref(n))
    return n.value
def clean():
    subprocess.run(["taskkill", "/f", "/im", "FlowIsland.exe"], capture_output=True); time.sleep(1)
    for f in ("crash.txt", "crashes.txt", "trial.txt", "log.txt"): (data / f).unlink(missing_ok=True)
    (data / "settings.json").write_text(json.dumps({"welcomed": True, "weather": False, "greet": False}))
    exe.write_bytes(new); old.unlink(missing_ok=True)
def said(s): return log.exists() and s in log.read_text(errors="replace")
def start(*a): return subprocess.Popen([str(exe), *a])
def until(f, secs=12):
    end = time.time() + secs
    while time.time() < end:
        if f(): return True
        time.sleep(0.2)
    return False
def send(m, wp):
    r = ctypes.c_size_t()
    return u.SendMessageTimeoutW(u.FindWindowW("FlowIslandWindow", None), m, wp, 0, 2, 5000, ctypes.byref(r)) and r.value

for name, more, words in (("its own fault", [], "crash: "), ("one in a driver", ["--hard"], "crash: C0000005 at")):
    clean(); p = start("--fault", "3", *more); p.wait(20)
    check(f"back after {name}", until(lambda: island() not in (0, p.pid)) and said(words) and said("started again after a crash"))
    print(log.read_text(errors="replace"))
    time.sleep(1); check("and only once", said("started again") and log.read_text(errors="replace").count("started again") == 1)

clean(); now = int(time.time()); (data / "crashes.txt").write_text(f"{now - 300} {now - 200} {now - 100}")
p = start("--crashed"); check("no more after three times", until(lambda: p.poll() is not None) and said("it keeps crashing") and not island())

clean(); old.write_bytes(new + b"before"); p = start("--updated", "--fault", "11", "--hard"); p.wait(30)
check("the version before comes back", until(lambda: island() not in (0, p.pid)) and exe.read_bytes() == new + b"before")
version = json.loads((data / "settings.json").read_text())["failed_update"]
check(f"and the new one is left alone: {version}", version and said(f"{version} does not run here"))

clean(); old.write_bytes(new + b"before"); p = start("--updated", "--seconds", "5"); p.wait(20)
check("closed by hand is no failure", (data / "trial.txt").read_text() == f"{version} 0" and old.exists())
clean(); (data / "trial.txt").write_text(f"{version} 2"); old.write_bytes(new + b"before"); p = start(); p.wait(20)
check("nor does it start for ever without staying", until(lambda: island() not in (0, p.pid)) and exe.read_bytes() == new + b"before")

clean(); p = start("--seconds", "40"); until(island); time.sleep(2)
check("it lets Windows close", send(0x11, 0) == 1)
send(0x16, 0); time.sleep(2)
check("a shutdown called off changes nothing", p.poll() is None and island() == p.pid)
check("the battery history is kept", (data / "batteries.json").exists())

send(0x11, 0); send(0x16, 1)
check("a real one closes it", until(lambda: p.poll() is not None))
clean(); shutil.rmtree(home, ignore_errors=True); (data / "settings.json").unlink()
log.write_text(before)  # Others look for faults in it.
sys.exit(len(bad))
