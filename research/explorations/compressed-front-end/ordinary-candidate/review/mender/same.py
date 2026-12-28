import re
r = []
for l in open("m/sched.txt"):
    g = re.match(r"(\S+) (\d+) workers (\d+) orders: same order, ours above by at most (-?\d+) bytes \((\S+)%\); highest (\d+) (\d+) \((\S+)%\)", l)
    r.append((int(g[4]), g[1], int(g[2]), int(g[3]), float(g[5]), int(g[6]), int(g[7]), float(g[8])))
for w in (2, 4, 10):
    x = sorted((a for a in r if a[2] == w), reverse=True)
    print(f"{w} workers: {len(x)} files, {sum(a[3] for a in x)} orders: above by {x[0][0]} bytes at most ({max(a[4] for a in x):+.3f}%, {x[0][1]}); the highest of all a file's orders {min(a[7] for a in x):+.1f} to {max(a[7] for a in x):+.3f}%, mean {sum(a[7] for a in x) / len(x):+.1f}%")
print("the reviewers' files:")
for a in sorted(r, key=lambda a: (a[1], a[2])):
    if not a[1].startswith("order-"): print(f"  {a[1]}, {a[2]} workers, {a[3]} orders: by {a[0]} bytes at most ({a[4]:+.1f}%); highest {a[5]} {a[6]} ({a[7]:+.1f}%)")
