"""side.py RUNS WORKERS FILE.. : single runs of the two programs in turn, each a process; medians, means and the values met"""
import subprocess, sys, statistics as S, collections
D="/home/user/mibz2/target/cfe-one/readers/memory/bin/"
n=int(sys.argv[1]); ws=sys.argv[2].split(",")
for f in sys.argv[3:]:
    for w in ws:
        v={"stock":[],"one":[]}
        for i in range(n):
            for p in (("stock","one") if i%2 else ("one","stock")):
                o=subprocess.run([D+p,f,w,"1"],capture_output=True,text=True).stdout.split()
                v[p].append(int(o[0]))
        a,b=v["stock"],v["one"]; h=lambda x: " ".join(f"{k}x{c}" for k,c in sorted(collections.Counter(round(y/1e5)/10 for y in x).items()))
        print(f"{f.split('/')[-1]:36s} w{w:>2s} median {S.median(a)/1e3:.0f} -> {S.median(b)/1e3:.0f} {100*(S.median(b)/S.median(a)-1):+.2f}%  mean {S.mean(a)/1e3:.0f} -> {S.mean(b)/1e3:.0f} {100*(S.mean(b)/S.mean(a)-1):+.2f}%\n    stock MB: {h(a)}\n    one   MB: {h(b)}",flush=True)
