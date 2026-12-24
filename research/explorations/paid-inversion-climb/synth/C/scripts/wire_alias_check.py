#!/usr/bin/env python3
"""wire_alias_check.py (paid-inversion-climb): independent adversarial check of INV1 cell `wiring`
candidate W2, `AliasedLinks` (Links tail placed over the dead Syms + Runs scratch).

Build-free. Python 3 + numpy on the shared captures, the pinned source as text, block-costs.tsv and the
i9 stage counters. Nothing is compiled or timed.

    python3 wire_alias_check.py            # parts A-E; about a minute

A. Source guards. The liveness facts the verdict rests on, asserted against the pinned shipped source
   (/home/user/scratch/pic/base/src, 10ffe9de12b6) and #3940's head 3e28f5db (`git show`). A guard that
   fails stops the script: the argument would not hold at that pin.
B. Per capture: exact counts from the arrays (m, ns, arena nodes from the strips, nsym, run records cut at
   CAP 127), checked against block-costs.tsv on the 8 x1 blocks; the inventor's cov256 reproduced with the
   inventor's own hot formula; the corrected hot (16 B a node on the OSF route); the liveness audit of the
   stated layout at X = 256 KiB (records overwritten by wiring and by the arena, strips against X).
C. Coverage of the true Links tail for each variant (stated; Syms only; Syms + Runs with a re-decode
   rescue; #3940 as it stands; #3940 with the rescue), on the 233 x1 Open blocks of block-costs.tsv (the
   objective's population), on the 8 x1 captures and on the 8 distinct captures, with the best fixed X.
D. Prices: the inventor's credit model (covered share of the wiring backend excess) on each variant.
E. The stated body on a post-wiring refusal: what `runs::fill` -> `fill_avx2_trusted` (runs.rs:1853,
   1967-1994) reads when Links words have overwritten the records and `trusted` is still set; its store
   cursor is the running sum of the records' len fields, bounded below from the captures' tour.
"""
import csv
import json
import re
import subprocess
import sys
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
INV = HERE.parents[2]
REPO = INV.parents[2]
SRC = Path("/home/user/scratch/pic/base/src")
PR3940 = "3e28f5db"
sys.path.insert(0, str(INV / "captures"))
from load import blocks, load  # noqa: E402

CAP = 127
KIB = 1024
X_STATED = 256 * KIB
BAR = 10.58
GRID = [x * 8 * KIB for x in range(0, 129)]          # 0 .. 1024 KiB, 8 KiB steps


# ---------------------------------------------------------------- A. source guards
def guard(text, pattern, what):
    hit = re.search(pattern, text, re.S)
    print(f"  guard {'OK ' if hit else 'FAIL'} {what}")
    if not hit:
        raise SystemExit(f"source guard failed: {what}")


def part_a():
    print("A. source guards (pin 10ffe9de12b6 and #3940 head 3e28f5db)")
    c = (SRC / "placed/contiguous.rs").read_text()
    guard(c, r"try_program\(&s\.runs, n, ptr.*?return Some\(Plan.*?invert_and_unrle_runs\(&s\.runs, n, ptr",
          "contiguous.rs plan(): a None from try_program falls through to invert_and_unrle_runs(&s.runs)")
    guard(c, r"NotHandled => \{\s*if !s\.inverse\.invert_runs\(&s\.runs",
          "contiguous.rs plan(): NotHandled then invert_runs(&s.runs)")
    o = (SRC / "open.rs").read_text()
    guard(o, r"let built = self\.open\.construct_capped::<true, true>\(.*?let captured = plan\.capture\(",
          "open.rs try_program: construct_capped (Pass 1 .. wiring) runs before capture")
    guard(o, r"const NONE: Cap = Cap \{\s*m: u32::MAX,\s*strips: usize::MAX",
          "open.rs Cap::NONE: no strip cap on outright blocks (1/64 <= r/n < 0.10)")
    guard(o, r"if self\.ns < self\.cap_strips \{\s*let at = 3 \* self\.ns;",
          "open.rs push_strip: strips written at edges[3ns..] while ns < cap_strips")
    p = (SRC / "open/out_tail_tour/program.rs").read_text()
    guard(p, r"interval_rle::edited_length\(o, n, m, root, bits\) else \{.*?return None;",
          "program.rs capture: an edited_length decline returns None (after wiring)")
    guard(p, r"self\.record\(&mut o\.edges\[\.\.m\], root, bits, stop, n, pages, scratch\)\?;",
          "program.rs capture: a chase_pages refusal returns None (after wiring)")
    guard(p, r"witness::BYPASS\.load",
          "program.rs capture: the test arm witness::BYPASS refuses every capture (after wiring)")
    r = (SRC / "runs.rs").read_text()
    guard(r, r"if r\.trusted && n == r\.len \{.*?unsafe \{ fill_avx2_trusted\(runs, n as u32, next, &mut tt\.0\) \}",
          "runs.rs fill: trusted records take the unchecked AVX2 fill")
    guard(r, r"unsafe fn fill_avx2_trusted.*?_mm256_storeu_si256\(out\.add\(w\)",
          "runs.rs fill_avx2_trusted: stores at out.add(w) with no bound but the records' tiling")
    b = (SRC / "bwt.rs").read_text()
    guard(b, r"fn invert_runs\(.*?crate::runs::fill\(r, n, &mut self\.tt, k\)",
          "bwt.rs invert_runs (the fallback) calls runs::fill on the records")
    e = (SRC / "open/endpoint.rs").read_text()
    guard(e, r"impl Links for Narrow \{\s*const STRIDE: usize = 4;", "endpoint.rs: a Narrow node is 4 u32")
    f = (SRC / "open/endpoint/out_scratch_flat.rs").read_text()
    guard(f, r"let \(hdr, arena\) = edges\.split_at_mut\(hdr_words\);",
          "out_scratch_flat.rs: OSF nodes start at edges[4ns], no rule region in edges (tape in work)")
    guard(f, r"let at = id as usize \* L::STRIDE;", "out_scratch_flat.rs node(): node id at STRIDE words")
    try:
        c40 = subprocess.run(["git", "-C", str(REPO), "show", f"{PR3940}:src/placed/contiguous.rs"],
                             check=True, capture_output=True, text=True).stdout
        k40 = subprocess.run(["git", "-C", str(REPO), "show", f"{PR3940}:src/runs/ranks.rs"],
                             check=True, capture_output=True, text=True).stdout
    except subprocess.CalledProcessError as err:
        raise SystemExit(f"cannot read #3940 head {PR3940}: {err}")
    guard(c40, r"try_program_ranks\(.*?return Some\(Plan.*?let n = runs::front_compact\(&b, &mut s\.runs, k\)",
          "#3940 plan(): a None from try_program_ranks re-runs front_compact on the symbols b")
    guard(k40, r"there is no record and\s*//! no first pass",
          "#3940 ranks.rs: the ranks front writes no run records")
    guard(k40, r"Whatever this declines, the\s*//! shipped front and first pass decide from the untouched symbols",
          "#3940 ranks.rs: the symbols must stay untouched until the ranks program is accepted")
    print()


# ---------------------------------------------------------------- B. captures
def records_of(L):
    """run records of L as runs::front writes them: maximal runs cut at CAP = 127"""
    edge = np.flatnonzero(np.diff(L.astype(np.int16)) != 0)
    starts = np.concatenate([[0], edge + 1])
    lens = np.diff(np.concatenate([starts, [len(L)]]))
    return int(((lens + CAP - 1) // CAP).sum()), len(lens)


def nodes_of(strips, n):
    """initial OSF arena nodes (sentinel excluded): a node a strip plus a gap node for each maximal run
    of retained rows between strips, in domain (from) order and in image (to) order (out_scratch_flat.rs
    551-622)"""
    st = np.asarray(strips, dtype=np.int64)
    ns = len(st)
    if ns == 0:
        return 1
    gaps = 0
    for col in (0, 1):
        s = st[np.argsort(st[:, col], kind="stable")]
        start, end = s[:, col], s[:, col] + s[:, 2]
        prev_end = np.concatenate([[0], end[:-1]])
        gaps += int((start > prev_end).sum()) + int(end[-1] < n)
    return ns + gaps


def overlap(a0, a1, b0, b1):
    return max(0, min(a1, b1) - max(a0, b0))


def costs_rows():
    rows = list(csv.DictReader(open(REPO / "research/cost-map/results/block-costs.tsv"), delimiter="\t"))
    return {int(r["block"]): r for r in rows if r["is_open"] == "1"}


def capture_rows():
    bc = costs_rows()
    out = []
    print("B. captures: counts, the inventor's cov256 reproduced, corrected hot, liveness audit at X = 256 KiB")
    for b in blocks():
        B = load(b)
        L = np.asarray(B.L)
        n = B.n
        m = int(np.asarray(B.thin).sum())
        ns = len(B.strips)
        nodes = nodes_of(B.strips, n)
        assert int(B.meta["nsym"]) == len(B.syms)
        syms = np.asarray(B.syms)
        assert int(syms[-1]) == int(syms.max())          # the capture's last symbol is EOB
        nsym = len(syms) - 1                             # SymBuf.bytes: EOB is implicit (block.rs:32)
        R, Lruns = records_of(L)
        tag = f"{b[0]}-b{b[1]}"
        chk = ""
        if b[0] == "x1":
            r = bc[b[1]]
            ok = (int(r["m"]) == m and int(r["strips"]) == ns and int(r["init_nodes"]) == nodes
                  and int(r["huff_syms"]) == nsym and int(r["mtf_runs"]) == R)
            assert ok, (tag, r["m"], m, r["strips"], ns, r["init_nodes"], nodes, r["huff_syms"], nsym,
                        r["mtf_runs"], R)
            chk = " block-costs=exact"
        hot_true = 16 * ns + 16 * (nodes + 1)          # hdr 4ns u32 + 4 u32 a node, sentinel included
        hot_inv = 4 * (4 * ns + 8 * (nodes + 1))       # the inventor's formula (8 u32 a node)
        links = 4 * m
        tail_inv = max(0, links - hot_inv)
        dead_inv = nsym + 2 * Lruns
        cov_inv = overlap(X_STATED, X_STATED + dead_inv, hot_inv, links)
        # liveness audit of the stated layout: Syms at [X, X+nsym), Runs at [X+nsym, X+nsym+2R)
        r0, r1 = X_STATED + nsym, X_STATED + nsym + 2 * R
        rec_wired = overlap(r0, r1, 0, links) // 2
        rec_arena = overlap(r0, r1, 16 * ns, hot_true) // 2
        row = dict(tag=tag, n=n, m=m, ns=ns, nodes=nodes, nsym=nsym, R=R, Lruns=Lruns, links=links,
                   hot_true=hot_true, hot_inv=hot_inv, tail_inv=tail_inv, cov_inv=cov_inv,
                   rec_wired=rec_wired, rec_arena=rec_arena, strips_end=12 * ns)
        out.append(row)
        print(f"  {tag:8s} m={m:6d} ns={ns:4d} nodes={nodes:5d} nsym={nsym:6d} R={R:6d} (L runs {Lruns:6d})"
              f" hot_inv={hot_inv/KIB:6.1f}K hot_true={hot_true/KIB:6.1f}K links={links/KIB:6.1f}K"
              f" | records overwritten by wiring {rec_wired:6d} of {R} ({rec_wired/R:5.1%}), by the arena"
              f" {rec_arena:5d}; strips end {12*ns/KIB:5.1f}K{chk}")
    for t in ("x1", "dev"):
        rs = [r for r in out if r["tag"].startswith(t)]
        ti, ci = sum(r["tail_inv"] for r in rs), sum(r["cov_inv"] for r in rs)
        tt = sum(max(0, r["links"] - r["hot_true"]) for r in rs)
        nb = sum(r["rec_wired"] > 0 for r in rs)
        print(f"  {t:3s} inventor's cov256 reproduced = {ci/ti:.4f} (tail/links {ti/sum(r['links'] for r in rs):.4f});"
              f" true tail/links {tt/sum(r['links'] for r in rs):.4f}; blocks whose records wiring"
              f" overwrites: {nb}/{len(rs)}; records overwritten {sum(r['rec_wired'] for r in rs)/sum(r['R'] for r in rs):.1%}")
    print()
    return out


# ---------------------------------------------------------------- C. variants
VARIANTS = {
    # name: (dead bytes as a function of the row, which pin, exact as stated?)
    "V0 stated: Syms + Runs, no rescue": lambda r: r["nsym"] + 2 * r["R"],
    "V1 master, Syms only (+ lit/one bitmaps)": lambda r: r["nsym"] + r["nsym"] // 4,
    "V2 master, Syms + Runs + re-decode rescue": lambda r: r["nsym"] + 2 * r["R"],
    "V3 #3940 as is: bitmaps + ranks.strips": lambda r: r["nsym"] // 4 + 12 * r["ns"],
    "V4 #3940 + re-decode rescue: Syms + bitmaps + strips": lambda r: r["nsym"] + r["nsym"] // 4 + 12 * r["ns"],
}


def cover(rows, dead, X):
    tail = cov = arena = 0
    for r in rows:
        t0, t1 = r["hot_true"], r["links"]
        d = dead(r)
        tail += max(0, t1 - t0)
        cov += overlap(X, X + d, t0, t1)
        arena += overlap(X, X + d, 16 * r["ns"], t0)
    return cov / tail, arena / tail, tail


def population_rows():
    rows = []
    for _blk, r in sorted(costs_rows().items()):
        ns, m, nsym, R, nodes = (int(r[k]) for k in ("strips", "m", "huff_syms", "mtf_runs", "init_nodes"))
        rows.append(dict(ns=ns, m=m, nsym=nsym, R=R, nodes=nodes, links=4 * m,
                         hot_true=16 * ns + 16 * (nodes + 1)))
    assert len(rows) == 233
    tot = {k: sum(r[k] for r in rows) for k in ("m", "ns", "nsym", "R")}
    assert tot == dict(m=26_567_581, ns=755_021, nsym=24_970_771, R=16_320_934), tot
    return rows


def part_c(caps):
    pop = population_rows()
    x1c = [r for r in caps if r["tag"].startswith("x1")]
    dev = [r for r in caps if r["tag"].startswith("dev")]
    tail_pop = sum(max(0, r["links"] - r["hot_true"]) for r in pop)
    print("C. true tail [16ns + 16(nodes+1), 4m) and coverage by variant (fraction of the true tail)")
    print(f"  x1 population (233 blocks): Links {sum(r['links'] for r in pop)/1e6:.1f} MB, true tail"
          f" {tail_pop/1e6:.1f} MB = {tail_pop/sum(r['links'] for r in pop):.4f} of Links;"
          f" Syms {sum(r['nsym'] for r in pop)/1e6:.1f} MB, Runs {2*sum(r['R'] for r in pop)/1e6:.1f} MB")
    print(f"  max ns on the 233 x1 blocks {max(r['ns'] for r in pop)}; X/12 = {X_STATED//12} strips;"
          f" max ns on the 8 distinct captures {max(r['ns'] for r in dev)}")
    res = {}
    for name, dead in VARIANTS.items():
        best = max(GRID, key=lambda X: cover(pop, dead, X)[0])
        Xs = X_STATED if name.startswith("V0") else best
        cp, ap, _ = cover(pop, dead, Xs)
        cx, _, _ = cover(x1c, dead, Xs)
        cd, _, _ = cover(dev, dead, Xs)
        bd = max(GRID, key=lambda X: cover(dev, dead, X)[0])
        cdb, _, _ = cover(dev, dead, bd)
        ok12 = all(12 * r["ns"] <= Xs + r["nsym"] for r in pop + caps)
        res[name] = dict(X=Xs, pop=cp, arena=ap, x1c=cx, dev=cd, dev_best=cdb, dev_X=bd)
        print(f"  {name:52s} X={Xs//KIB:4d}K  pop {cp:.4f} (+arena {ap:.4f})  x1 caps {cx:.4f}  dev {cd:.4f}"
              f" (dev-best X={bd//KIB}K {cdb:.4f})  strips below Runs on every block: {ok12}")
    print()
    return res, pop


# ---------------------------------------------------------------- D. prices
def part_d(res):
    J = json.loads((REPO / "research/cost-map/results/i9-stage-counters.json").read_text())

    def be(route):
        w = J["builds"]["default"][route]["roles"]["all"]["stages"]["wiring"]
        return w["wall_ms_med"] / 4 * w["be_bound_pct"] / 100

    excess = be("10t_direct") - be("10t_stream")
    print(f"D. prices: wiring backend excess direct - stream = {excess:.2f} ms x1 (v0.5.33 counters)")
    print("   ceiling = covered share x excess + arena share x excess (every covered byte at the tail's"
          " per-byte stall, the most generous reading)")
    print("   realistic = 0.5 (tail-RFO share of the excess) x covered share x excess x 0.7 (stall removed a"
          " covered line), the inventor's own factors, plus 0 arena (sequential, prefetched stores)")
    for name, r in res.items():
        ceil = (r["pop"] + r["arena"]) * excess
        real = 0.5 * r["pop"] * excess * 0.7
        print(f"  {name:52s} ceiling {ceil:5.2f}  realistic {real:5.2f}  (bar {BAR}; dev covered share"
              f" {r['dev']:.3f})")
    inv = 0.7552 * excess + 1.0
    print(f"  inventor (cov256 0.7552 of the inventor's tail, + arena 1.0): ceiling {inv:.2f}, realistic"
          f" {0.5*0.7552*excess*0.7+0.3:.2f}")


# ---------------------------------------------------------------- E. consequence of the stated body
def record_lens(L):
    """the records' lengths in L order (runs cut at CAP), as runs::front writes them"""
    edge = np.flatnonzero(np.diff(L.astype(np.int16)) != 0)
    starts = np.concatenate([[0], edge + 1])
    lens = np.diff(np.concatenate([starts, [len(L)]]))
    full = lens // CAP
    rest = lens % CAP
    # in order: each run gives `full` records of CAP, then one of `rest` if nonzero
    k = np.zeros(len(lens) + 1, dtype=np.int64)
    k[1:] = np.cumsum(full + (rest > 0))
    rec = np.empty(k[-1], dtype=np.int64)
    pos = k[:-1]
    for j in range(int(full.max()) if len(full) else 0):
        sel = full > j
        rec[pos[sel] + j] = CAP
    selr = rest > 0
    rec[pos[selr] + full[selr]] = rest[selr]
    return rec


def part_e():
    """What `runs::fill` -> `fill_avx2_trusted` would see after wiring under the stated layout, if the
    block were refused after wiring (capture bound, edited_length decline, chase_pages None, or the test
    arm witness::BYPASS). Each overwritten record is a 16-bit half of a u32 link (code << bits | succ):
    the low half is succ & 0xffff exactly; the high half's low byte is at least the epoch succ >> 16
    (OR with code bits only raises it), so the cursor sum below is a LOWER bound."""
    print("E. the stated body on a post-wiring refusal: the trusted fill's cursor over the overwritten records")
    print("   (lower bound; OOB once the cursor passes n: `tt` reserves n + 8 u32)")
    for b in blocks():
        B = load(b)
        L = np.asarray(B.L)
        n, m = B.n, int(np.asarray(B.thin).sum())
        thin = np.asarray(B.thin)
        drank = np.cumsum(thin) - 1
        S = np.asarray(B.S).astype(np.int64)
        d = drank[S]
        succ = np.empty(m, dtype=np.int64)
        succ[d] = np.roll(d, -1)                         # links[d(S[i])] -> d(S[i+1]) (tour order)
        lens = record_lens(L)
        assert int(lens.sum()) == n
        nsym = len(B.syms) - 1
        r0 = -(-(X_STATED + nsym) // 64) * 64            # Runs 64-B aligned after the Syms
        off = r0 + 2 * np.arange(len(lens), dtype=np.int64)
        hit = off + 2 <= 4 * m
        word = succ[np.minimum(off // 4, m - 1)]
        low = (off % 4) == 0
        clob = np.where(low, word & 0xFF, (word >> 16) & 0xFF)   # low byte = the record's `len` field
        bad = int((hit & ((clob == 0) | (clob > CAP))).sum())
        q_lb = int(np.where(hit, clob, lens).sum())
        print(f"  {b[0]}-b{b[1]:<4d} records {len(lens):6d}, overwritten {int(hit.sum()):6d}; of those with len"
              f" outside 1..127 (lower bound) {bad:6d}; cursor sum >= {q_lb:9d} against n = {n}"
              f" -> {'OUT OF BOUNDS by >= %d u32 (%.1f MB)' % (q_lb - n, 4 * (q_lb - n) / 1e6) if q_lb > n else 'in bounds'}")
    print()


def main():
    part_a()
    caps = capture_rows()
    res, _pop = part_c(caps)
    part_d(res)
    print()
    part_e()


if __name__ == "__main__":
    main()
