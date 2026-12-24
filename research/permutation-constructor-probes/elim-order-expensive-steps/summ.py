import csv, collections, sys
r=list(csv.DictReader(open(sys.argv[1]),delimiter='\t'))
S=collections.defaultdict(lambda: collections.Counter())
for x in r:
    for k in ['steps','bot','top','eq','self','puts','put_bytes','sel_ns','relink_ns','v6b_ns','bm8_ns']: S[x['arm']][k]+=float(x[k])
o=S['orig']
for a,c in S.items(): print(f"{a:13s} steps {c['steps']:9.0f} ({c['steps']/o['steps']-1:+.3f}) bot {c['bot']:7.0f} top {c['top']:8.0f} puts {c['puts']:8.0f} ({c['puts']/o['puts']-1:+.3f}) pB {c['put_bytes']/1e6:5.1f}M v6b {c['v6b_ns']/1e6:6.2f} ({c['v6b_ns']/o['v6b_ns']:.3f}) bm8 {c['bm8_ns']/1e6:6.2f} ({c['bm8_ns']/o['bm8_ns']:.3f}) sel {c['sel_ns']/1e6:5.2f} relink {c['relink_ns']/1e6:5.2f}")
