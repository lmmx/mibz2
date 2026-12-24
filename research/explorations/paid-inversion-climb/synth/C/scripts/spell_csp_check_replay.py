#!/usr/bin/env python3
"""spell_csp_check_replay.py: independent checker's byte-level replay of CSP (INV1/spelling.md S1, class-split page
spelling), written from the inventor's text, not from spell_csp_replay.py.

Build-free (Python 3 + numpy). It differs from the inventor's replay where the text's mechanism differs from an
idealised one:
  * pass 2 finds LONG codes from the SIGN of the ClassTape page (a 256-entry mask over the page's physical u16 slots,
    whose tail past `count` holds stale values from earlier tapes), not from a list built in pass 1;
  * a LONG start is recovered as cp[j >> 2] + sum(adv[tape[t]]) over the group's earlier codes, read back from the
    tape and the adv table;
  * the guard is the text's conservative one, p <= limit - 16 - 4 * max_adv at every group start; a failed guard
    runs pass 2 for what pass 1 placed and sends the REST OF THE BLOCK to the shipped (exact) path;
  * pass 2 runs at every 4-page batch end and before every fold; folds happen where the shipped emit folds
    (after a page once d - at >= TILE) and must find their bytes final.
Two implementation variants are replayed: `full` (mask ANDed with the processed-code prefix of each page) and
`naive` (mask over the whole physical page, i.e. no truncation at `count` or at a failed guard). Exactness and
memory safety (no byte outside [0, limit) written) are asserted for `full`; `naive` is expected to fail.

Domains:
  1. the 16 captures (words in tour order, 96 retained-rank segments, 256-code pages, TILE 32 KiB, batch 4);
  2. bounded exhaustive: H head literals + K probe codes (lengths from a 18-value set, K <= 3; K = 4 on 7 values)
     + a tail that puts the guard boundary before, inside and after the probe, with small pages/tiles so page,
     batch and fold boundaries fall at every probe position;
  3. random adversarial programs (zero-length runs, LONG up to 5,000 B, partial pages, 1-6 segments, tight limit).

    python3 spell_csp_check_replay.py [--json OUT] [--quick]
"""
import itertools
import json
import random
import sys
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve()
INV = HERE.parents[3]
sys.path.insert(0, str(INV / "captures"))
from load import blocks, load  # noqa: E402

INLINE = 16
FILL = 0xEE


class Fail(Exception):
    pass


class Dict:
    """ClassDict built at capture from the (edited) dictionary: class by TRUE length."""

    def __init__(self, words):
        self.words = words
        inl = [c for c, w in enumerate(words) if len(w) <= INLINE]
        lng = [c for c, w in enumerate(words) if len(w) > INLINE]
        self.ok = (max((len(w) for w in words), default=0) <= 65535 and len(inl) <= 16383 and len(lng) <= 16383)
        self.pi = {}
        self.slot, self.adv, self.src = {}, {}, {}
        longbuf = bytearray()
        for k, c in enumerate(inl):
            i = k
            self.pi[c] = 2 * i
            w = words[c]
            self.slot[i] = bytes(w) + bytes([(FILL + 37 * c) & 0xFF]) * (INLINE - len(w))  # per-code garbage
            self.adv[i] = len(w)
        for k, c in enumerate(lng):
            i = -1 - k
            self.pi[c] = 2 * i
            w = words[c]
            self.src[i] = len(longbuf)
            longbuf += w
            self.slot[i] = bytes(w[:INLINE])          # the LONG head
            self.adv[i] = len(w)
        self.long = bytes(longbuf)
        self.max_adv = max(self.adv.values(), default=0)


class Out:
    def __init__(self, limit, truth):
        self.b = bytearray([0xCC]) * limit
        self.limit = limit
        self.truth = truth
        self.writes = 0

    def w(self, at, data):
        if at < 0 or at + len(data) > self.limit:
            raise Fail(f"write [{at}, {at + len(data)}) outside [0, {self.limit})")
        self.b[at:at + len(data)] = data
        self.writes += 1

    def fold(self, a, d):
        if bytes(self.b[a:d]) != self.truth[a:d]:
            raise Fail(f"fold [{a}, {d}) not final")


def pieces(L):
    """pass-2 pieces (offset, size) of a LONG of length L > 16 with its head already stored."""
    if L <= 64:
        return [(min(16, L - 16), 16), (min(32, L - 16), 16), (L - 16, 16)]
    out, i = [], 0
    while i + 64 <= L:
        out.append((i, 64))
        i += 64
    out.append((L - 64, 64))
    return out


def emit(pages, D, limit, truth, PAGE, BATCH, TILE, variant, rng, st):
    """pages: list of lists of dictionary codes (emit order). Returns nothing; raises Fail on any error."""
    o = Out(limit, truth)
    G = limit - 16 - 4 * D.max_adv
    d, at = 0, 0
    exact = not D.ok
    batch = []                                    # (phys_tape, cp, processed)

    def exact_page(codes, start):
        nonlocal d
        for c in codes[start:]:
            w = D.words[c]
            if w:
                o.w(d, bytes(w))
            d += len(w)
            st["exact_codes"] += 1
            st["exact_bytes"] += len(w)

    def pass2():
        for tape, cp, processed in batch:
            if variant == "full":
                js = [t for t in range(processed) if tape[t] < 0]
            else:                                  # naive: whole physical page, no truncation
                js = [t for t in range(len(tape)) if tape[t] < 0]
            for t in js:
                g = t >> 2
                if g >= len(cp):
                    raise Fail("mask bit with no checkpoint (stale tape or guard tail)")
                if any((tape[u] >> 1) not in D.adv for u in range(4 * g, t + 1)):
                    raise Fail("stale tape value outside the dictionary")
                p = cp[g] + sum(D.adv[tape[u] >> 1] for u in range(4 * g, t))
                i = tape[t] >> 1
                L, s = D.adv[i], D.src[i]
                for off, k in pieces(L):
                    if off < 0 or off + k > L:
                        raise Fail("piece outside its span")
                    o.w(p + off, D.long[s + off:s + off + k])
                    st["fill_pieces"] += 1
                st["long"] += 1
                st["long_b"] += L > 64
                st["steps64"] += (L // 64) if L > 64 else 0
        batch.clear()
        st["batches"] += 1

    for codes in pages:
        n = len(codes)
        st["pages"] += 1
        st["partial_pages"] += n < PAGE
        if exact:
            exact_page(codes, 0)
            if d - at >= TILE:
                o.fold(at, d)
                at = d
            continue
        tape = [D.pi[c] for c in codes]
        # stale physical tail of the page slot: earlier tapes' values, LONG and inline mixed
        stale = [rng.choice((-2, -4, -6, 0, 2, 4, 7)) for _ in range(PAGE - n)]
        phys = tape + stale
        cp = []
        r = 0
        failed = False
        while r < n:
            if d > G:
                failed = True
                break
            cp.append(d)
            st["ckpt"] += 1
            for t in range(r, min(r + 4, n)):
                i = tape[t] >> 1
                o.w(d, D.slot[i])                  # 16 B slot store (guard keeps it inside the slice)
                d += D.adv[i]
                st["slot_stores"] += 1
            r += 4
        processed = min(r, n)
        batch.append((phys, cp, processed))
        if failed:
            pass2()
            exact = True
            st["guard_fail"] += 1
            st["guard_fail_at"] = d
            exact_page(codes, r)
            if d - at >= TILE:
                o.fold(at, d)
                at = d
            continue
        if len(batch) == BATCH or d - at >= TILE:
            pass2()
        if d - at >= TILE:
            o.fold(at, d)
            at = d
    if batch:
        pass2()
    if d != limit:
        raise Fail(f"spelled {d} != {limit}")
    o.fold(at, d)
    if bytes(o.b) != truth:
        raise Fail("output differs")


def new_stats():
    return dict(pages=0, partial_pages=0, ckpt=0, slot_stores=0, long=0, long_b=0, steps64=0, fill_pieces=0,
                batches=0, exact_codes=0, exact_bytes=0, guard_fail=0, guard_fail_at=-1)


def run(pages, words, PAGE, BATCH, TILE, variant, seed):
    D = Dict(words)
    truth = b"".join(bytes(words[c]) for pg in pages for c in pg)
    st = new_stats()
    emit(pages, D, len(truth), truth, PAGE, BATCH, TILE, variant, random.Random(seed), st)
    return st, D


# ---- 1. captures -------------------------------------------------------------------------------------------------
def capture_program(B):
    wl = np.asarray(B.wlen, dtype=np.int64)
    m = len(wl)
    thin = np.asarray(B.thin)
    rank = np.cumsum(thin) - 1
    dd = rank[np.asarray(B.S)]
    root = int(dd[0])
    anchors = {(root + (k * m) // 96) % m for k in range(96)}   # out_tail_tour.rs:979 (at[i] = root + i*m/N)
    cut = np.flatnonzero(np.isin(dd, np.fromiter(anchors, dtype=np.int64)))
    if cut[0] != 0:
        cut = np.concatenate([[0], cut])
    ends = np.concatenate([cut[1:], [m]])
    text = np.asarray(B.text)
    off = np.asarray(B.off, dtype=np.int64)
    truth = bytes(np.roll(text, -int(off[0])))
    seq, q = [], 0
    for i in range(m):
        seq.append(truth[q:q + int(wl[i])])
        q += int(wl[i])
    vocab = sorted(set(seq))
    code = {w: c for c, w in enumerate(vocab)}
    codes = [code[w] for w in seq]
    pages = []
    for s, e in zip(cut.tolist(), ends.tolist()):
        for p in range(s, e, 256):
            pages.append(codes[p:min(p + 256, e)])
    return pages, vocab


def run_captures():
    out = []
    for b in blocks():
        B = load(b)
        pages, vocab = capture_program(B)
        row = dict(tag=B.meta["tag"], idx=B.meta["idx"])
        for variant in ("full", "naive"):
            try:
                st, D = run(pages, vocab, 256, 4, 32 << 10, variant, B.meta["idx"])
                row[variant] = "exact"
                if variant == "full":
                    row.update(st)
                    row["max_adv"] = D.max_adv
                    row["n"] = sum(len(vocab[c]) for pg in pages for c in pg)
                    row["m"] = sum(len(pg) for pg in pages)
            except Fail as e:
                row[variant] = f"FAIL: {e}"
        out.append(row)
        print(json.dumps({k: row[k] for k in ("tag", "idx", "full", "naive", "max_adv", "exact_bytes",
                                              "guard_fail_at", "n")}), flush=True)
    return out


# ---- 2. bounded exhaustive ---------------------------------------------------------------------------------------
LSET = [0, 1, 2, 15, 16, 17, 31, 32, 33, 48, 49, 63, 64, 65, 127, 128, 129, 300]
LSET4 = [0, 1, 16, 17, 64, 65, 300]


def exhaustive(quick=False):
    rng = random.Random(5)
    cases = fails = naive_fails = 0
    first_fail = None
    seqs = [s for K in range(1, 4) for s in itertools.product(LSET, repeat=K)]
    if not quick:
        seqs += list(itertools.product(LSET4, repeat=4))
    configs = [(8, 1, 40), (8, 4, 40), (8, 2, 1000), (5, 3, 23)]
    for lens in seqs:
        # dictionary: literal 'a' (code 0), a 16-byte filler word (code 1), then the probe words
        probe = [bytes(rng.getrandbits(8) for _ in range(L)) for L in lens]
        words = [b"a", bytes(range(0x30, 0x40))] + probe
        D = Dict(words)
        M = D.max_adv
        guard_room = 16 + 4 * M
        for H in (0, 3, 6):
            # tails that put the guard boundary before, inside and just after the probe
            for extra in (0, 1, 15, 16, 17, guard_room - 1, guard_room, guard_room + 1, guard_room + 37):
                q, r = divmod(extra, 16)
                tail = [1] * q + [0] * r
                seq = [0] * H + [2 + k for k in range(len(lens))] + tail
                for PAGE, BATCH, TILE in configs:
                    pages = [seq[i:i + PAGE] for i in range(0, len(seq), PAGE)]
                    truth = b"".join(bytes(words[c]) for c in seq)
                    if not truth:
                        continue
                    for variant in ("full", "naive"):
                        st = new_stats()
                        try:
                            emit(pages, D, len(truth), truth, PAGE, BATCH, TILE, variant, rng, st)
                            ok = True
                        except Fail as e:
                            ok = False
                            if variant == "full" and first_fail is None:
                                first_fail = dict(lens=lens, H=H, extra=extra, cfg=(PAGE, BATCH, TILE), err=str(e))
                        if variant == "full":
                            cases += 1
                            fails += not ok
                        else:
                            naive_fails += not ok
    return dict(cases=cases, fails=fails, naive_fails=naive_fails, first_fail=first_fail)


# ---- 3. random adversarial ---------------------------------------------------------------------------------------
def random_programs(trials):
    rng = random.Random(23)
    fails = naive_fails = guard_fails = 0
    first_fail = None
    for t in range(trials):
        nd = rng.randint(1, 40)
        words = []
        for _ in range(nd):
            k = rng.random()
            if k < 0.15:
                L = 0
            elif k < 0.55:
                L = rng.randint(1, 16)
            elif k < 0.95:
                L = rng.randint(17, 300)
            else:
                L = rng.randint(301, 5000)
            words.append(bytes(rng.getrandbits(8) for _ in range(L)))
        PAGE = rng.choice([4, 8, 256])
        BATCH = rng.choice([1, 2, 3, 4])
        TILE = rng.choice([16, 64, 1000, 32 << 10])
        segs = []
        for _ in range(rng.randint(1, 6)):
            segs.append([rng.randrange(nd) for _ in range(rng.randint(1, 300))])
        pages = [s[i:i + PAGE] for s in segs for i in range(0, len(s), PAGE)]
        truth = b"".join(bytes(words[c]) for pg in pages for c in pg)
        if not truth:
            continue
        D = Dict(words)
        for variant in ("full", "naive"):
            st = new_stats()
            try:
                emit(pages, D, len(truth), truth, PAGE, BATCH, TILE, variant, rng, st)
                ok = True
            except Fail as e:
                ok = False
                if variant == "full" and first_fail is None:
                    first_fail = dict(trial=t, err=str(e))
            if variant == "full":
                fails += not ok
                guard_fails += st["guard_fail"]
            else:
                naive_fails += not ok
    return dict(trials=trials, fails=fails, naive_fails=naive_fails, guard_failures_exercised=guard_fails,
                first_fail=first_fail)


def main():
    quick = "--quick" in sys.argv
    caps = run_captures()
    cap_ok = all(r["full"] == "exact" for r in caps)
    print(f"captures: {len(caps)} blocks, full variant exact: {cap_ok}; naive variant exact on "
          f"{sum(r['naive'] == 'exact' for r in caps)}")
    ex = exhaustive(quick)
    print(f"bounded exhaustive: {ex['cases']} cases, {ex['fails']} failures (full); naive failures {ex['naive_fails']}")
    rp = random_programs(2000 if quick else 20000)
    print(f"random adversarial: {rp['trials']} programs, {rp['fails']} failures (full), naive failures "
          f"{rp['naive_fails']}, guard failures exercised {rp['guard_failures_exercised']}")
    # counts for pricing (full variant, captures)
    agg = {}
    for tag in ("x1", "dev"):
        sel = [r for r in caps if r["tag"] == tag and r["full"] == "exact"]
        a = {k: sum(r[k] for r in sel) for k in ("pages", "partial_pages", "ckpt", "slot_stores", "long", "long_b",
                                                  "steps64", "fill_pieces", "batches", "exact_codes", "exact_bytes",
                                                  "n", "m")}
        a["max_adv_per_block"] = [r["max_adv"] for r in sel]
        a["guard_tail_bytes_per_block_mean"] = a["exact_bytes"] / len(sel)
        agg[tag] = a
        print(f"== {tag}: ckpt {a['ckpt'] / a['m']:.4f}/code, LONG {a['long'] / a['m']:.4f}/code, B share "
              f"{a['long_b'] / a['long']:.3f}, 64 B steps {a['steps64'] / a['long']:.3f}/LONG, pieces "
              f"{a['fill_pieces'] / a['long']:.3f}/LONG, batches {a['batches'] / a['pages']:.3f}/page, partial pages "
              f"{a['partial_pages'] / a['pages']:.3f}, exact-path bytes {a['exact_bytes'] / a['n']:.5f} of n "
              f"({a['guard_tail_bytes_per_block_mean']:.0f} B a block), max_adv {a['max_adv_per_block']}")
    if "--json" in sys.argv:
        Path(sys.argv[sys.argv.index("--json") + 1]).write_text(json.dumps(dict(
            captures=caps, captures_exact=cap_ok, exhaustive=ex, random=rp, counts=agg), indent=1) + "\n")


if __name__ == "__main__":
    main()
