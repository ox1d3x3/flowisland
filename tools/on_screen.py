"""Checks that a running island (with --demo) really reaches the screen, and saves what is there."""
import base64, io, sys, time
from PIL import ImageGrab

time.sleep(5)
dark = 0
for n in range(3):
    s = ImageGrab.grab()
    w = s.width
    top = s.crop((w // 2 - 260, 0, w // 2 + 260, 400))
    top.save(f"{sys.argv[1]}/screen-{n}.png")
    # The black theme leaves a dark middle under the top edge.
    r, g, b = s.getpixel((w // 2, 14))[:3]
    print(f"{s.size}, colour in the middle {r},{g},{b}, beside it {s.getpixel((w // 2 - 250, 14))[:3]}")
    dark += r + g + b < 200
    if n == 1:
        out = io.BytesIO()
        top.convert("RGB").save(out, "JPEG", quality=60)
        print("picture", base64.b64encode(out.getvalue()).decode())
    time.sleep(2)
sys.exit(dark < 2)
