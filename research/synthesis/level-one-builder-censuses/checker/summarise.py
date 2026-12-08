"""Summarise the level-one builder censuses (frozen registration, section 4).

    python3 -I summarise.py blocks-heldout.tsv blocks-train.tsv floors-heldout.tsv floors-train.tsv
"""
import csv
import sys
from collections import Counter


def rows(path):
    with open(path) as f:
        return list(csv.DictReader(f, delimiter="\t"))


def tot(rs, k):
    return sum(int(r[k]) for r in rs)


def pct(a, b):
    return f"{100 * a / b:.2f}%" if b else "n/a"


def blocks_summary(name, rs):
    rs = [r for r in rs if r["valid"] == "1"]
    print(f"== {name}: {len(rs)} valid blocks; gate mismatches {tot(rs, 'mismatch')}; "
          f"group tag/selector mismatches {tot(rs, 'group_bad')}")
    W, groups, rws = tot(rs, "W"), tot(rs, "groups"), tot(rs, "rows")
    print(f"piece visits W {W:,}; exit groups {groups:,}; rows {rws:,}; floors {tot(rs, 'floors'):,}")
    print("-- C1: per-floor changes (sums over floors)")
    m1 = tot(rs, "m_minus_1")
    print(f"   sum(m - 1) = {m1:,}")
    for f in ("full", "head", "tail"):
        g, b, u = tot(rs, "g_" + f), tot(rs, "b_" + f), tot(rs, "u_" + f)
        rho = b / (b + g) if b + g else 0
        # Best whole-bucket order: boundary changes >= (m-1) - u; removable <= b - ((m-1) - u).
        removable = max(0, b - (m1 - u))
        print(f"   phi_{f}: internal sum g = {g:,}; canonical boundary changes B = {b:,}; "
              f"G_can - 1 = {g + b:,}; rho (registered bound) = {rho:.4f}; "
              f"matching bound u = {u:,}; removable <= {removable:,} = {pct(removable, g + b)} of G_can - 1")
    print("-- C2: selector synchronisation")
    vs, vl, vy = tot(rs, "visit_single"), tot(rs, "visit_live"), tot(rs, "visit_synced")
    print(f"   piece visits: single-run {pct(vs, W)}; broken, live payload {pct(vl, W)}; synchronised {pct(vy, W)}")
    cats = ["single", "noint", "unsync", "d1", "d2", "d3", "d4plus"]
    gr = {c: tot(rs, "gr_" + c) for c in cats}
    rw = {c: tot(rs, "rw_" + c) for c in cats}
    print("   groups: " + "; ".join(f"{c} {gr[c]:,} ({pct(gr[c], groups)})" for c in cats))
    print("   rows:   " + "; ".join(f"{c} {rw[c]:,} ({pct(rw[c], rws)})" for c in cats))
    withint = gr["unsync"] + gr["d1"] + gr["d2"] + gr["d3"] + gr["d4plus"]
    p1 = gr["d1"] / withint if withint else 0
    print(f"   groups with >= 1 internal run: {withint:,}; p1 (synchronised at depth 1) = {p1:.4f}")
    synced = gr["d1"] + gr["d2"] + gr["d3"] + gr["d4plus"]
    print(f"   mean letters acquired at synchronisation: {tot(rs, 'sync_len_sum') / synced:.2f}")
    hist = Counter()
    for r in rs:
        for kv in filter(None, r["unsync_internal_hist"].split(",")):
            k, v = kv.split(":")
            hist[int(k)] += int(v)
    print("   unsynchronised residue, internal run lengths: "
          + ", ".join(f"{k}:{v}" for k, v in sorted(hist.items())))
    return p1


def floors_summary(name, rs):
    rs = [r for r in rs if int(r["m"]) >= 2]
    print(f"== {name} floors with m >= 2: {len(rs):,}")
    dom = sum(int(r["g_tail"]) > int(r["b_tail"]) for r in rs)
    print(f"   phi_tail: floors with sum g > B: {pct(dom, len(rs))}")
    ms = sorted(int(r["m"]) for r in rs)
    print(f"   m: median {ms[len(ms) // 2]}, p90 {ms[int(len(ms) * .9)]}, max {ms[-1]}")
    big = [r for r in rs if int(r["pieces"]) >= 1000]
    g = sum(int(r["g_tail"]) for r in big)
    b = sum(int(r["b_tail"]) for r in big)
    print(f"   floors with >= 1000 pieces: {len(big):,}; phi_tail sum g {g:,} vs B {b:,}")


def main():
    bh, bt, fh, ft = sys.argv[1:5]
    p1 = blocks_summary("held-out", rows(bh))
    blocks_summary("training", rows(bt))
    floors_summary("held-out", rows(fh))
    floors_summary("training", rows(ft))
    head = rows(bh)
    g = sum(int(r["g_head"]) for r in head if r["valid"] == "1")
    b = sum(int(r["b_head"]) for r in head if r["valid"] == "1")
    rho = b / (b + g)
    c1 = "CLOSE" if rho < 0.10 else ("OPEN" if rho >= 0.25 else "MARGINAL")
    print(f"== frozen rules (held-out): C1 rho_head = {rho:.4f} -> {c1}; C2 p1 = {p1:.4f} -> "
          f"{'CONFIRMED' if p1 >= 0.90 else 'REFUTED'}")


main()
