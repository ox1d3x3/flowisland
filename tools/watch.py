import sys,time,ctypes
from PIL import ImageGrab
ctypes.windll.user32.SetProcessDPIAware(); w=ctypes.windll.user32.GetSystemMetrics(0)
for i in range(45): ImageGrab.grab((w//2-350,0,w//2+350,60)).save(f"{sys.argv[1]}/real-{i:03}.png"); time.sleep(2)
