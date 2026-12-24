"""Adversarial check of fmt-injective-cert (feed-w-format candidate 2): replace master's O(records)
`records_injective(recs)` in `try_program` (open.rs:3602, pin 10ffe9de12b6) by the guard
`runs.is_injective() || records_injective(recs)`.

Usage (from the repository root):
    python3 research/explorations/paid-inversion-climb/synth/C/scripts/fmt_injcert_check.py

Independent of the inventor's fmt_bound.py: its own front port, reference MTF decoder, callgrind
parser and pricing. Build-free: Python 3 + numpy on the shared captures, the three shared callgrind
outputs (/home/user/scratch/pic/calib/cg-b{1,51,379}.out) and, read-only, the shipped binary those
were taken from (objdump of the inlined loop; nothing is compiled). Callgrind is a per-unit work
ratio only, never a time. Prints everything; writes nothing.

Sections
  A  exactness: (A1) exhaustive raw MTF/RLE2 symbol streams; (A2) exhaustive token streams around the
     127 cap; (A3) random streams up to nInUse 256 (symbol 256); (A4) negative control with a
     non-injective seq_to_unseq; (A5) the 16 captured symbol streams decoded through the front port
     (non-vacuous, unlike records(L)).
  B  binary evidence: the try_program-inlined loop's callgrind lines (open.rs:446-452 plus the zip
     loop control, iter/adapters/zip.rs:300,304), iterations, Ir a record, the fast first pass taken,
     and the loop's instructions from objdump.
  C  pricing: removed Ir x1 and time at the loop's issue floor and at IPC 3, held-out proxy, added
     cost, wall.
"""
import collections
import itertools
import os
import random
import re
import shutil
import subprocess
import sys
import time

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "..", "..", "captures"))
from load import blocks, load  # noqa: E402

CAP = 127                         # runs.rs:30
MAX_RUN_WEIGHT = 2 * 1024 * 1024  # runs.rs:33
CG = "/home/user/scratch/pic/calib/cg-b{}.out"
BIN = "/home/user/scratch/pic/arms/base/target-default/release/examples/pic_call"
LOOP = (0x741B0, 0x7420D)         # the try_program copy (follows open.rs:3599 and contiguous.rs:154)

# x1 counts (map/stops-b.md:1127; map/literature.md:90) and prices (vocab/prices.md, map/prices.md:25)
X1_RECORDS = 16_320_934
X1_N = 209_697_662
GHZ = 4.881
WALL_SINGLE = 0.38534
IR_3925 = 22.1e6                  # PR #3925 body: try_program self 38.2M -> 16.0M Ir, wikidata.bz2


# ---------------------------------------------------------------- shipped predicates, ported 1:1
def records_injective(recs):
    """open.rs:446-452: no two adjacent records share a byte unless the first has width 127."""
    for a, b in zip(recs, recs[1:]):
        if ((a ^ b) < 0x100) and ((a & 0xFF) != 127):
            return False
    return True


def seq_is_injective(s2u, eob):
    """runs.rs:947-962."""
    in_use = max(eob - 1, 0)
    if in_use > 256:
        return False
    seen = set()
    for byte in s2u[:in_use]:
        if byte in seen:
            return False
        seen.add(byte)
    return True


def front_scalar(syms, s2u, max_len=1 << 30):
    """front_scalar_compact_with_syms (runs.rs:998-1097): index list initialised to 0..255,
    nn = (s - 1).min(255), c = seq_to_unseq[v], zero runs merged into the open record, records
    closed CAP-first. Returns (records, n) or None on the shipped errors."""
    lst = list(range(256))
    run, weight, n = 0, 1, 0
    oc, ow = 0, 0
    recs = []
    for s in syms:
        if s <= 1:
            if weight >= MAX_RUN_WEIGHT:
                return None
            run += (s + 1) * weight
            weight <<= 1
            continue
        if run:
            if n + run > max_len:
                return None
            oc, ow = s2u[lst[0]], ow + run
            n += run
            run, weight = 0, 1
        if n >= max_len:
            return None
        nn = min(s - 1, 255)
        v = lst[nn]
        del lst[nn]
        lst.insert(0, v)
        c = s2u[v]
        while ow > 0:
            w = min(ow, CAP)
            recs.append((oc << 8) | w)
            ow -= w
        oc, ow = c, 1
        n += 1
    if run:
        if n + run > max_len:
            return None
        oc, ow = s2u[lst[0]], ow + run
        n += run
    while ow > 0:
        w = min(ow, CAP)
        recs.append((oc << 8) | w)
        ow -= w
    return recs, n


def ref_decode(syms, s2u, k):
    """Independent reference (libbzip2 semantics on a byte list of size nInUse), byte level."""
    yy = list(s2u[:k])
    out = bytearray()
    i, m = 0, len(syms)
    while i < m:
        if syms[i] <= 1:
            es, w = 0, 1
            while i < m and syms[i] <= 1:
                es += (syms[i] + 1) * w
                w <<= 1
                i += 1
            out += bytes([yy[0]]) * es
            continue
        j = syms[i] - 1
        c = yy.pop(j)
        yy.insert(0, c)
        out.append(c)
        i += 1
    return bytes(out)


def ref_runs(syms, s2u, k):
    """The same reference, returning the maximal runs [(byte, length)] of its output and n."""
    yy = list(s2u[:k])
    runs = []
    n = 0
    i, m = 0, len(syms)
    while i < m:
        if syms[i] <= 1:
            es, w = 0, 1
            while i < m and syms[i] <= 1:
                es += (syms[i] + 1) * w
                w <<= 1
                i += 1
            c = yy[0]
            if runs and runs[-1][0] == c:
                runs[-1][1] += es
            else:
                runs.append([c, es])
            n += es
            continue
        j = syms[i] - 1
        c = yy.pop(j)
        yy.insert(0, c)
        if runs and runs[-1][0] == c:
            runs[-1][1] += 1
        else:
            runs.append([c, 1])
        n += 1
        i += 1
    return runs, n


def cap_split(runs):
    out = []
    for c, r in runs:
        while r > 0:
            w = min(r, CAP)
            out.append((c << 8) | w)
            r -= w
    return out


def cap_runs(L):
    """Maximal runs of L cut at 127, CAP-first: the records the front must equal (numpy run scan)."""
    a = np.frombuffer(bytes(L), dtype=np.uint8)
    if a.size == 0:
        return []
    cut = np.flatnonzero(a[1:] != a[:-1]) + 1
    starts = np.concatenate(([0], cut))
    lens = np.diff(np.concatenate((starts, [a.size])))
    return cap_split(zip(a[starts].tolist(), lens.tolist()))


def bitmap_s2u(used):
    """block.rs:585-597: strictly increasing from the bitmap, zero-filled past nInUse."""
    used = sorted(set(used))
    return used + [0] * (256 - len(used))


def encode_run(L):
    """Bijective base 2 (RUNA = 0 adds 1 x weight, RUNB = 1 adds 2 x weight)."""
    out = []
    while L > 0:
        if L & 1:
            out.append(0)
            L = (L - 1) >> 1
        else:
            out.append(1)
            L = (L - 2) >> 1
    return out


# ---------------------------------------------------------------- A: exactness
def check_stream(syms, s2u, k, stats):
    got = front_scalar(syms, s2u)
    if got is None:
        stats["error"] += 1
        return
    recs, n = got
    runs, rn = ref_runs(syms, s2u, k)
    assert n == rn, (syms, n, rn)
    if rn <= 4096:  # validate the run-level reference against the byte-level one
        assert cap_split(runs) == cap_runs(ref_decode(syms, s2u, k))
        stats["bytechecked"] += 1
    cert = seq_is_injective(s2u, k + 1)
    full = records_injective(recs)
    stats["cases"] += 1
    stats["sym256"] += 256 in syms
    stats["cert"] += cert
    stats["capsplit"] += any((r & 0xFF) == 127 for r in recs)
    stats["notmaximal"] += recs != cap_split(runs)
    if cert and not full:
        stats["counterexample"] += 1
        stats.setdefault("first", (k, list(syms)))


def section_a():
    print("== A. exactness: is_injective() => records_injective(recs) for every stream the front completes")
    t0 = time.time()
    used_sets = {1: [0], 2: [0, 7], 3: [0, 7, 200], 4: [0, 7, 200, 255]}
    lens = {1: 14, 2: 11, 3: 9, 4: 8}
    tot = collections.Counter()
    for k in (1, 2, 3, 4):
        s2u = bitmap_s2u(used_sets[k])  # s2u[k:] = 0 = s2u[0]: duplicates past nInUse on purpose
        alpha = [0, 1] + list(range(2, k + 1))
        st = collections.Counter()
        for ln in range(1, lens[k] + 1):
            for seq in itertools.product(alpha, repeat=ln):
                check_stream(seq, s2u, k, st)
        print(f"A1 raw streams nInUse {k}: lengths <= {lens[k]}, {st['cases']:,} streams, cap-split in "
              f"{st['capsplit']:,}, certificate true {st['cert']:,}, front != capped maximal runs {st['notmaximal']}, "
              f"byte-checked {st['bytechecked']:,}, front errors {st['error']}, counterexamples "
              f"{st['counterexample']}")
        tot.update(st)
    # A2: token streams around the cap (literal symbols and zero runs of chosen lengths)
    RUNS = (1, 2, 3, 126, 127, 128, 129, 253, 254, 255, 256, 381, 508)
    for k in (2, 3, 4):
        s2u = bitmap_s2u(used_sets[k])
        toks = [("L", s) for s in range(2, k + 1)] + [("R", r) for r in RUNS]
        st = collections.Counter()
        for ln in range(1, 5):
            for tseq in itertools.product(toks, repeat=ln):
                syms = []
                for kind, v in tseq:
                    syms += [v] if kind == "L" else encode_run(v)
                check_stream(syms, s2u, k, st)
        print(f"A2 token streams nInUse {k}: <= 4 tokens over runs {RUNS}: {st['cases']:,} streams, "
              f"cap-split in {st['capsplit']:,}, front != capped maximal runs {st['notmaximal']}, "
              f"front errors (RunTooLong) {st['error']}, counterexamples {st['counterexample']}")
        tot.update(st)
    # A3: random streams, nInUse up to 256 (symbol 256 = MTF index 255 when nInUse = 256)
    rng = random.Random(20261224)
    st = collections.Counter()
    for t in range(400):
        k = rng.choice((1, 2, 5, 16, 33, 64, 128, 200, 255, 256))
        used = rng.sample(range(256), k)
        s2u = bitmap_s2u(used)
        syms = []
        prev_run = False
        for _ in range(rng.randint(1, 3000) if k >= 2 else 1):
            # a zero run is never followed by another (adjacent digit groups are one run)
            if (not prev_run and rng.random() < 0.4) or k < 2:
                syms += encode_run(rng.choice((rng.randint(1, 8), rng.randint(100, 400),
                                               rng.randint(1, 5000), 127, 254, 381)))
                prev_run = True
            else:
                s = 2 + min(int(rng.expovariate(0.15)), k - 2) if rng.random() < 0.8 else rng.randint(2, k)
                syms.append(s)
                prev_run = False
        check_stream(syms, s2u, k, st)
    print(f"A3 random streams: {st['cases']:,} streams (nInUse 1..256, runs to 5,000), front errors "
          f"{st['error']}, cap-split in {st['capsplit']:,}, symbol 256 used in "
          f"{st['sym256']}, front != capped maximal runs {st['notmaximal']}, counterexamples "
          f"{st['counterexample']}")
    tot.update(st)
    # A4: negative control: a non-injective seq_to_unseq (not producible by the bitmap parse)
    st = collections.Counter()
    bad = 0
    s2u = [5, 5, 9] + [0] * 253
    for ln in range(1, 8):
        for seq in itertools.product([0, 1, 2, 3], repeat=ln):
            got = front_scalar(seq, s2u)
            recs, n = got
            if not records_injective(recs):
                bad += 1
            st["cases"] += 1
    print(f"A4 negative control s2u=[5,5,9]: certificate {seq_is_injective(s2u, 4)}; {st['cases']:,} streams, "
          f"records_injective false in {bad:,} (so the fallback branch is live and the check is not vacuous)")
    assert bad > 0 and not seq_is_injective(s2u, 4)
    # A5: the 16 captured symbol streams through the front port
    agree = 0
    lines = []
    for key in blocks():
        B = load(key)
        L = bytes(B.L)
        used = sorted(set(L))
        k = len(used)
        s2u = bitmap_s2u(used)
        syms = [int(x) for x in B.syms]
        eob = k + 1
        if syms and syms[-1] == eob:
            syms = syms[:-1]
        assert all(s <= k for s in syms), "symbol at or past EOB inside the block"
        got = front_scalar(syms, s2u)
        recs, n = got
        ok = (n == len(L)) and recs == cap_runs(L)
        inj = records_injective(recs)
        cert = seq_is_injective(s2u, eob)
        agree += ok and inj and cert
        lines.append(f"{key[0]}-b{key[1]}: nInUse {k}, syms {len(syms):,}, n {n:,}, records {len(recs):,}, "
                     f"L reproduced {ok}, certificate {cert}, records_injective {inj}")
    for s in lines:
        print("A5 " + s)
    print(f"A5 captures: {agree}/16 reproduce L from their own symbols with the bitmap's seq_to_unseq, "
          f"and the front's records are injective")
    print(f"A total: {tot['cases']:,} streams, counterexamples {tot['counterexample']} "
          f"({time.time() - t0:.1f} s)")
    assert tot["counterexample"] == 0 and tot["notmaximal"] == 0 and agree == 16
    return tot


# ---------------------------------------------------------------- B: binary evidence
def parse_cg(path):
    names = {"fl": {}, "fn": {}}
    selfc = collections.defaultdict(lambda: [0] * 5)
    fn = cur = fnfile = None
    last = 0
    skip = False

    def nm(kind, tok):
        m = re.match(r"\((\d+)\)(?: (.*))?", tok)
        if not m:
            return tok
        if m.group(2) is not None:
            names[kind][m.group(1)] = m.group(2)
        return names[kind].get(m.group(1), "?")

    for raw in open(path, encoding="utf-8", errors="replace"):
        line = raw.rstrip("\n")
        if not line or line[0] == "#":
            continue
        if line.startswith(("fl=", "fi=", "fe=")):
            f = nm("fl", line[3:])
            if line.startswith("fl="):
                fnfile = f
            cur = f
        elif line.startswith("fn="):
            fn = nm("fn", line[3:])
            cur = fnfile
        elif line.startswith(("cfl=", "cfi=")):
            nm("fl", line[4:])
        elif line.startswith("cfn="):
            nm("fn", line[4:])
        elif line.startswith(("cob=", "ob=")):
            pass
        elif line.startswith("calls="):
            skip = True
        elif line[0].isdigit() or line[0] in "+-*":
            parts = line.split()
            p = parts[0]
            ln = last if p == "*" else (last + int(p) if p[0] in "+-" else int(p))
            last = ln
            if skip:
                skip = False
                continue
            v = [int(x) for x in parts[1:]] + [0] * 5
            c = selfc[(fn, cur, ln)]
            for i in range(5):
                c[i] += v[i]
    return selfc


def section_b():
    print("\n== B. binary evidence (shipped base arm, pin 10ffe9de12b6)")
    recs_tot = ir_tot = it_tot = 0
    for b in (1, 51, 379):
        s = parse_cg(CG.format(b))
        loop = [0] * 5
        zip_bc = 0
        slot8 = 0
        for (fn, f, ln), c in s.items():
            if fn and fn.endswith("construct_first_slot8"):
                slot8 += c[0]
            if not (fn and "epoch::{closure#0}" in fn and f):
                continue
            if f.endswith("src/open.rs") and 446 <= ln <= 452:
                for i in range(5):
                    loop[i] += c[i]
            elif f.endswith("iter/adapters/zip.rs") and ln in (300, 304):
                for i in range(5):
                    loop[i] += c[i]
                if ln == 300:
                    zip_bc += c[1]
        line_only = sum(c[0] for (fn, f, ln), c in s.items()
                        if f and f.endswith("src/open.rs") and 446 <= ln <= 452)
        recs = len(cap_runs(bytes(load(("x1", b)).L)))
        recs_tot += recs
        ir_tot += loop[0]
        it_tot += zip_bc
        print(f"B1 b{b}: records {recs:,}; loop Ir {loop[0]:,} (open.rs:446-452 alone {line_only:,}), "
              f"Bcm {loop[2]}; zip.rs:300 branches {zip_bc:,} = records/{recs / max(zip_bc, 1):.2f}; "
              f"Ir a record {loop[0] / recs:.4f}; construct_first_slot8 self Ir {slot8:,} (fast pass taken: "
              f"inj was true in the binary)")
    print(f"B1 3 blocks: Ir a record {ir_tot / recs_tot:.4f} (inventor 1.125 counted open.rs lines only)")
    objd = shutil.which("objdump")
    n_ins = None
    if objd and os.path.exists(BIN):
        out = subprocess.run([objd, "-d", "--no-show-raw-insn", "-M", "intel",
                              f"--start-address={LOOP[0]:#x}", f"--stop-address={LOOP[1]:#x}", BIN],
                             capture_output=True, text=True).stdout
        ins = [l.split("\t", 1)[1].strip() for l in out.splitlines()
               if re.match(r"^\s+[0-9a-f]+:\t", l)]
        n_ins = len(ins)
        ops = collections.Counter(i.split()[0] for i in ins)
        print(f"B3 objdump {LOOP[0]:#x}-{LOOP[1]:#x}: {n_ins} instructions a 16-record iteration: {dict(ops)}")
    else:
        print("B3 objdump or binary unavailable: skipped")
    return ir_tot / recs_tot, n_ins


# ---------------------------------------------------------------- C: pricing
def section_c(ir_rec, n_ins):
    print("\n== C. pricing (x1 ms; counts x prices; no wall time exists for this body)")
    ir_x1 = ir_rec * X1_RECORDS
    # Skylake-class i9-10900K: 4 fused uops a cycle; the 21-instruction iteration is 20 fused uops
    # (cmp+jne fuse); 14 vector ALU uops on p0/p1/p5 need 4.67 cycles; so 5.0 cycles a 16 records.
    cyc_iter = max(20 / 4, 14 / 3) if n_ins in (None, 21) else max((n_ins - 1) / 4, 14 / 3)
    floor = X1_RECORDS / 16 * cyc_iter / GHZ / 1e6
    ipc3 = ir_x1 / 3 / GHZ / 1e6
    ipc3_3925 = IR_3925 / 3 / GHZ / 1e6
    floor_3925 = IR_3925 / (21 / cyc_iter) / GHZ / 1e6
    print(f"C1 removed Ir x1: {ir_rec:.4f} x {X1_RECORDS:,} = {ir_x1 / 1e6:.2f}M (inventor 18.36M; "
          f"PR #3925 measured -22.1M on wikidata.bz2)")
    print(f"C1 time removed: issue floor {cyc_iter:.2f} cycles / 16 records = {floor:.3f} ms "
          f"({floor_3925:.3f} on #3925's Ir); IPC 3 = {ipc3:.3f} ms ({ipc3_3925:.3f} on #3925's Ir)")
    added = 233 * 2 / 4 / GHZ / 1e6
    print(f"C2 added: is_injective() is already set by the front (runs.rs:977, :1359), so 1 load + 1 "
          f"always-taken branch a block: {added * 1e3:.4f} us x1; <= 1 mispredict a block "
          f"{233 * 3.65 / 1e3:.2f} us (inventor charged 0.12 ms)")
    print(f"C3 ceiling (IPC 3, #3925 Ir) {ipc3_3925:.2f}; realistic (issue floor, my Ir) {floor:.2f}; "
          f"bar 10.58: {ipc3_3925 / 10.58:.1%} of the bar")
    dev = [len(cap_runs(bytes(load(kk).L))) / load(kk).n for kk in blocks() if kk[0] == "dev"]
    x1c = [len(cap_runs(bytes(load(kk).L))) / load(kk).n for kk in blocks() if kk[0] == "x1"]
    r_dev = sum(dev) / len(dev)
    r_x1c = sum(x1c) / len(x1c)
    r_pop = X1_RECORDS / X1_N
    scale = r_dev / r_pop
    print(f"C4 records/n: x1 population {r_pop:.4f}, x1 captures {r_x1c:.4f}, distinct-dev (held-out-regime proxy) "
          f"{r_dev:.4f}; per-n scale vs population {scale:.2f} (inventor used {r_dev / r_x1c:.2f} vs captures)")
    print(f"C4 held-out-proxy saving at x1 n: floor {floor * scale:.2f}, IPC 3 {ipc3_3925 * scale:.2f} ms")
    print(f"C5 wall (single stage x {WALL_SINGLE}): {floor * WALL_SINGLE:.2f}-{ipc3_3925 * WALL_SINGLE:.2f} "
          f"ms of 135.9 ({floor * WALL_SINGLE / 135.9:.2%}-{ipc3_3925 * WALL_SINGLE / 135.9:.2%})")
    print("C6 on #3940 head 3e28f5db: try_program_ranks (open.rs:3700) runs no records check: 0; the "
          "unguarded try_program (:3681) is only its fallback. On the composed acceptance stack "
          "(#3940 + #3925 M1-M3 + #3628) the guard is #3925's M2 (9fb819ee:src/open.rs:3673): 0.")


def main():
    section_a()
    ir_rec, n_ins = section_b()
    section_c(ir_rec, n_ins)


if __name__ == "__main__":
    main()
