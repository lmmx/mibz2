#!/usr/bin/env python3
"""Reprice the hole pricer's LZ77 copy oracle (holes.py `copies`, frozen scheme, branch
claude/exciting-shannon-0vsbqx e7c6cb45) with the measured greedy-LZ77 counts of the real 233 blocks.

CONDITIONAL (oracle) ALLOWANCE: the parse, its sources and the rank at every phrase end are FREE here; this
is an upper bound on what any phrase-end-rank constructor can be worth, not a mechanism.
- all phrases: holes.copies(oracle=True) with n_copies = z instead of n / 42.5;
- long phrases only (length >= lam), the rest chased by Open: saved = chase * f_vis + spell * (w_m * f_vis +
  w_long * f_ls), with f_vis = Open visits whose time lies in a copied phrase / m and f_ls = long spells (> 16 B
  words) whose visit lies in a copied phrase / all long spells (holes.copies would treat long spells as
  visit-proportional); added = copies * (hop + word_copy_le64_avx2) + copied bytes * word_copy_chunk32_byte,
  exactly the oracle branch of holes.copies. bar = 3% of the route, as in holes.py.
usage: python3 oracle_value.py  (needs the holes worktree; reads results/lz_long.[0-3].tsv)
"""
import csv
import glob
import pathlib
import sys

HERE = pathlib.Path(__file__).resolve().parent
HOLES = pathlib.Path("/tmp/claude-0/s/613950128668/scratchpad/holes-wt/research/explorations/synth-operation-holes")
sys.path.insert(0, str(HOLES))
import holes as H  # noqa: E402

rows = []
for f in sorted(glob.glob(str(HERE / "results/lz_long.[0-3].tsv"))):
    rows += list(csv.DictReader(open(f), delimiter="\t"))
assert len(rows) == 233
T = lambda k: sum(int(r[k]) for r in rows)  # noqa: E731
n, m, z, LS = T("n"), T("m"), T("z"), T("ls")
assert n == H.N["n"] and m == H.N["m"]
print(f"n {n:,} m {m:,} z {z:,} long spells {LS:,} (BRIEF 1,707,792) long-spell bytes {T('ls_bytes'):,}\n")
print("| oracle (parse + phrase-end ranks FREE) | mode | copies | copied bytes % | visits removed % m | long spells removed % | saved ms | added ms | net ms | net - bar (constructor ceiling) | ns per copy end |")
print("|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|")
for mode in ("10t_par_fused", "10t_direct"):
    r = H.Route(mode)
    tbl = r.planner._base_stage_table(r.mode)
    sp = H.SPELL[r.mode]
    w = tbl[sp]["weights"]
    hop = r.stage["chase_or_walk"] * 1e6 / m
    s, a, net = H.copies(r, 0, 0, round(n / 42.5), n, m, oracle=True)
    print(f"| all phrases at 42.5 B (BRIEF / holes.py) | {mode} | {round(n / 42.5):,} | 100 | 100 | 100 | {s} | {a} | {net} | {net - r.bar:.2f} | {(net - r.bar) * 1e6 / round(n / 42.5):.1f} |")
    s, a, net = H.copies(r, 0, 0, z, n, m, oracle=True)
    print(f"| all phrases, measured z (n/z = {n / z:.2f}) | {mode} | {z:,} | 100 | 100 | 100 | {s} | {a} | {net} | {net - r.bar:.2f} | {(net - r.bar) * 1e6 / z:.1f} |")
    for x in (8, 16, 32, 64, 128, 256, 1024):
        c, byt, vis, lsv = T(f"cnt{x}"), T(f"byt{x}"), T(f"vis{x}"), T(f"lsv{x}")
        fv, fl = vis / m, lsv / LS
        saved = r.stage["chase_or_walk"] * fv + r.stage[sp] * (w["m"] * fv + w["long_spells"] * fl)
        added = (c * hop + c * H.ns("word_copy_le64_avx2") + byt * H.ns("word_copy_chunk32_byte")) / 1e6
        net = saved - added
        print(f"| phrases >= {x} B only, rest chased | {mode} | {c:,} | {100 * byt / n:.2f} | {100 * fv:.2f} | {100 * fl:.2f} | "
              f"{saved:.2f} | {added:.2f} | {net:.2f} | {net - r.bar:.2f} | {(net - r.bar) * 1e6 / c:.1f} |")
