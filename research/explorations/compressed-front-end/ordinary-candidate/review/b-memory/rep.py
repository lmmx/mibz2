import subprocess, sys, re
from statistics import median
r, w, n = sys.argv[1:4]
for f in sys.argv[4:]:
    a, b = [], []
    for _ in range(int(n)):
        l = subprocess.run([__import__("os").environ.get("TOOL","./bin/tool"), "files", r, w, f], capture_output=True, text=True).stdout.splitlines()[-1]; m = re.search(r"% (\d+) (\d+)", l); a.append(int(m[1])); b.append(int(m[2]))
    print(r, w, f.split("/")[-1], f"median {median(b)/median(a)-1:+.2%} highest {max(b)/max(a)-1:+.2%} lowest {min(b)/min(a)-1:+.2%}", median(a), median(b), max(a), max(b), l[-20:])
