"""Summarise horn-wikidata.csv (one row per Wikidata block of at least 65,536 rows).

Usage: python3 summarise.py ../data/horn-wikidata.csv
"""

import csv, math, statistics as st, sys

rows = list(csv.DictReader(open(sys.argv[1])))
I = lambda k: [int(r[k]) for r in rows]
tot = lambda k: sum(I(k))


def spread(xs):
    """Min, median and max of xs."""
    q = sorted(xs)
    return f"min {q[0]:.4f}, median {st.median(q):.4f}, max {q[-1]:.4f}"


n, r = tot("n"), tot("r")
print(f"blocks {len(rows)}; rows n {n:,}; runs r {r:,}")
print(
    f"checks: Horn verdict = wake-rule verdict in {tot('verdict_agree')}; residual rows identical in {tot('residual_agree')}; "
    f"released atoms = wake-rule free moves in {sum(r['released_atoms'] == r['wake_steps'] for r in rows)}"
)
print(f"U_min = 0 in {tot('zero_payment')} blocks")
print(
    f"footprint |F| {tot('footprint'):,} = {tot('footprint') / r:.4f} r; atoms {tot('atoms'):,}; "
    f"facts (|T∩B| + 2) {tot('facts'):,}; pairs {tot('pairs'):,} = {tot('pairs') / r:.4f} r"
)
print(
    f"released atoms {tot('released_atoms'):,} = {tot('released_atoms') / tot('atoms'):.4f} of atoms "
    f"({tot('released_rows') / n:.4f} of rows); per block atoms {spread([int(x['released_atoms']) / int(x['atoms']) for x in rows])}"
)
print(f"  per block rows {spread([int(x['released_rows']) / int(x['n']) for x in rows])}")
print(
    f"  released with both boundaries facts (no propagation) {tot('released_by_facts'):,} = {tot('released_by_facts') / tot('released_atoms'):.4f} of released; "
    f"by propagation {tot('released_atoms') - tot('released_by_facts'):,}"
)
print(
    f"wake rule: free moves {tot('wake_steps'):,} = {tot('wake_steps') / r:.4f} r (ties {tot('wake_ties'):,}); "
    f"re-tests {tot('wake_retests'):,} ({tot('wake_retests') / tot('wake_steps'):.3f} per move); pops {tot('wake_pops'):,} = {tot('wake_pops') / r:.3f} r; "
    f"bands left {tot('wake_bands_left'):,} = {tot('wake_bands_left') / r:.4f} r"
)
print(
    f"program: interior gaps {tot('interior_gaps'):,} = {tot('interior_gaps') / r:.3f} r; "
    f"Σ_e |B_e| {tot('sum_Be'):,} = {tot('sum_Be') / r:.3f} r = {tot('sum_Be') / n:.4f} n; "
    f"distinct body points {tot('body_points'):,} = {tot('body_points') / r:.3f} r; max |B_e| {max(I('max_Be')):,}"
)
print(f"  Σ|B_e| / r per block {spread([int(x['sum_Be']) / int(x['r']) for x in rows])}")
print(f"  Σ|B_e| / n per block {spread([int(x['sum_Be']) / int(x['n']) for x in rows])}")
print(
    f"propagation: marked {tot('marked'):,}, unmarked {tot('footprint') - tot('marked'):,}; clause firings {tot('firings'):,} "
    f"({tot('firings') / tot('pairs'):.4f} of pairs)"
)
R = sorted(I("lfp_rounds"))
print(
    f"least-fixed-point rounds: min {R[0]}, quartiles {R[len(R) // 4]} {R[len(R) // 2]} {R[3 * len(R) // 4]}, "
    f"p95 {R[int(0.95 * len(R))]}, max {R[-1]}"
)


def corr(a, b):
    """Pearson correlation."""
    ma, mb = st.mean(a), st.mean(b)
    return sum((x - ma) * (y - mb) for x, y in zip(a, b)) / math.sqrt(
        sum((x - ma) ** 2 for x in a) * sum((y - mb) ** 2 for y in b)
    )


print(
    f"  Pearson r(rounds, r) {corr(I('lfp_rounds'), I('r')):.3f}; r(rounds, log r) {corr(I('lfp_rounds'), [math.log(x) for x in I('r')]):.3f}"
)
t = lambda k: sum(float(x[k]) for x in rows)
print(
    f"single-thread development-host seconds (indicative only): build program {t('t_build'):.2f}, "
    f"Dowling–Gallier {t('t_dg'):.2f}, wake rule {t('t_wake'):.2f}"
)
