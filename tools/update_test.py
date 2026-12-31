"""Runs a real update against a local stand-in for GitHub.

    python tools/update_test.py OLD.exe NEW.exe NEW_VERSION BROKEN.exe

Checks that OLD replaces itself with NEW and starts it, that a wrong checksum
is refused, and that a version which stops at once (BROKEN) is undone.
Set RUNNER to a prefix such as `wine` to run it elsewhere.
"""
import hashlib
import http.server
import json
import os
import pathlib
import shlex
import shutil
import subprocess
import sys
import tempfile
import threading
import time

old, new, version, broken = sys.argv[1:]
runner = shlex.split(os.environ.get("RUNNER", ""))
data = pathlib.Path(os.environ.get("APPDIR") or os.path.join(os.environ["LOCALAPPDATA"], "FlowIsland"))
root = pathlib.Path(tempfile.mkdtemp())


class Quiet(http.server.SimpleHTTPRequestHandler):
    def __init__(self, *a):
        super().__init__(*a, directory=str(root / "site"))

    def log_message(self, *a):
        pass


server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Quiet)
threading.Thread(target=server.serve_forever, daemon=True).start()


def publish(exe, checksum=None):
    shutil.rmtree(root / "site", ignore_errors=True)
    for p in ("latest/download", f"download/v{version}"):
        (root / "site" / p).mkdir(parents=True)
    shutil.copy(exe, root / "site" / f"download/v{version}/FlowIsland.exe")
    checksum = checksum or hashlib.sha256(pathlib.Path(exe).read_bytes()).hexdigest()
    (root / "site/latest/download/update.json").write_text(json.dumps({"version": version, "sha256": checksum}))


def stop_copies():
    """The copy that takes over runs until told to stop, and only one may run at a time."""
    subprocess.run([*runner, "taskkill", "/f", "/im", "FlowIsland.exe"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    time.sleep(2)


def attempt(name, exe, expect, want, checksum=None):
    """Runs OLD in a new folder until its log says `expect`, then compares the program with `want`."""
    print(f"-- {name}", flush=True)
    publish(exe, checksum)
    folder = root / name
    folder.mkdir()
    app = folder / "FlowIsland.exe"
    shutil.copy(old, app)
    data.mkdir(parents=True, exist_ok=True)
    (data / "settings.json").write_text('{"welcomed": true}')
    log = data / "log.txt"
    log.unlink(missing_ok=True)
    # The first copy ends by itself in time, also if nothing happens.
    p = subprocess.Popen([*runner, str(app), "--seconds", "60", "--update-from", f"http://127.0.0.1:{server.server_port}/"])
    text = ""
    for _ in range(100):
        time.sleep(1)
        text = log.read_text(errors="replace") if log.exists() else ""
        if expect in text:
            break
    p.wait(120)
    stop_copies()
    print(text)
    if expect not in text:
        sys.exit(f"{name}: the log never said: {expect}")
    if app.read_bytes() != pathlib.Path(want).read_bytes():
        sys.exit(f"{name}: the wrong program is in place")
    left = sorted(f.name for f in folder.iterdir())
    print("files:", left, flush=True)
    if "FlowIsland.new.exe" in left:
        sys.exit(f"{name}: the download was left behind")


attempt("bad-checksum", new, "does not match its checksum", old, "0" * 64)
attempt("broken", broken, "staying on", old)
if json.loads((data / "settings.json").read_text())["failed_update"] != version:
    sys.exit("broken: the version would be tried again")
attempt("update", new, f"replaced by {version}", new)
print("updates work")
