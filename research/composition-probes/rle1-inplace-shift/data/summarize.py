import csv, statistics as st, sys
rows = list(csv.DictReader(open(sys.argv[1]), delimiter='\t'))
d = {(r['corpus'], int(r['rep']), r['arm']): int(r['ns']) for r in rows}
reps = sorted({int(r['rep']) for r in rows})
arms = [a for a in dict.fromkeys(r['arm'] for r in rows) if a != 'ship']
for c in dict.fromkeys(r['corpus'] for r in rows):
    base = [d[(c, i, 'ship')] for i in reps]
    print(f"{c}\tship median {st.median(base)/1e6:.3f} ms\tspread {max(base)/min(base):.3f}")
    for a in arms:
        rat = sorted(d[(c, i, a)] / d[(c, i, 'ship')] for i in reps)
        q = st.quantiles(rat, n=4)
        print(f"  {a}\tmedian {st.median(rat):.4f}\tIQR [{q[0]:.4f}, {q[2]:.4f}]\trange [{rat[0]:.4f}, {rat[-1]:.4f}]\twins {sum(x < 1 for x in rat)}/{len(rat)}")
