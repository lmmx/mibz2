"""Synthetic / non-JSON / adversarial SPI semantics & lower-bound verification.

Tests arbitrary byte alphabets, absent separators, all-separator blocks, non-JSON prose,
uniform random bytes, periodic multi-cycle columns, hidden disjoint cycles, and comma-dense
high-fan-out blocks (the exact case that overflowed W2's fixed 65,536-node DFS arena).
"""
from __future__ import annotations

import json
import random
import sys
import numpy as np


def lf_of(L: bytes) -> list[int]:
    n = len(L)
    cnt = [0] * 256
    for b in L:
        cnt[b] += 1
    pref = [0] * 256
    acc = 0
    for b in range(256):
        pref[b] = acc
        acc += cnt[b]
    lf = [0] * n
    for i, b in enumerate(L):
        lf[i] = pref[b]
        pref[b] += 1
    return lf


def psi_of(lf: list[int]) -> list[int]:
    psi = [0] * len(lf)
    for i, v in enumerate(lf):
        psi[v] = i
    return psi


def runs_of(L: bytes) -> tuple[list[int], list[int], list[int]]:
    st, ln, by = [], [], []
    n = len(L)
    i = 0
    while i < n:
        b = L[i]
        j = i + 1
        while j < n and L[j] == b:
            j += 1
        st.append(i)
        ln.append(j - i)
        by.append(b)
        i = j
    return st, ln, by


def bwt_from_text(T: bytes) -> tuple[bytes, int]:
    """Exact O(n log n) suffix-sort BWT via doubling for small/medium synthetic blocks."""
    n = len(T)
    assert n > 0
    # Doubling ranks on cyclic shifts
    rank = list(T)
    k = 1
    sa = list(range(n))
    while k < n:
        sa.sort(key=lambda i: (rank[i], rank[(i + k) % n]))
        new_rank = [0] * n
        for idx in range(1, n):
            p, c = sa[idx - 1], sa[idx]
            new_rank[c] = new_rank[p] + ((rank[p], rank[(p + k) % n]) != (rank[c], rank[(c + k) % n]))
        rank = new_rank
        if rank[sa[-1]] == n - 1:
            break
        k <<= 1
    L = bytes(T[(i - 1) % n] for i in sa)
    p = sa.index(0)
    return L, p


def spi_check(label: str, L: bytes, p: int, seps: set[int]) -> dict:
    n = len(L)
    if n == 0:
        return {"label": label, "status": "refuse:empty_input"}
    if p < 0 or p >= n:
        return {"label": label, "status": "refuse:bad_primary"}
    lf = lf_of(L)
    psi = psi_of(lf)
    # Reference full Psi walk with proper-divisor cycle check
    cur = p
    ref = bytearray(n)
    full_ok = True
    for step in range(n):
        cur = psi[cur]
        ref[step] = L[cur]
        if cur == p and step + 1 < n:
            full_ok = False
            break
    if cur != p:
        full_ok = False

    # SPI check
    inX = [(i == p or (L[i] in seps)) for i in range(n)]
    xrows = [i for i in range(n) if inX[i]]
    V = len(xrows)
    xrank = {row: rk for rk, row in enumerate(xrows)}
    nxt = [0] * V
    words: list[bytes] = [b""] * V
    sum_tau = 0
    for rk, start in enumerate(xrows):
        c = start
        w = bytearray()
        steps = 0
        hit = False
        for _ in range(n):
            c = psi[c]
            w.append(L[c])
            steps += 1
            if inX[c]:
                hit = True
                break
        if not hit:
            return {"label": label, "status": "refuse:psi_cover_mismatch", "full_ok": full_ok}
        nxt[rk] = xrank[c]
        words[rk] = bytes(w)
        sum_tau += steps

    if sum_tau != n:
        return {"label": label, "status": "refuse:psi_cover_mismatch", "full_ok": full_ok, "sum_tau": sum_tau, "n": n}

    # Chase p's cycle
    prk = xrank[p]
    cr = prk
    out = bytearray()
    for _ in range(V):
        out.extend(words[cr])
        cr = nxt[cr]
        if cr == prk:
            break
    if cr != prk or len(out) != n:
        return {"label": label, "status": "refuse:psi_cover_mismatch", "full_ok": full_ok, "emitted": len(out), "n": n}

    # Must match full Psi walk exactly!
    assert full_ok and bytes(out) == bytes(ref), f"MISMATCH on {label}"

    # Compute structural stats
    st, ln, by = runs_of(L)
    r = len(st)
    order = sorted(range(r), key=lambda i: by[i])
    q_ln = [ln[i] for i in order]
    q_st = []
    acc = 0
    for w in q_ln:
        q_st.append(acc)
        acc += w
    # Mixed cover
    pos = 0; iL = 0; iF = 0; cov = 0
    while pos < n:
        while iL < r and st[iL] + ln[iL] <= pos:
            iL += 1
        while iF < r and q_st[iF] + q_ln[iF] <= pos:
            iF += 1
        pos = max(st[iL] + ln[iL], q_st[iF] + q_ln[iF])
        cov += 1

    uniq = set(words)
    lam = sum(len(w) for w in uniq)
    fwd_w = [words[nxt[rk]] for rk in range(V)]
    pieces = 1 + sum(1 for i in range(1, V) if nxt[i] != nxt[i - 1] + 1 or fwd_w[i] != fwd_w[i - 1])
    # Max first-byte fan-out at root
    root_fanout = len({w[0] for w in uniq})
    # Comma-run >= 4 (G1* RLE1 safety check)
    g1_star = any(bytes([s]) * 4 in w for w in uniq for s in seps)
    return {
        "label": label,
        "status": "ok",
        "n": n,
        "r": r,
        "V": V,
        "pieces": pieces,
        "D": len(uniq),
        "Lambda": lam,
        "mixed_cov_over_r": round(cov / r, 4),
        "pieces_over_V": round(pieces / V, 4),
        "root_fanout": root_fanout,
        "p_extra": int(L[p] not in seps),
        "g1_star": g1_star,
        "max_word_len": max(len(w) for w in uniq),
    }


def main():
    rng = random.Random(42)
    comma = {ord(",")}
    cases = []

    # 1. Absent separator (non-JSON English prose, non-periodic)
    prose = b"To be or not to be; that is the question whether tis nobler in the mind to suffer." * 8 + b"!"
    L, p = bwt_from_text(prose)
    cases.append(("non_json_absent_sep", L, p, comma))

    # 2. Non-JSON CSV / log with binary bytes 0x00..0xFF
    bin_blob = bytes(rng.randrange(256) for _ in range(4000))
    L, p = bwt_from_text(bin_blob)
    cases.append(("random_binary_00_ff", L, p, comma))

    # 3. Non-JSON repeated ASCII text with comma present (non-periodic)
    text_rep = (b"alpha beta gamma delta; " * 20 + b"alpha beta,gamma delta\n") * 10 + b"!"
    L, p = bwt_from_text(text_rep)
    cases.append(("non_json_text_with_comma", L, p, comma))

    # 4. Comma-dense valid block (1-3 letter words over 4 letters, worst-case trie branching)
    alpha = b"abcd"
    cd_parts = []
    for _ in range(1500):
        wlen = rng.randint(1, 3)
        cd_parts.append(bytes(rng.choice(alpha) for _ in range(wlen)))
    cd = b",".join(cd_parts) + b","
    L, p = bwt_from_text(cd)
    cases.append(("comma_dense_high_fanout", L, p, comma))

    # 5. All-comma periodic block (must refuse!)
    cases.append(("all_comma_periodic", b"," * 500, 0, comma))

    # 6. Single-cycle all-separator (predicate = all bytes)
    uniq_cycle = b"The quick brown fox jumps over the lazy dog 0123456789!"
    L, p = bwt_from_text(uniq_cycle)
    cases.append(("all_sep_valid_cycle", L, p, set(range(256))))

    # 7. Periodic multi-cycle where sum_tau == n (two disjoint cycles both hitting ',')
    cases.append(("periodic_sum_eq_n", b"bb,,aa", 0, comma))

    # 8. Hidden disjoint cycle missing X
    cases.append(("hidden_disjoint_cycle", b",ab", 1, comma))

    # 9. Periodic repeated non-JSON text (must refuse!)
    L, p = bwt_from_text(b"alpha beta,gamma delta\n" * 10)
    cases.append(("periodic_text_refused", L, p, comma))

    # 10. Comma run >= 4 (note: spans 4 consecutive 1-byte comma words, so word-local RLE1 must detect cross-word runs!)
    L, p = bwt_from_text(b"abc,,,,def,,,,ghi,")
    cases.append(("comma_run_cross_word", L, p, comma))

    # 11. Empty and bad primary
    cases.append(("empty_input", b"", 0, comma))
    cases.append(("bad_primary", b"a,", 2, comma))

    # 12. Adversarial long word (no separator for 3,000 bytes + a few short words)
    lw = b"".join(bytes([65 + (i * 7 + (i >> 3)) % 26]) for i in range(3000)) + b",a,b,c,"
    L, p = bwt_from_text(lw)
    cases.append(("adversarial_long_word", L, p, comma))

    results = [spi_check(lbl, L, p, s) for lbl, L, p, s in cases]
    for r in results:
        print(json.dumps(r))


if __name__ == "__main__":
    main()
