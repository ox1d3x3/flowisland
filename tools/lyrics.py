"""Words that follow a song, from a local stand-in for LRCLIB: they are asked for once and only when
switched on, the closed island goes from line to line, and the page jumps in the song:
python lyrics.py FlowIsland.exe"""
import base64, ctypes, http.server, io, json, os, pathlib, subprocess, sys, threading, time
from urllib.parse import parse_qs, urlparse
from PIL import ImageChops, ImageGrab

u = ctypes.windll.user32
u.SetProcessDPIAware()
data = pathlib.Path(os.environ["LOCALAPPDATA"], "FlowIsland")
data.mkdir(exist_ok=True)
settings, trace = data / "settings.json", data / "trace.txt"
w, h = u.GetSystemMetrics(0), u.GetSystemMetrics(1)
bad = []
def check(what, ok):
    print("ok  " if ok else "BAD ", what, flush=True)
    if not ok: bad.append(what)
def choose(show): settings.write_text(json.dumps({"welcomed": True, "weather": False, "idle": "Bright", "greet": False, "pixel_shift": False, "detailed_log": True, "lyrics": show}))
def rest(): u.SetCursorPos(300, h - 200)
def click(x, y):
    u.SetCursorPos(w // 2 + x, y); time.sleep(0.3)
    u.mouse_event(2, 0, 0, 0, 0); u.mouse_event(4, 0, 0, 0, 0)
def look(): return ImageGrab.grab((w // 2 - 220, 0, w // 2 + 220, 620)).convert("RGB")
def tell(name, im):
    b = io.BytesIO(); im.save(b, "PNG")
    print(f"picture {name}: data:image/png;base64," + base64.b64encode(b.getvalue()).decode(), flush=True)
def box(im): return ImageChops.difference(bare, im).getbbox() or (0, 0, 0, 0)
def closed():
    """The island once the demo's notices about its devices are over."""
    time.sleep(4)
    end = time.time() + 14
    while time.time() < end:
        a = box(look()); time.sleep(0.4); b = box(look())
        if 30 < a[3] < 48 and 30 < b[3] < 48: return b
    return box(look())

# The song of the demo stands at 1:14 when it starts.
LINES = [(60 + 3 * i, f"Made up line {i} of a made-up song") for i in range(50)]
asked = []
class Server(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        asked.append(self.path)
        found = self.path.startswith("/api/search")
        words = "".join(f"[{t // 60:02}:{t % 60:02}.00] {s}\n" for t, s in LINES)
        b = json.dumps([{"duration": 212.4, "instrumental": False, "plainLyrics": "x", "syncedLyrics": words}]).encode() if found else b"{}"
        self.send_response(200 if found else 404); self.send_header("Content-Length", str(len(b))); self.end_headers(); self.wfile.write(b)
    def log_message(self, *a): pass
s = http.server.HTTPServer(("127.0.0.1", 0), Server)
threading.Thread(target=s.serve_forever, daemon=True).start()
def start(seconds): return subprocess.Popen([sys.argv[1], "--demo", "--calm", "--lyrics", f"http://127.0.0.1:{s.server_port}", "--seconds", str(seconds)])

rest(); time.sleep(1)
bare = look()
choose("Off")
p = start(16)
off = closed()
p.wait(40)
check(f"switched off, nothing is asked for: {asked}", not asked)

choose("Island")
trace.unlink(missing_ok=True)
p = start(32)
on = closed()
check(f"the island makes room for the words: {off[2] - off[0]} and {on[2] - on[0]} wide", on[2] - on[0] > off[2] - off[0] + 20)
tell("closed", look().crop((0, 0, 440, 60)))
# Only the words, without the bars.
crop = (on[0] + 37, 12, on[0] + 187, 38)
seen, last, end = 0, None, time.time() + 9
while time.time() < end:
    a = look().crop(crop); time.sleep(0.12); b = look().crop(crop)
    still = ImageChops.difference(a, b).getbbox() is None
    if still and (last is None or ImageChops.difference(b, last).getbbox()):
        seen, last = seen + 1, b
check(f"a new line every three seconds: {seen} in nine", 3 <= seen <= 4)
check(f"asked once for exactly this song, then once more widely: {asked}", [urlparse(a).path for a in asked] == ["/api/get", "/api/search"])
check("with title, artist and length", asked and parse_qs(urlparse(asked[0]).query) == {"track_name": ["Night Drive"], "artist_name": ["Sample Artist"], "duration": ["212"]})
p.wait(40)
words = trace.read_text(errors="replace") + (data / "log.txt").read_text(errors="replace") + settings.read_text()
check("the log counts the lines", "lyrics: 50 lines with times" in words)
check("but has neither words nor title", "Made up" not in words and "Night Drive" not in words)

# The page, by the button beside the title.
p = start(26); closed()
u.SetCursorPos(w // 2, 24); time.sleep(1.5)
home = look(); tell("home", home.resize((220, 310)))
d = box(home)[3]
click(171, 8 + 52 + 29); time.sleep(1.5)
page = look(); tell("page", page.resize((330, 465)))
check(f"the page with the words opens: {d} and {box(page)[3]} deep", abs(box(page)[3] - (8 + 50 + 360 + 14)) < 6)
rest()
p.wait(40)
print("LRCLIB itself:", flush=True)
subprocess.run([sys.argv[1], "--report"], timeout=180)
real = [l for l in (data / "report.txt").read_text(errors="replace").splitlines() if l.startswith("Lyrics ")]
print(real, flush=True)
if not real or " reached: " not in real[0]: print("::warning::LRCLIB did not answer")
for f in (settings, trace): f.unlink(missing_ok=True)
sys.exit(len(bad))
