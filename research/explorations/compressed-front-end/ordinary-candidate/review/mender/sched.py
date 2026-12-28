import re,sys
rows=[]
for l in open("m/sched.txt"):
    g=re.match(r"(\S+) (\d+) workers (\d+) orders: same order, ours above by at most (-?\d+) bytes \((\S+)%\); highest (\d+) (\d+) \((\S+)%\)",l)
    if g: rows.append((int(g[4]),g[1],int(g[2]),int(g[3]),float(g[5]),int(g[6]),int(g[7]),float(g[8])))
rows.sort(reverse=True)
for w in (2,4,10):
    r=[x for x in rows if x[2]==w]
    print(f"{w} workers: {len(r)} files, {sum(x[3] for x in r)} orders: this decoder above by {r[0][0]} bytes at most ({max(x[4] for x in r):+.3f}%); the highest of all a file's orders {min(x[7] for x in r):+.1f} to {max(x[7] for x in r):+.3f}%, mean {sum(x[7] for x in r)/len(r):+.1f}%")
print("the five nearest:")
for x in rows[:5]: print(f"  {x[1]}, {x[2]} workers: by {x[0]} bytes at most; highest of its orders {x[5]} {x[6]}")
print("the reviewers' files:")
for x in sorted(rows,key=lambda x:(x[1],x[2])):
    if re.match("(two|four|eight|wait|refused)-",x[1]): print(f"  {x[1]}, {x[2]} workers: by {x[0]} bytes at most ({x[4]:+.1f}%); highest {x[5]} {x[6]} ({x[7]:+.1f}%)")
