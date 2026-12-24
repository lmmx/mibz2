"""Check that each ledger citation's key strings occur at (or near) the cited lines; report true lines."""
import subprocess, sys, re
R = '/home/user/mibz2'
SRC = {
 'DE': ('9792490c', 'frontier/dead-ends.tsv'),
 'RS': ('9792490c', 'docs/journal/2026-12-08-routing-and-spelling/README.md'),
 'RP': ('9792490c', 'docs/journal/2026-12-21-representation-programme.md'),
 'RC': ('9792490c', 'docs/journal/2026-11-24-algorithm-level/rauzy-census/results/README.md'),
 'LY': ('9792490c', 'docs/journal/monodromy/2026-11-10-lyndon-literature.md'),
 'LTA': ('89483dc7', 'research/composition-probes/lf-text-anchors/README.md'),
 'LTAT': ('89483dc7', 'research/composition-probes/lf-text-anchors/THEORY.md'),
 'RTFR': ('6e942815', 'research/composition-probes/run-text-fold/README.md'),
 'RTFL': ('6e942815', 'research/composition-probes/run-text-fold/LOG.md'),
 'RTFM': ('6e942815', 'research/composition-probes/run-text-fold/METHODS.md'),
 'PGD': ('edda8f27', 'research/composition-probes/prefix-group-decoder/README.md'),
 'SOH': ('e7c6cb45', 'research/explorations/synth-operation-holes/README.md'),
 'RD': ('ecaa416b', 'docs/journal/2026-12-22-reimagined-decoder.md'),
}
cache = {}
def norm(s):
    for a, b in (('\u00d7', 'x'), ('\u2212', '-'), ('\u2013', '-'), ('\u2014', '-'), ('**', ''), ('`', ''), ('\u2009', ' '), ('\u202f', ' ')):
        s = s.replace(a, b)
    return s
def lines(key):
    if key not in cache:
        if key in SRC:
            rev, path = SRC[key]
            txt = subprocess.run(['git', '-C', R, 'show', f'{rev}:{path}'], capture_output=True, text=True).stdout
        else:
            txt = open(f'{R}/{key}').read()
        cache[key] = [norm(l) for l in txt.split('\n')]
    return cache[key]
def check(key, lo, hi, needles):
    L = lines(key)
    if not L or L == ['']:
        print(f'!! {key}: EMPTY SOURCE'); return
    out = []
    for nd in needles:
        nd = norm(nd)
        win = range(max(0, lo - 1 - 2), min(len(L), hi + 2))
        if any(nd in L[i] for i in win):
            continue
        where = [i + 1 for i, l in enumerate(L) if nd in l]
        out.append(f'{nd!r} -> {where[:8]}')
    print(f'{"ok" if not out else "XX"} {key}:{lo}-{hi} ' + ('' if not out else '; '.join(out)))
if __name__ == '__main__':
    exec(open(sys.argv[1]).read())
