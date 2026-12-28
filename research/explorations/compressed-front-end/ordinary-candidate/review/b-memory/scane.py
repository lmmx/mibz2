import subprocess, sys, re
r, w, fs = sys.argv[1], sys.argv[2], sys.argv[3:]
P = re.compile(r"candidate ([+-][\d.]+)% ([+-][\d.]+)%  shipped again ([+-][\d.]+)% ([+-][\d.]+)%")
def go(n, f): l = subprocess.run([sys.executable, "each.py", r, w, str(n), f], capture_output=True, text=True).stdout.strip(); return l, [float(x) for x in P.search(l).groups()]
a, b, s = [], [], []
for f in fs:
    l, x = go(7, f); s.append(x[0])
    if x[0] > 5 and x[1] > 5: a.append(f)
    if x[2] > 5 and x[3] > 5: b.append(f)
print(r, w, len(fs), "files, 7 runs: candidate above by both", len(a), "shipped again", len(b), f"mean of the candidate's medians {sum(s)/len(s):+.2f}%", flush=True)
ca = cb = 0
for f in a + b:
    l, x = go(31, f); u = x[0] > 5 and x[1] > 5; v = x[2] > 5 and x[3] > 5; ca += u; cb += v
    if u or v: print("  31 runs:", l, flush=True)
print("after 31 runs: candidate", ca, "shipped again", cb)
