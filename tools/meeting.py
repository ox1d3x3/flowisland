"""A calendar from a server and one from a file: the next meeting shows as a card, its page opens, and
the link is kept encrypted and in no log: python meeting.py FlowIsland.exe"""
import base64, ctypes, datetime, http.server, io, json, os, pathlib, subprocess, sys, threading, time
from ctypes import wintypes
from PIL import ImageChops, ImageGrab
from tabs import TABS

u = ctypes.windll.user32
u.SetProcessDPIAware()
for f in (u.FindWindowW, u.GetDlgItem): f.restype = wintypes.HWND
u.GetDlgItem.argtypes = [wintypes.HWND, ctypes.c_int]
u.SendMessageW.argtypes = [wintypes.HWND, wintypes.UINT, wintypes.WPARAM, wintypes.LPVOID]
u.PostMessageW.argtypes = [wintypes.HWND, wintypes.UINT, wintypes.WPARAM, wintypes.LPARAM]
data = pathlib.Path(os.environ["LOCALAPPDATA"], "FlowIsland")
data.mkdir(exist_ok=True)
settings, kept, trace = data / "settings.json", data / "calendars.dat", data / "trace.txt"
trace.unlink(missing_ok=True); kept.unlink(missing_ok=True)
settings.write_text(json.dumps({"welcomed": True, "weather": False, "idle": "Bright", "greet": False, "pixel_shift": False, "detailed_log": True}))
w, h = u.GetSystemMetrics(0), u.GetSystemMetrics(1)
bad = []
def check(what, ok):
    print("ok  " if ok else "BAD ", what, flush=True)
    if not ok: bad.append(what)
def rest(): u.SetCursorPos(300, h - 200)
def look(): return ImageGrab.grab((w // 2 - 210, 0, w // 2 + 210, 640)).convert("RGB")
def tell(name, im):
    b = io.BytesIO(); im.save(b, "PNG")
    print(f"picture {name}: data:image/png;base64," + base64.b64encode(b.getvalue()).decode(), flush=True)
def deep():
    """How far down the island reaches."""
    b = ImageChops.difference(bare, look()).getbbox()
    return b[3] if b else 0
def until(ok, most):
    end = time.time() + most
    while time.time() < end:
        if ok(): return True
        time.sleep(0.1)
    return False

def calendar(title):
    at = lambda m: (datetime.datetime.now(datetime.timezone.utc) + datetime.timedelta(minutes=m)).strftime("%Y%m%dT%H%M%SZ")
    event = lambda n, t, a, b: f"BEGIN:VEVENT\r\nUID:{n}\r\nSUMMARY:{t}\r\nDTSTART:{at(a)}\r\nDTEND:{at(b)}\r\nDESCRIPTION:Join https://meet.google.com/abc-defg-hij\r\nEND:VEVENT\r\n"
    return f"BEGIN:VCALENDAR\r\nVERSION:2.0\r\nX-WR-CALNAME:Test\r\n{event(1, title, 8, 38)}{event(2, 'Later', 200, 230)}END:VCALENDAR\r\n"

asked = []
class Server(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        asked.append(self.path)
        b = calendar("Weekly planning").encode()
        self.send_response(200); self.send_header("Content-Length", str(len(b))); self.end_headers(); self.wfile.write(b)
    def log_message(self, *a): pass
s = http.server.HTTPServer(("127.0.0.1", 0), Server)
threading.Thread(target=s.serve_forever, daemon=True).start()

rest(); time.sleep(1)
bare = look()
p = subprocess.Popen([sys.argv[1], "--calendar", f"http://127.0.0.1:{s.server_port}/private-7f3a/basic.ics", "--seconds", "24"])
check("the card with the meeting comes", until(lambda: 62 < deep() < 90, 12))
time.sleep(0.8); tell("meeting", look().crop((0, 0, 420, 90)))
check("the calendar was asked for once", asked == ["/private-7f3a/basic.ics"])
u.SetCursorPos(w // 2 - 60, 38); time.sleep(2)
check("the pointer doesn't open it", deep() < 90)
u.mouse_event(2, 0, 0, 0, 0); u.mouse_event(4, 0, 0, 0, 0); time.sleep(1.5)
check("a click opens the calendar page", deep() > 300)
tell("page", look().resize((210, 320)))
rest()
check("and it goes away again", until(lambda: deep() < 60, 6))
p.wait(40)

# Now by hand, with a file.
file = pathlib.Path(os.environ["TEMP"], "private-91c2.ics")
file.write_bytes(calendar("From a file").encode())
p = subprocess.Popen([sys.argv[1], "--settings", "--seconds", "14"])
until(lambda: u.FindWindowW("FlowIslandSettings", None), 8); time.sleep(1.5)
wnd, r, o = wintypes.HWND(u.FindWindowW("FlowIslandSettings", None)), wintypes.RECT(), wintypes.POINT(0, 0)
u.GetClientRect(wnd, ctypes.byref(r)); u.ClientToScreen(wnd, ctypes.byref(o))
k = r.right / 880
def click(x, y):
    u.SetCursorPos(int(o.x + x * k), int(o.y + y * k)); time.sleep(0.2)
    u.mouse_event(2, 0, 0, 0, 0); u.mouse_event(4, 0, 0, 0, 0); time.sleep(1)
click(90, TABS["Calendar"]); click(806, 157)
box = u.FindWindowW("#32770", "Calendar")
check("it asks for the link", bool(box))
if box:
    u.SendMessageW(u.GetDlgItem(box, 100), 0x000C, 0, ctypes.c_wchar_p(str(file)))
    u.PostMessageW(box, 0x0111, 1, 0)
check("the calendar is kept", until(kept.exists, 5))
time.sleep(1)
tell("settings", ImageGrab.grab((o.x, o.y, o.x + r.right, o.y + r.bottom)).convert("RGB").resize((440, 322)))
p.wait(40)
check("but not for everyone to read", kept.exists() and b"private-91c2" not in kept.read_bytes())
time.sleep(1); rest()
bare = look()
p = subprocess.Popen([sys.argv[1], "--seconds", "10"])
check("after the next start it is still there", until(lambda: 62 < deep() < 90, 8))
p.wait(40)
words = trace.read_text(errors="replace") + (data / "log.txt").read_text(errors="replace") + settings.read_text()
check("no log and no setting has the link or a title", not any(x in words for x in ("private-", "Weekly planning", "From a file", "abc-defg")))
check("the detailed log says that there was one", "a meeting: Soon" in words)
for f in (kept, file, settings, trace): f.unlink(missing_ok=True)
sys.exit(len(bad))
