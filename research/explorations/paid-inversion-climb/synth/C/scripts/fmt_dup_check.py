"""fmt_dup_check.py: instance-a cell-format record. An independent recount of the counts behind w's cell
STOP `fmt-cell-bound` (synth/C/w-feed-w-format.md), with code that shares nothing with w's
fmt_invariants.py / fmt_bound.py, plus a recomputation of the STOP's ceiling arithmetic.

Build-free: Python 3 + numpy on the shared captures (pin 10ffe9de12b6, captures/MANIFEST.json).

    python3 research/explorations/paid-inversion-climb/synth/C/scripts/fmt_dup_check.py
    # writes synth/C/scripts/out/fmt_dup_check.json (about 15 s)

Sections (each a different route to the same facts as w's scripts):
  A  format front: decode the captured MTF/RLE2 symbols (RUNA/RUNB bijective base 2, MTF over the used
     alphabet in increasing byte order, EOB = nInUse + 1) and reproduce L exactly; merged runs then
     alternate bytes (the premise of fmt-injective-cert), records split at CAP = 127.
  B  RLE1 by a line-for-line port of libbzip2 1.0.8 unRLE_obuf_to_output_FAST (non-randomised), with its
     fetch-count end test (save_nblock + 1 fetches): runs, count values, output length against the
     capture's out_bytes, and the block CRC by a separate MSB-first CRC-32 (16-bit table), against the
     header CRC. (w used a maximal-run automaton and zlib with bit reversal.)
  C  |J(a,k)| for k = 2..5 by FM backward search on the cyclic BWT L (rank by searchsorted over each
     byte's occurrence list), not by counting k-runs in the text as w did; checked against w's JSON.
  D  the STOP's ceilings recomputed from the cited constants, and the largest single-body ceiling.
"""
import json
import os
import sys
import time

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "..", "..", "captures"))
from load import blocks, load  # noqa: E402

CAP = 127
M32 = 0xFFFFFFFF
BAR = 10.58


# ------------------------------------------------------------------ A. MTF / RLE2 front
def front_decode(syms, alphabet):
    """Returns merged runs [(byte, length)] in L order. alphabet = seq_to_unseq (increasing)."""
    lst = list(alphabet)
    eob = len(alphabet) + 1
    runs = []
    acc, w = 0, 1
    seen_eob = 0
    for s in syms.tolist():
        if s < 2:                      # RUNA adds w, RUNB adds 2w; w doubles
            acc += w * (s + 1)
            w <<= 1
            continue
        if acc:
            b = lst[0]
            if runs and runs[-1][0] == b:
                runs[-1][1] += acc     # a zero run extends the literal before it
            else:
                runs.append([b, acc])
            acc, w = 0, 1
        if s == eob:
            seen_eob += 1
            break
        b = lst.pop(s - 1)             # MTF index j = s - 1 >= 1
        lst.insert(0, b)
        if runs and runs[-1][0] == b:  # cannot happen when the list is distinct; counted below
            runs[-1][1] += 1
            runs[-1].append("merged-literal")
        else:
            runs.append([b, 1])
    return runs, seen_eob


def records_of(runs):
    out = []
    for r in runs:
        b, k = r[0], r[1]
        while k > 0:
            x = min(k, CAP)
            out.append((b, x))
            k -= x
    return out


def injective(recs):
    bad = 0
    for (b0, w0), (b1, _w1) in zip(recs, recs[1:]):
        if b0 == b1 and w0 != CAP:
            bad += 1
    return bad == 0, bad


# ------------------------------------------------------------------ B. RLE1, libbzip2 port, CRC
def unrle_libbzip2(T):
    """Port of bzlib.c unRLE_obuf_to_output_FAST (1.0.8, BZ_RAND off). T: bytes of the block (the
    tt walk). The decoder fetches until nblock_used == save_nblock + 1, the last fetch a dummy.
    Returns (pieces [(ch, len)], runs [(letter, count, count_pos)], corrupt)."""
    n = len(T)
    END = n + 1
    pieces, runs = [], []
    i = 1
    k0 = T[0]
    while True:
        if i == END:
            return pieces, runs, False
        if i > END:
            return pieces, runs, True
        ch = k0
        k1 = T[i] if i < n else -1
        i += 1
        if k1 != ch:
            k0 = k1
            pieces.append((ch, 1))
            continue
        if i == END:
            pieces.append((ch, 1))
            continue
        k1 = T[i] if i < n else -1
        i += 1
        if i == END:
            pieces.append((ch, 2))
            continue
        if k1 != ch:
            k0 = k1
            pieces.append((ch, 2))
            continue
        k1 = T[i] if i < n else -1
        i += 1
        if i == END:
            pieces.append((ch, 3))
            continue
        if k1 != ch:
            k0 = k1
            pieces.append((ch, 3))
            continue
        cpos = i
        k1 = T[i] if i < n else -1     # the count byte
        i += 1
        if k1 < 0:
            return pieces, runs, True
        runs.append((ch, k1, cpos))
        pieces.append((ch, k1 + 4))
        k0 = T[i] if i < n else -1
        i += 1


def crc_tables():
    t8 = np.zeros(256, dtype=np.uint64)
    for b in range(256):
        c = b << 24
        for _ in range(8):
            c = ((c << 1) ^ 0x04C11DB7) if c & 0x80000000 else (c << 1)
            c &= M32
        t8[b] = c
    x = np.arange(65536, dtype=np.uint64)
    r1 = ((x & np.uint64(0xFF)) << np.uint64(24)) ^ t8[(x >> np.uint64(8)).astype(np.int64)]
    r2 = ((r1 << np.uint64(8)) & np.uint64(M32)) ^ t8[((r1 >> np.uint64(24)) & np.uint64(0xFF)).astype(np.int64)]
    return [int(v) for v in t8], [int(v) for v in r2]


T8, T16 = crc_tables()


def crc32_bzip2(data):
    c = M32
    n2 = len(data) & ~1
    words = np.frombuffer(data[:n2], dtype=">u2").tolist()
    t16 = T16
    for w in words:
        c = ((c << 16) & M32) ^ t16[(c >> 16) ^ w]
    if len(data) & 1:
        c = ((c << 8) & M32) ^ T8[(c >> 24) ^ data[-1]]
    return c ^ M32


# ------------------------------------------------------------------ C. FM backward search
def j_sizes(L, kmax=5):
    cnt = np.bincount(L, minlength=256)
    C = np.concatenate([[0], np.cumsum(cnt)[:-1]])
    out = {k: np.zeros(256, dtype=np.int64) for k in range(1, kmax + 1)}
    for a in np.flatnonzero(cnt):
        a = int(a)
        P = np.flatnonzero(L == a)
        lo, hi = int(C[a]), int(C[a] + cnt[a])
        out[1][a] = hi - lo
        for k in range(2, kmax + 1):
            if hi <= lo:
                break
            lo, hi = int(C[a] + np.searchsorted(P, lo)), int(C[a] + np.searchsorted(P, hi))
            out[k][a] = hi - lo
    return out


# ------------------------------------------------------------------ D. ceilings from cited constants
def ceilings():
    X1_OUT = 209_691_304          # map/code.md 5.10 (post-RLE1 bytes, x1)
    GHZ = 4.881                   # fmt_bound.py, the climb's Ir->ms clock
    crc_emit = 0.043 * X1_OUT / 1e6              # vocab/prices.md: tile CRC inside emit, 0.043 ns/B
    crc_stage = 12.752                           # stage table crc 0.0608 ns/B (map/prices.md)
    crc_floor = 0.078 / GHZ * X1_OUT / 1e6       # L272 port model, 0.078 cycles/B
    seal_meta_upper = 0.491 * 10.766             # SCREEN: seal-meta share of seal Ir x stale seal stage
    ret_start_upper = 7_533_705 / 2 / GHZ / 1e6  # fmt_bound x1 ret_start Ir at IPC 2
    rle1_stage = 3.628                           # edited_length (rle1 0.0173 ns/B)
    aa_cap = 5.5                                 # map/code.md section 13 finding 7
    floor = 0.632                                # fmt_bound rle1_exact_floor_ms
    pieces = {
        "injective_cert (records re-check)": 18_363_508 / 3 / GHZ / 1e6,
        "absent-byte 256-loops": 0.4,
        "CRC fold, measured basis": crc_emit - crc_floor,
        "CRC fold, stage basis": crc_stage - crc_floor,
        "RLE1 unowned (edited_length + seal meta SCREEN - floor)": rle1_stage + seal_meta_upper - floor,
        "block-end chaining (C-huff-2)": 2.57,
    }
    pooled = {
        "RLE1 all-in if free (incl. pick-3 aa premium and #3940 ret_start)": rle1_stage + seal_meta_upper
        + ret_start_upper + aa_cap,
    }
    best = max(pieces.items(), key=lambda kv: kv[1])
    return dict(pieces={k: round(v, 3) for k, v in pieces.items()},
                pooled={k: round(v, 3) for k, v in pooled.items()},
                largest_single=dict(name=best[0], ms=round(best[1], 3), margin_to_bar=round(BAR - best[1], 3)),
                crc_floor_ms=round(crc_floor, 3), crc_emit_ms=round(crc_emit, 3))


def main():
    t0 = time.time()
    assert crc32_bzip2(b"123456789") == 0xFC891918, hex(crc32_bzip2(b"123456789"))
    w_rows = {r["block"]: r for r in json.loads(open(os.path.join(HERE, "out", "fmt_invariants.json")).read())}
    rows = []
    for b in blocks():
        B = load(b)
        L = np.asarray(B.L)
        T = np.asarray(B.text).tobytes()
        name = f"{b[0]}-b{b[1]}"
        alphabet = [int(x) for x in np.flatnonzero(np.bincount(L, minlength=256))]
        # A
        sy = np.asarray(B.syms)
        runs, seen_eob = front_decode(sy, alphabet)
        eob_pos = np.flatnonzero(sy == len(alphabet) + 1)
        merged_literals = sum(1 for r in runs if len(r) > 2)
        Lrec = np.repeat(np.array([r[0] for r in runs], dtype=np.uint8), [r[1] for r in runs])
        recs = records_of(runs)
        inj, bad = injective(recs)
        alternating = all(runs[i][0] != runs[i + 1][0] for i in range(len(runs) - 1))
        # B
        pieces, rl, corrupt = unrle_libbzip2(T)
        out = b"".join(bytes([c]) * k for c, k in pieces)
        crc = crc32_bzip2(out)
        counts = [c for (_a, c, _p) in rl]
        # C
        J = j_sizes(L)
        r = dict(block=name, alphabet=len(alphabet), eob_once_and_last=bool(
            seen_eob == 1 and len(eob_pos) == 1 and int(eob_pos[0]) == len(sy) - 1), L_reproduced=bool(
            len(Lrec) == len(L) and np.array_equal(Lrec, L)), merged_literals=merged_literals,
            runs_alternate=alternating, records=len(recs), records_injective=inj, bad_pairs=bad,
            rle1_runs=len(rl), rle1_extra=sum(counts) - len(rl), count_eq_letter=sum(
                1 for (a, c, _p) in rl if c == a), letters_with_run=len({a for (a, _c, _p) in rl}),
            corrupt=corrupt, out_len=len(out), out_bytes=B.meta["out_bytes"], crc_ok=(crc == B.meta["crc"]),
            J2=int(J[2].sum()), J3=int(J[3].sum()), J4=int(J[4].sum()), J5=int(J[5].sum()),
            letters_J2=int((J[2] > 0).sum()), letters_J3=int((J[3] > 0).sum()), letters_J4=int((J[4] > 0).sum()),
            count_values=sorted(set(counts)))
        wr = w_rows[name]
        r["agrees_with_w"] = {k: (r[k] == wr[k]) for k in ("alphabet", "records", "rle1_runs", "rle1_extra",
                                                           "count_eq_letter", "letters_with_run", "J2", "J3",
                                                           "J4", "letters_J2", "letters_J3", "letters_J4")}
        r["J4_equals_runs"] = (r["J4"] == r["rle1_runs"])
        rows.append(r)
        print(name, {k: r[k] for k in ("alphabet", "L_reproduced", "runs_alternate", "records_injective",
                                       "records", "rle1_runs", "rle1_extra", "count_eq_letter", "out_len",
                                       "crc_ok", "J2", "J3", "J4", "J5", "letters_J4")},
              "w:", all(r["agrees_with_w"].values()))
    summary = {}
    for tag in ("x1", "dev"):
        R = [r for r in rows if r["block"].startswith(tag)]
        summary[tag] = dict(
            blocks=len(R), eob_once_and_last=sum(r["eob_once_and_last"] for r in R),
            L_reproduced=sum(r["L_reproduced"] for r in R),
            runs_alternate=sum(r["runs_alternate"] for r in R),
            records_injective=sum(r["records_injective"] for r in R),
            merged_literals=sum(r["merged_literals"] for r in R),
            out_len_ok=sum(r["out_len"] == r["out_bytes"] for r in R), crc_ok=sum(r["crc_ok"] for r in R),
            records=sum(r["records"] for r in R), rle1_runs=sum(r["rle1_runs"] for r in R),
            rle1_extra=sum(r["rle1_extra"] for r in R), count_eq_letter=sum(r["count_eq_letter"] for r in R),
            J2=sum(r["J2"] for r in R), J3=sum(r["J3"] for r in R), J4=sum(r["J4"] for r in R),
            J5=sum(r["J5"] for r in R), J4_equals_runs=sum(r["J4_equals_runs"] for r in R),
            min_runs=min(r["rle1_runs"] for r in R), max_runs=max(r["rle1_runs"] for r in R),
            mean_letters_J4=sum(r["letters_J4"] for r in R) / len(R),
            mean_letters_J2=sum(r["letters_J2"] for r in R) / len(R),
            alphabet_range=[min(r["alphabet"] for r in R), max(r["alphabet"] for r in R)],
            all_agree_with_w=all(all(r["agrees_with_w"].values()) for r in R))
    res = dict(rows=rows, summary=summary, ceilings=ceilings())  # deterministic: no timing inside
    os.makedirs(os.path.join(HERE, "out"), exist_ok=True)
    with open(os.path.join(HERE, "out", "fmt_dup_check.json"), "w") as f:
        json.dump(res, f, indent=1)
    for tag, s in summary.items():
        print(tag, json.dumps(s))
    print("ceilings", json.dumps(res["ceilings"], indent=1))
    print("seconds", round(time.time() - t0, 1))


if __name__ == "__main__":
    main()
