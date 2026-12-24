"""aggregate pe_counts JSONL -> totals + x1 scaling (n-ratio for byte quantities, z-ratio for per-cut ones)"""
import json, sys
X1 = dict(n=209_697_662, r=15_141_602, m=26_567_581, z=5_824_154)
rows = [json.loads(l) for l in open(sys.argv[1] if len(sys.argv) > 1 else 'pe12.jsonl')]
S = lambda f: sum(f(d) for d in rows)
n, r, m, z = S(lambda d: d['n']), S(lambda d: d['r']), S(lambda d: d['m']), S(lambda d: d['z'])
kn, kz, kr, km = X1['n'] / n, X1['z'] / z, X1['r'] / r, X1['m'] / m
print(f"blocks {len(rows)}: n {n:,} r {r:,} m {m:,} z {z:,}  n/z {n/z:.2f} r/z {r/z:.3f} m/z {m/z:.2f}")
print(f"scale x1: by n {kn:.3f} by z {kz:.3f} by r {kr:.3f} by m {km:.3f}")
cop = S(lambda d: d['copies']); cb = S(lambda d: d['copy_bytes'])
C = lambda k: S(lambda d: d['cross'][k])
print(f"LZ77 copies {cop:,} copy bytes {cb:,}")
print(f"crossings total {C('total'):,} = {C('total')/cop:.2f}/copy = {C('total')/cb:.4f}/copied byte; x1 ~ {C('total')*kn/1e6:.1f}M (n-scaled) / {C('total')*kz/1e6:.1f}M (z-scaled)")
print(f"  lower bound sum min-side H_in/T_in {C('lower_HT'):,} ({C('lower_HT')/C('total'):.3f} of total); Hin {C('Hin'):,} Tin {C('Tin'):,}")
print(f"  end-step crossings {C('end_cross'):,} of {cop:,} copies ({C('end_cross')/cop:.4f})")
print(f"  crossing source positions that are LZ77 cuts {C('src_pos_is_cut'):,} ({C('src_pos_is_cut')/C('total'):.3f})")
print(f"  twin-prefix bytes {C('twin_prefix_bytes'):,} ({C('twin_prefix_bytes')/cb:.3f} of copied bytes)")
print(f"  >=64B: phrases {C('long64_phrases'):,} bytes {C('long64_bytes'):,} crossings {C('long64_cross'):,} ({C('long64_cross')/C('long64_phrases'):.2f}/phrase, {C('long64_cross')/C('long64_bytes'):.4f}/B) lower {C('long64_lower'):,} twin bytes {C('long64_twin_bytes')/C('long64_bytes'):.3f}")
h = [sum(d['cross']['cross_hist'][i] for d in rows) for i in range(10)]
print("  crossings per copy histogram [0,1,2,3-4,5-8,9-16,17-32,33-64,65-128,129+]:", h)
cs = S(lambda d: d['cutset_components']); cr = S(lambda d: d['cutset_rows'])
print(f"cut-row set: rows {cr:,} components {cs:,} ({cs/cr:.3f}); x1 components ~ {cs*kz/1e6:.2f}M")
print("cut-row classes (% of LZ77 cuts / base % rows):")
for k in rows[0]['cut_class_pct']:
    cu = sum(d['cut_class_pct'][k]*(d['z']-1) for d in rows)/sum(d['z']-1 for d in rows)
    ba = sum(d['base_class_pct'][k]*d['n'] for d in rows)/n
    print(f"  {k:16s} {cu:6.2f} / {ba:6.2f}")
print("zero-crossing (arithmetic resume) parses:")
for k in rows[0]['zero_cross_parse']:
    c = S(lambda d: d['zero_cross_parse'][k]['copies']); l = S(lambda d: d['zero_cross_parse'][k]['literal_steps']); b = S(lambda d: d['zero_cross_parse'][k]['copied'])
    print(f"  {k:12s} copies {c:,} ({c/z:.2f} z, {c/r:.3f} r) stepped bytes {l:,} ({l/n:.3f} n, {l/m:.2f} m) copied {b/n:.3f} n")
for k in rows[0]['zero_cross_selfconsistent']:
    g = lambda f: S(lambda d: d['zero_cross_selfconsistent'][k][f])
    print(f"  selfconsistent {k:18s} copies {g('copies'):,} ({g('copies')/z:.2f} z) steps {g('steps'):,} ({g('steps')/n:.3f} n = {g('steps')/m:.2f} m) copied {g('copied')/n:.3f} n; >=64B {g('long64'):,} ({g('long64_bytes')/n:.3f} n)")
print(f"Phi phrases (r) {S(lambda d: d['phi_phrases']):,}")
print("class-restricted copy parses (copies must end on a row of the class; else step):")
for k in rows[0]['restricted']:
    g = lambda f: S(lambda d: d['restricted'][k][f])
    print(f"  {k:16s} copies {g('copies'):>8,} ({g('copies')/z:.3f} z) stepped {g('stepped'):>9,} ({g('stepped')/n:.4f} n, {g('stepped')/m:.3f} m) copied {g('copied')/n:.4f} n  >=64B {g('long64'):,} / {g('long64_bytes')/n:.3f} n")
