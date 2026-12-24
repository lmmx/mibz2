"""w-feed-w-format: what the bzip2 format's free information is worth on the 16 captures.

Build-free (numpy on the shared captures, pin 10ffe9de12b6). For each block:
  - alphabet (the used-byte map's nInUse = distinct bytes of L);
  - run records (maximal L runs split at CAP = 127, as runs::front writes them);
  - RLE1 count bytes by the exact decoder automaton over maximal runs of the pre-RLE1 text T
    (checked: n - #counts + sum(counts) == out_bytes, and the decoded output's CRC == header CRC);
  - quartet contexts |J(a,k)| = #positions with T[i..i+k) = a^k (k = 2, 3, 4, cyclic) and the
    letters for which each is non-empty (the interval search's work units);
  - guard facts (a count byte equal to its letter; a quartet starting right after a count byte);
  - bytes per visit, for the CRC-per-visit comparison.

    python3 fmt_invariants.py            # prints a table and writes out/fmt_invariants.json
"""
import binascii
import json
import pathlib
import sys

import numpy as np

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[2] / "captures"))
from load import blocks, load  # noqa: E402

CAP = 127
REV8 = bytes(int(f"{i:08b}"[::-1], 2) for i in range(256))


def bzcrc(b):
    c = binascii.crc32(b.translate(REV8)) & 0xFFFFFFFF
    return int(f"{c:032b}"[::-1], 2)


def maximal_runs(x):
    n = len(x)
    chg = np.flatnonzero(x[1:] != x[:-1]) + 1
    s = np.concatenate([[0], chg])
    e = np.concatenate([chg, [n]])
    return s, e - s


def rle1_counts(T):
    """Exact RLE1 decoding automaton (libbzip2 unRLE_obuf_to_output_FAST semantics) over maximal
    runs: a run entered fresh holds r // 5 interior count bytes (each the 5th of a quartet + count
    equal to the letter) and passes a pending count to the next run iff r % 5 == 4."""
    s, r = maximal_runs(T)
    hits = []          # (position, letter, value)
    pending = None     # letter of a completed quartet whose count byte is the next run's first byte
    for i in range(len(s)):
        si, ri = int(s[i]), int(r[i])
        if pending is None and ri < 4:
            continue
        a = int(T[si])
        if pending is not None:
            hits.append((si, pending, a))
            si, ri = si + 1, ri - 1
            pending = None
        k, left = divmod(ri, 5)
        for j in range(k):
            hits.append((si + 5 * j + 4, a, a))
        if left == 4:
            if si + 5 * k + 4 < len(T):
                pending = a
    return hits


def unrle(T, hits):
    out = bytearray()
    prev = 0
    for (p, letter, v) in hits:
        out += T[prev:p].tobytes()
        out += bytes([letter]) * v
        prev = p + 1
    out += T[prev:].tobytes()
    return bytes(out)


def ctx_counts(T):
    """|J(a,k)| for k = 2,3,4: cyclic positions with T[i..i+k) = a^k, per letter."""
    n = len(T)
    Tc = np.concatenate([T, T[:4]])
    eq1 = Tc[1:n + 1] == Tc[:n]
    eq2 = eq1 & (Tc[2:n + 2] == Tc[:n])
    eq3 = eq2 & (Tc[3:n + 3] == Tc[:n])
    res = {}
    for k, e in ((2, eq1), (3, eq2), (4, eq3)):
        res[k] = np.bincount(T[e], minlength=256)
    return res


def main():
    rows = []
    for b in blocks():
        B = load(b)
        L = np.asarray(B.L)
        T = np.asarray(B.text)
        n = B.n
        m = len(B.S)
        alpha = int((np.bincount(L, minlength=256) > 0).sum())
        _, lr = maximal_runs(L)
        records = int(((lr + CAP - 1) // CAP).sum())
        hits = rle1_counts(T)
        out_len = n - len(hits) + sum(v for (_p, _l, v) in hits)
        crc_ok = None
        if out_len == B.meta["out_bytes"]:
            crc_ok = bzcrc(unrle(T, hits)) == B.meta["crc"]
        cc = ctx_counts(T)
        cnt = np.bincount(T, minlength=256)
        letters_hit = sorted({l for (_p, l, _v) in hits})
        rows.append(dict(
            block=f"{b[0]}-b{b[1]}", n=n, m=m, out_bytes=B.meta["out_bytes"], out_len_check=out_len,
            crc_ok=crc_ok, alphabet=alpha, records=records, rle1_runs=len(hits),
            rle1_extra=sum(v for (_p, _l, v) in hits) - len(hits),
            letters_with_run=len(letters_hit),
            count_values=dict(zip(*[x.tolist() for x in np.unique([v for (_p, _l, v) in hits] or [0],
                                                                    return_counts=True)])),
            count_eq_letter=sum(1 for (_p, l, v) in hits if v == l),
            letters_ge4=int((cnt >= 4).sum()),
            letters_J2=int((cc[2] > 0).sum()), letters_J3=int((cc[3] > 0).sum()),
            letters_J4=int((cc[4] > 0).sum()),
            J2=int(cc[2].sum()), J3=int(cc[3].sum()), J4=int(cc[4].sum()),
            bytes_per_visit=round(B.meta["out_bytes"] / m, 3),
            first_hit=(hits[0][0] if hits else None),
        ))
    keys = ["block", "n", "m", "alphabet", "records", "rle1_runs", "rle1_extra", "letters_with_run",
            "count_eq_letter", "letters_ge4", "letters_J2", "letters_J3", "letters_J4", "J2", "J3",
            "J4", "bytes_per_visit", "crc_ok"]
    print(" ".join(f"{k:>10}" for k in keys))
    for r in rows:
        print(" ".join(f"{str(r[k]):>10}" for k in keys))
    for tag in ("x1", "dev"):
        R = [r for r in rows if r["block"].startswith(tag)]
        agg = {k: sum(r[k] for r in R) for k in ("n", "m", "records", "rle1_runs", "rle1_extra", "J2",
                                                  "J3", "J4", "out_bytes")}
        agg["mean_alphabet"] = sum(r["alphabet"] for r in R) / len(R)
        agg["mean_letters_J2"] = sum(r["letters_J2"] for r in R) / len(R)
        agg["mean_letters_J4"] = sum(r["letters_J4"] for r in R) / len(R)
        agg["mean_letters_with_run"] = sum(r["letters_with_run"] for r in R) / len(R)
        agg["bytes_per_visit"] = agg["out_bytes"] / agg["m"]
        agg["records_per_n"] = agg["records"] / agg["n"]
        print(tag, json.dumps(agg))
    allcv = {}
    for r in rows:
        for k, v in r["count_values"].items():
            allcv[k] = allcv.get(k, 0) + v
    print("count values (all 16):", dict(sorted(allcv.items())))
    out = HERE / "out" / "fmt_invariants.json"
    out.write_text(json.dumps(rows, indent=1) + "\n")
    print("wrote", out)


if __name__ == "__main__":
    main()
