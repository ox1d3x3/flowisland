"""Checks that a running island (with --demo --calm) opens when the pointer rests on it, and closes after."""
import ctypes, sys, time
from PIL import ImageGrab

time.sleep(4)
move = ctypes.windll.user32.SetCursorPos
size = ImageGrab.grab().size
def black(y=150):
    s = ImageGrab.grab()
    row = [sum(s.getpixel((s.width // 2 + x, y))[:3]) for x in range(-150, 151, 10)]
    return sum(v < 150 for v in row) > len(row) / 2
move(size[0] // 2, size[1] - 200)
time.sleep(2)
before = black()
move(size[0] // 2 - 2, 20)
time.sleep(0.05)
move(size[0] // 2, 20)
time.sleep(1.5)
opened = black()
ImageGrab.grab().crop((size[0] // 2 - 260, 0, size[0] // 2 + 260, 600)).save(f"{sys.argv[1]}/screen-hover.png")
move(size[0] // 2, size[1] - 200)
time.sleep(2.5)
after = black()
print("panel before, during and after resting on the island:", before, opened, after)
sys.exit((before, opened, after) != (False, True, False))
