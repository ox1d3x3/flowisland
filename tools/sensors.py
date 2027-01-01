"""Pretends that an app uses the microphone, and looks for the island's orange dot.

    python tools/sensors.py FlowIsland.exe SHOTS
"""
import ctypes
import os
import pathlib
import subprocess
import sys
import time
import winreg

from PIL import ImageGrab

exe, shots = sys.argv[1:]
ctypes.windll.user32.SetProcessDPIAware()
ctypes.windll.user32.SetCursorPos(200, 600)
key = winreg.CreateKey(winreg.HKEY_CURRENT_USER, r"Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\microphone\NonPackaged\C:#Test#Recorder.exe")


def tell(name, on):
    t = int((time.time() + 11644473600) * 1e7) if on else 0
    winreg.SetValueEx(key, name, 0, winreg.REG_QWORD, t)


def dots():
    im = ImageGrab.grab()
    w = im.width
    px = im.crop((w // 4, 0, w * 3 // 4, 90)).convert("RGB").getdata()
    return im, sum(r > 120 and 0.52 < g / r < 0.72 and b / r < 0.35 for r, g, b in px)  # The island may be dimmed.


tell("LastUsedTimeStart", False), tell("LastUsedTimeStop", True)
data = pathlib.Path(os.environ["LOCALAPPDATA"], "FlowIsland")
data.mkdir(exist_ok=True)
(data / "settings.json").write_text('{"welcomed": true, "greet": false}')
p = subprocess.Popen([exe, "--seconds", "16"])
time.sleep(5)
before = dots()[1]
tell("LastUsedTimeStart", True), tell("LastUsedTimeStop", False)
time.sleep(1.5)
dots()[0].crop((0, 0, ImageGrab.grab().width, 200)).save(f"{shots}/screen-microphone.png")
time.sleep(4.5)
during = dots()[1]
tell("LastUsedTimeStop", True)
time.sleep(2)
after = dots()[1]
winreg.DeleteKey(winreg.HKEY_CURRENT_USER, r"Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\microphone\NonPackaged\C:#Test#Recorder.exe")
p.wait(30)
(data / "settings.json").unlink()
print(*(data / "log.txt").read_text(errors="replace").splitlines()[-6:], sep="\n")
print("orange pixels before, during and after:", before, during, after)
sys.exit(not (during >= 9 and before == after == 0))
