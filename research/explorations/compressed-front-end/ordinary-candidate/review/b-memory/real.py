"""real.py WORKERS RUNS LAYOUT.json..: the file of a layout, in the order of the workers' own times and by the clock"""
import json, sys, subprocess, os, made
w, n = sys.argv[1:3]
for f in sys.argv[3:]:
    v = [tuple(b) for b in json.load(open(f))]; d, left = made.file(v); o = f[:-5] + ".bz2"; open(o, "wb").write(d)
    for r, e in (("3", {"OWN": "1", "WARM": "6"}), (n, {})): print("own  " if e else "clock", w, subprocess.run(["./bin/tool", "clock", w, r, o], env={**os.environ, **e}, capture_output=True, text=True).stdout.splitlines()[-1], len(d), left, flush=True)
