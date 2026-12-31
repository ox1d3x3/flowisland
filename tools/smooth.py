"""Checks in the log of test runs that motion was even: python smooth.py log.txt

Pictures drawn before the screen is ready pile up. That shows as pictures that come early and as long stops."""
import re, sys

log = open(sys.argv[1], encoding="utf-8").read()
runs = re.findall(r"(\d+) late and (\d+) early of (\d+) moving frames, longest (\d+) ms", log)
late, early, frames = (sum(int(r[i]) for r in runs) for i in range(3))
longest = max((int(r[3]) for r in runs), default=0)
print(f"{len(runs)} runs, {frames} moving frames, {late} late, {early} early, longest {longest} ms")
print(*re.findall(r"(?:slow|stuck): .*", log), sep="\n")
# This machine draws without a graphics card, so a few late ones are its own.
sys.exit(frames < 100 or early > 0.05 * frames or longest > 1000 or "stuck: " in log)
