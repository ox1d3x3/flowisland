"""Checks that a running island (with --demo --calm) opens when the pointer rests on it, and closes after."""
import ctypes, sys, time
from PIL import ImageChops, ImageGrab, ImageStat

time.sleep(4)
move = ctypes.windll.user32.SetCursorPos
size = ImageGrab.grab().size
def look():
    return ImageGrab.grab().convert("L").crop((size[0] // 2 - 180, 60, size[0] // 2 + 180, 300))
def differs(a, b):
    return ImageStat.Stat(ImageChops.difference(a, b)).mean[0]
move(size[0] // 2, size[1] - 200)
time.sleep(2)
before = look()
move(size[0] // 2 - 2, 20)
time.sleep(0.05)
move(size[0] // 2, 20)
time.sleep(1.5)
opened = differs(before, look())
ImageGrab.grab().crop((size[0] // 2 - 260, 0, size[0] // 2 + 260, 600)).save(f"{sys.argv[1]}/screen-hover.png")
move(size[0] // 2, size[1] - 200)
time.sleep(2.5)
after = differs(before, look())
print(f"change below the island while resting on it {opened:.1f}, and after {after:.1f}")
sys.exit(opened < 5 or after > 2)
