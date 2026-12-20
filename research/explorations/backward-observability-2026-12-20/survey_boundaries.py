#!/usr/bin/env python3
"""Round 1: Exhaustive Myhill-Nerode observability survey across all 8 mibz2 boundaries.

For each boundary B1..B8, enumerates small blocks (both valid BWT blocks and arbitrary /
malformed inputs) and partitions concrete built intermediate states S into equivalence
classes Q induced by the downstream decoder's exact observable:
    obs = (status, output_bytes_or_partial, crc32_bzip2)

Reuses research/synthesis/cut-cocycle-decoder/cutglue.py for the Settle boundary (B7).
Standard library only; deterministic; reproducible.
"""
from __future__ import annotations

import itertools
import math
import sys
from collections import defaultdict
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / "research" / "synthesis" / "cut-cocycle-decoder"))
import cutglue  # noqa: E402


# ---------------------------------------------------------------- helpers

def bits(n: int) -> float:
    return math.log2(n) if n > 0 else 0.0


def fmt_row(label: str, built: int, classes: int, note: str = "") -> str:
    ratio = built / classes if classes > 0 else float("inf")
    gap = bits(built) - bits(classes)
    return f"  {label:<44s} |S|={built:>9d}  |Q|={classes:>8d}  |S|/|Q|={ratio:>8.3f}x  gap={gap:>6.2f}b  {note}"


def bwt_encode(text: tuple[int, ...]) -> tuple[tuple[int, ...], int]:
    n = len(text)
    rots = sorted((text[k:] + text[:k], k) for k in range(n))
    L = tuple(text[(k - 1) % n] for _, k in rots)
    orig = next(i for i, (_, k) in enumerate(rots) if k == 0)
    return L, orig


def lf_map(L: tuple[int, ...]) -> list[int]:
    n = len(L)
    psi = sorted(range(n), key=lambda i: (L[i], i))
    lf = [0] * n
    for f, l in enumerate(psi):
        lf[l] = f
    return lf


def psi_map(L: tuple[int, ...]) -> list[int]:
    return sorted(range(len(L)), key=lambda i: (L[i], i))


def decode_from_column(L: tuple[int, ...], orig_ptr: int) -> tuple[str, tuple[int, ...], int]:
    """Exact bzip2 BWT inversion (including multi-cycle repeat_cycle) + RLE1 + CRC32."""
    n = len(L)
    if n == 0:
        return ("ERR_EMPTY", (), 0)
    if orig_ptr < 0 or orig_ptr >= n:
        return ("ERR_ORIGPTR", (), 0)
    psi = psi_map(L)
    cur = orig_ptr
    pre = []
    for _ in range(n):
        cur = psi[cur]
        pre.append(L[cur])
    out, err = cutglue.unrle_scalar(pre)
    crc = cutglue.block_crc(out) if err is None else 0
    return (err or "OK", tuple(out), crc)


def decode_pre_rle1(L: tuple[int, ...], orig_ptr: int) -> tuple[str, tuple[int, ...]]:
    n = len(L)
    if n == 0:
        return ("ERR_EMPTY", ())
    if orig_ptr < 0 or orig_ptr >= n:
        return ("ERR_ORIGPTR", ())
    psi = psi_map(L)
    cur = orig_ptr
    pre = []
    for _ in range(n):
        cur = psi[cur]
        pre.append(L[cur])
    return ("OK", tuple(pre))


def maximal_runs(L: tuple[int, ...]) -> tuple[tuple[int, int], ...]:
    if not L:
        return ()
    out = []
    c, w = L[0], 1
    for x in L[1:]:
        if x == c:
            w += 1
        else:
            out.append((c, w))
            c, w = x, 1
    out.append((c, w))
    return tuple(out)


def mtf_encode_rle2(L: tuple[int, ...], active: tuple[int, ...]) -> tuple[int, ...]:
    """Encode column L into bzip2 MTF+RLE2 symbol indices (0=RUNA, 1=RUNB, 2..=lit+1)."""
    mlist = list(active)
    syms: list[int] = []
    zrun = 0

    def flush_zrun() -> None:
        nonlocal zrun
        r = zrun
        while r > 0:
            if r & 1:
                syms.append(0)
                r = (r - 1) // 2
            else:
                syms.append(1)
                r = (r - 2) // 2
        zrun = 0

    for x in L:
        pos = mlist.index(x)
        if pos == 0:
            zrun += 1
        else:
            flush_zrun()
            mlist.pop(pos)
            mlist.insert(0, x)
            syms.append(pos + 1)
    flush_zrun()
    return tuple(syms)


def mtf_decode_rle2(syms: tuple[int, ...], active: tuple[int, ...], max_len: int = 64) -> tuple[str, tuple[int, ...]]:
    """Decode MTF+RLE2 symbol stream into column L (mirrors bzip2 error checks)."""
    mlist = list(active)
    out: list[int] = []
    i = 0
    while i < len(syms):
        s = syms[i]
        if s == 0 or s == 1:
            r = 0
            p = 1
            while i < len(syms) and (syms[i] == 0 or syms[i] == 1):
                r += (1 if syms[i] == 0 else 2) * p
                p *= 2
                i += 1
                if r > max_len:
                    return ("ERR_RUN_OVERFLOW", ())
            out.extend([mlist[0]] * r)
        else:
            idx = s - 1
            if idx >= len(mlist):
                return ("ERR_BAD_INDEX", ())
            c = mlist.pop(idx)
            mlist.insert(0, c)
            out.append(c)
            i += 1
            if len(out) > max_len:
                return ("ERR_LEN_OVERFLOW", ())
    return ("OK", tuple(out))


# ---------------------------------------------------------------- Open IET helpers

def open_aux_iet(L: tuple[int, ...], limit: int):
    """Build Open's exact auxiliary WordIET (top, bot, width, word, m, strips, d_gaps, i_gaps)."""
    n = len(L)
    lf = lf_map(L)
    runs = []
    i = 0
    while i < n:
        j = i + 1
        while j < n and L[j] == L[i]:
            j += 1
        runs.append((L[i], i, lf[i], j - i))
        i = j
    strips = [(c, frm, to, w) for c, frm, to, w in runs if w > limit]
    ns = len(strips)
    width = {}
    word = {}
    for idx, (c, frm, to, w) in enumerate(strips, start=1):
        width[idx] = w
        word[idx] = (c,)
    nid = ns + 1
    order0, order1, term0, term1 = [], [], [], []
    d_gaps, i_gaps = [], []
    x = 0
    for idx, (c, frm, to, w) in enumerate(strips, start=1):
        gw = frm - x
        d_gaps.append(gw)
        if gw > 0:
            width[nid] = gw
            word[nid] = ()
            order0.append(nid)
            term1.append(nid)
            nid += 1
        order0.append(idx)
        x = frm + w
    gw = n - x
    d_gaps.append(gw)
    if gw > 0:
        width[nid] = gw
        word[nid] = ()
        order0.append(nid)
        term1.append(nid)
        nid += 1
    img_order = sorted(range(1, ns + 1), key=lambda idx: strips[idx - 1][2])
    x = 0
    for idx in img_order:
        c, frm, to, w = strips[idx - 1]
        gw = to - x
        i_gaps.append(gw)
        if gw > 0:
            width[nid] = gw
            word[nid] = ()
            order1.append(nid)
            term0.append(nid)
            nid += 1
        order1.append(idx)
        x = to + w
    gw = n - x
    i_gaps.append(gw)
    if gw > 0:
        width[nid] = gw
        word[nid] = ()
        order1.append(nid)
        term0.append(nid)
        nid += 1
    top = term0 + order0
    bot = term1 + order1
    m = sum(width[a] for a in term0)
    return top, bot, width, word, m, strips, tuple(d_gaps), tuple(i_gaps)


def iet_elim(top, bot, width, word, target: int):
    top = list(top)
    bot = list(bot)
    width = dict(width)
    word = dict(word)
    puts = 0
    put_bytes = 0
    kinds = []
    while sum(width[a] for a in top) > target:
        x = top[-1]
        y = bot[-1]
        wx, wy = width[x], width[y]
        if x == y:
            kinds.append("sc")
            top.pop()
            bot.pop()
        elif wx < wy:
            kinds.append("bw")
            top.pop()
            top.insert(top.index(y) + 1, x)
            width[y] = wy - wx
            nw = word[x] + word[y]
            word[x] = nw
            if len(nw) > 1:
                puts += 1
                put_bytes += len(nw)
        elif wy < wx:
            kinds.append("tw")
            bot.pop()
            bot.insert(bot.index(x) + 1, y)
            width[x] = wx - wy
            nw = word[x] + word[y]
            word[y] = nw
            if len(nw) > 1:
                puts += 1
                put_bytes += len(nw)
        else:
            kinds.append("eq")
            top.pop()
            top[top.index(y)] = x
            bot.pop()
            nw = word[x] + word[y]
            word[x] = nw
            if len(nw) > 1:
                puts += 1
                put_bytes += len(nw)
    return top, bot, width, word, tuple(kinds), puts, put_bytes


def locate(order, width, k: int):
    for a in order:
        if k < width[a]:
            return a, k
        k -= width[a]
    raise AssertionError(k)


def start_of(order, width, a: int) -> int:
    s = 0
    for b in order:
        if b == a:
            return s
        s += width[b]
    raise AssertionError(a)


def iet_functional_view(top, bot, width, word):
    """Exact (Psi_m, wordAt) table on [0, m)."""
    m = sum(width[a] for a in top)
    psi_m = []
    words = []
    for k in range(m):
        a, off = locate(bot, width, k)
        psi_m.append(start_of(top, width, a) + off)
        b, _ = locate(top, width, k)
        words.append(word[b])
    return tuple(psi_m), tuple(words)


def sealed_bands(top, bot, width, word):
    """Bands in bot order: (width, start_in_top, word)."""
    bands = []
    for a in bot:
        bands.append((width[a], start_of(top, width, a), word[a]))
    return tuple(bands)


def merge_coherent_bands(bands):
    if not bands:
        return ()
    out = [bands[0]]
    for w, dst, wd in bands[1:]:
        pw, pdst, pwd = out[-1]
        if pwd == wd and dst == pdst + pw:
            out[-1] = (pw + w, pdst, pwd)
        else:
            out.append((w, dst, wd))
    return tuple(out)


def canonical_orbit_word(psi: tuple[int, ...], words: tuple[tuple[int, ...], ...], p0: int, r0: int, n: int):
    """Exact periodic output word of length n from pointed labelled graph (psi, words, p0, r0)."""
    if not psi:
        return ()
    w0 = words[p0]
    out = list(w0[len(w0) - r0:]) if r0 > 0 else []
    q = p0
    while len(out) < n:
        q = psi[q]
        out.extend(words[q])
    return tuple(out[:n])


# ---------------------------------------------------------------- boundary surveys

def survey_b1() -> list[str]:
    lines = ["## B1: Huffman -> MTF ((SymBuf, in_use, origPtr) -> downstream)"]
    # (a) Whole-block: enumerate all active symbol lists (tails with unused bytes) over q=2,3, n=4
    for q, n in [(2, 5), (3, 4)]:
        seen_states = set()
        obs_classes = set()
        pre_classes = set()
        for L in itertools.product(range(q), repeat=n):
            used = sorted(set(L))
            # Enumerate all legal in_use supersets of `used` up to alphabet size q
            extras = [c for c in range(q) if c not in used]
            for r in range(len(extras) + 1):
                for sub in itertools.combinations(extras, r):
                    in_use = tuple(sorted(used + list(sub)))
                    syms = mtf_encode_rle2(L, in_use)
                    for orig in range(n):
                        st = (syms, in_use, orig)
                        seen_states.add(st)
                        obs_classes.add(decode_from_column(L, orig))
                        pre_classes.add(decode_pre_rle1(L, orig))
        lines.append(fmt_row(f"whole-block q={q} n={n} (post-RLE1)", len(seen_states), len(obs_classes), "unused in_use + multi-cycle + RLE1"))
        lines.append(fmt_row(f"whole-block q={q} n={n} (pre-RLE1)", len(seen_states), len(pre_classes), "unused in_use + multi-cycle"))

    # (b) Prefix-cut Myhill-Nerode inside MTF (q=3, prefix of k non-run symbols)
    for q in (2, 3):
        active = tuple(range(q))
        all_perms = list(itertools.permutations(active))
        # Continuations: single non-zero MTF symbol pulls index j to front (plus all length-1/2 probes)
        probes = [(j + 1,) for j in range(1, q)] + [(0,)]
        sigs = set()
        for perm in all_perms:
            sig = tuple(mtf_decode_rle2(p, perm)[1] for p in probes)
            sigs.add(sig)
        lines.append(fmt_row(f"MTF cut state q={q} (|S_q|={math.factorial(q)})", len(all_perms), len(sigs), "RIGID: full perm S_q survives every cut"))
    return lines


def survey_b2() -> list[str]:
    lines = ["## B2: MTF -> Pass 1 (run-record stream + counts + origPtr -> downstream)"]
    # (a) Valid BWT pairs vs arbitrary columns + split (non-maximal) run records
    for q, n in [(2, 7), (3, 5)]:
        valid_texts = list(itertools.product(range(q), repeat=n))
        valid_bwt_states = set()
        valid_post_obs = set()
        valid_pre_obs = set()
        for t in valid_texts:
            L, orig = bwt_encode(t)
            valid_bwt_states.add((L, orig))
            valid_post_obs.add(decode_from_column(L, orig))
            valid_pre_obs.add(decode_pre_rle1(L, orig))
        lines.append(fmt_row(f"valid BWT q={q} n={n} (pre-RLE1)", len(valid_bwt_states), len(valid_pre_obs), "RIGID: bijective on valid BWT"))
        lines.append(fmt_row(f"valid BWT q={q} n={n} (post-RLE1)", len(valid_bwt_states), len(valid_post_obs), "RLE1 collapses collisions"))

    # (b) Arbitrary columns (including multi-cycle) + width-capped splits (cap=2)
    for q, n in [(2, 6), (3, 4)]:
        arb_L_orig = 0
        split_states = 0
        pre_obs = set()
        post_obs = set()
        for L in itertools.product(range(q), repeat=n):
            max_r = maximal_runs(L)
            # Count ways to split each maximal run into positive chunks (2^(w-1))
            ways = 1
            for _, w in max_r:
                ways *= 1 << (w - 1)
            for orig in range(n):
                arb_L_orig += 1
                split_states += ways
                pre_obs.add(decode_pre_rle1(L, orig))
                post_obs.add(decode_from_column(L, orig))
        lines.append(fmt_row(f"arbitrary L (no splits) q={q} n={n} pre-RLE1", arb_L_orig, len(pre_obs), "off-orbit rows unobservable"))
        lines.append(fmt_row(f"arbitrary L (split runs) q={q} n={n} pre-RLE1", split_states, len(pre_obs), "run-splits + off-orbit"))
        lines.append(fmt_row(f"arbitrary L (split runs) q={q} n={n} post-RLE1", split_states, len(post_obs), "+ RLE1"))

    # (c) Prefix-cut Myhill-Nerode on L[0..k] (q=2, k=1..4)
    for q, k in [(2, 3), (2, 4), (3, 2)]:
        prefixes = list(itertools.product(range(q), repeat=k))
        # Distinguish prefixes using suffix of length 1 (and origPtr)
        conts = [(s, o) for s in itertools.product(range(q), repeat=1) for o in range(k + 1)]
        sigs = {tuple(decode_pre_rle1(p + s, o) for s, o in conts) for p in prefixes}
        lines.append(fmt_row(f"prefix L[0..{k}] q={q} (with suffix len=1)", len(prefixes), len(sigs), "RIGID: every byte of L observed"))
    return lines


def survey_b3() -> list[str]:
    lines = ["## B3: Pass 1 -> Induction (+ Wiring) (thin runs vs gap widths)"]
    # Enumerate columns L with q=2, n=7 and q=3, n=5 using LIMIT=1
    for q, n, limit in [(2, 7, 1), (3, 5, 1), (2, 8, 2)]:
        full_pass1_states = set()
        b3a_ind_quotients = set()
        b3a_elim_traces = set()
        b3b_full_obs = set()
        for L in itertools.product(range(q), repeat=n):
            top, bot, width, word, m, strips, d_gaps, i_gaps = open_aux_iet(L, limit)
            if not strips:
                continue
            # Full Pass 1 representation: L + thin runs + strips
            full_pass1_states.add((L, tuple(strips)))
            # B3a: what Induction alone sees (gap widths on domain/image axes + strip (sym, w))
            strip_sw = tuple((c, w) for c, _, _, w in strips)
            strip_img_order = tuple(sorted(range(len(strips)), key=lambda idx: strips[idx][2]))
            q_ind = (m, strip_sw, strip_img_order, d_gaps, i_gaps)
            b3a_ind_quotients.add(q_ind)
            _, _, _, _, kinds, _, _ = iet_elim(top, bot, width, word, m)
            b3a_elim_traces.add((kinds, m))
            # Downstream observable across all origPtrs
            b3b_full_obs.add(tuple(decode_pre_rle1(L, o) for o in range(n)))
        lines.append(fmt_row(f"B3a q={q} n={n} lim={limit} (gap quotient)", len(full_pass1_states), len(b3a_ind_quotients), "forgets ALL thin bytes/runs"))
        lines.append(fmt_row(f"B3a q={q} n={n} lim={limit} (elim trace only)", len(full_pass1_states), len(b3a_elim_traces), "many quotients share trace"))
        lines.append(fmt_row(f"B3 q={q} n={n} lim={limit} (full L obs)", len(full_pass1_states), len(b3b_full_obs), "with Wiring: thin bytes return"))

    # Check exactness: does B3a gap quotient determine the elimination trace 100% of the time?
    # Also test dropping zero-length gaps (counterexample: nothing coarser works!).
    seen_full: dict = {}
    seen_nozero: dict = {}
    col_full = 0
    col_nozero = 0
    nozero_witness = None
    checked = 0
    for L in itertools.product(range(2), repeat=8):
        top, bot, width, word, m, strips, d_gaps, i_gaps = open_aux_iet(L, 1)
        if not strips:
            continue
        strip_sw = tuple((c, w) for c, _, _, w in strips)
        strip_img_order = tuple(sorted(range(len(strips)), key=lambda idx: strips[idx][2]))
        key_full = (m, strip_sw, strip_img_order, d_gaps, i_gaps)
        key_nozero = (m, strip_sw, strip_img_order, tuple(g for g in d_gaps if g > 0), tuple(g for g in i_gaps if g > 0))
        _, _, _, _, kinds, _, _ = iet_elim(top, bot, width, word, m)
        checked += 1
        if key_full in seen_full and seen_full[key_full] != kinds:
            col_full += 1
        seen_full[key_full] = kinds
        if key_nozero in seen_nozero and seen_nozero[key_nozero][0] != kinds:
            col_nozero += 1
            if nozero_witness is None:
                nozero_witness = (seen_nozero[key_nozero][1], L, seen_nozero[key_nozero][0], kinds)
        else:
            seen_nozero.setdefault(key_nozero, (kinds, L))
    lines.append(f"  B3a soundness check (q=2 n=8 lim=1, zero-gaps KEPT):    checked={checked} distinct={len(seen_full)} collisions={col_full}")
    lines.append(f"  B3a soundness check (q=2 n=8 lim=1, zero-gaps DROPPED): checked={checked} distinct={len(seen_nozero)} collisions={col_nozero}")
    if nozero_witness is not None:
        l1, l2, k1, k2 = nozero_witness
        lines.append(f"  B3a dropped-zero witness: {l1} ({k1}) vs {l2} ({k2})")
    return lines


def survey_b4() -> list[str]:
    lines = ["## B4: Induction -> Wiring (WordIET + bands + FlatTape -> functional map)"]
    for q, n, limit in [(2, 7, 1), (2, 8, 2), (3, 5, 1)]:
        iet_states = set()
        raw_band_states = set()
        merged_band_states = set()
        func_views = set()
        total_puts = 0
        total_put_bytes = 0
        total_surv_bytes = 0
        total_raw_bands = 0
        total_merged_bands = 0
        for L in itertools.product(range(q), repeat=n):
            top, bot, width, word, m, strips, _, _ = open_aux_iet(L, limit)
            t2, b2, w2, wd2, kinds, puts, put_b = iet_elim(top, bot, width, word, m)
            iet_states.add((tuple(t2), tuple(b2), tuple(sorted(w2.items())), tuple(sorted(wd2.items()))))
            rb = sealed_bands(t2, b2, w2, wd2)
            mb = merge_coherent_bands(rb)
            raw_band_states.add(rb)
            merged_band_states.add(mb)
            fv = iet_functional_view(t2, b2, w2, wd2)
            func_views.add(fv)
            total_puts += puts
            total_put_bytes += put_b
            total_surv_bytes += sum(len(wd) for _, _, wd in rb if len(wd) > 1)
            total_raw_bands += len(rb)
            total_merged_bands += len(mb)
        dead_pct = 100.0 * (1.0 - total_surv_bytes / total_put_bytes) if total_put_bytes else 0.0
        mb_pct = 100.0 * (1.0 - total_merged_bands / total_raw_bands) if total_raw_bands else 0.0
        lines.append(fmt_row(f"B4 q={q} n={n} lim={limit} IET -> func(Psi,w)", len(iet_states), len(func_views), f"dead_tape={dead_pct:.1f}%"))
        lines.append(fmt_row(f"B4 q={q} n={n} lim={limit} raw -> merged bands", total_raw_bands, total_merged_bands, f"mergeable={mb_pct:.1f}%"))
        lines.append(fmt_row(f"B4 q={q} n={n} lim={limit} merged_b -> func", len(merged_band_states), len(func_views), "exact band-split invariance"))
    return lines


def survey_b5() -> list[str]:
    lines = ["## B5: Wiring -> Chase (links[0..m] + dict + (p0,r0) -> periodic orbit word)"]
    # Enumerate ALL pointed labelled permutations on m=2,3,4 with binary words of len 1
    for m in (2, 3, 4):
        perms = list(itertools.permutations(range(m)))
        # Concrete state: (psi, labels, p0) with labels in {0,1}^m and p0=0 fixed (or all p0)
        built = len(perms) * (2 ** m) * m
        orbit_obs = set()
        single_cycle_built = 0
        single_cycle_obs = set()
        for p in perms:
            # Check single cycle
            seen = set()
            c = 0
            while c not in seen:
                seen.add(c)
                c = p[c]
            is_sc = (len(seen) == m)
            for labels in itertools.product((0, 1), repeat=m):
                words = tuple((b,) for b in labels)
                for p0 in range(m):
                    # Exact periodic orbit word is determined by reading up to 2*m symbols (minimal period <= m)
                    ow = canonical_orbit_word(p, words, p0, 0, m)
                    # Canonical period (minimal repeating prefix)
                    per = m
                    for d in range(1, m + 1):
                        if m % d == 0 and ow == ow[:d] * (m // d):
                            per = d
                            break
                    # Wait: cycle length might not divide m; compute exact cycle word directly
                    cyc = []
                    q = p[p0]
                    while True:
                        cyc.append(labels[q])
                        if q == p0:
                            break
                        q = p[q]
                    cyc_t = tuple(cyc)
                    # Minimal primitive root of cycle word
                    root = cyc_t
                    for d in range(1, len(cyc_t) + 1):
                        if len(cyc_t) % d == 0 and cyc_t == cyc_t[:d] * (len(cyc_t) // d):
                            root = cyc_t[:d]
                            break
                    orbit_obs.add(root)
                    if is_sc:
                        single_cycle_built += 1
                        single_cycle_obs.add(root)
        lines.append(fmt_row(f"B5 all perms m={m} |Sigma|=2 -> orbit root", built, len(orbit_obs), f"m!={math.factorial(m)} + off-orbit + period"))
        lines.append(fmt_row(f"B5 single-cycle m={m} -> orbit root", single_cycle_built, len(single_cycle_obs), f"m*{(m-1)}! conjugation + period"))
    # Real small BWT blocks (q=2, n=7, lim=1)
    bwt_states = 0
    bwt_obs = set()
    for t in itertools.product(range(2), repeat=7):
        L, orig = bwt_encode(t)
        top, bot, width, word, m, _, _, _ = open_aux_iet(L, 1)
        t2, b2, w2, wd2, _, _, _ = iet_elim(top, bot, width, word, m)
        psi_m, wds = iet_functional_view(t2, b2, w2, wd2)
        bwt_states += 1
        bwt_obs.add(decode_pre_rle1(L, orig))
    lines.append(fmt_row("B5 valid BWT q=2 n=7 lim=1 (unique pairs)", bwt_states, len(bwt_obs), "0 unreachable on valid BWT; S_m gauge"))
    return lines


def survey_b6() -> list[str]:
    lines = ["## B6: Chase -> Spelling (code sequence + dict + r0 + n -> pre-RLE1 bytes)"]
    for n in (4, 5, 6):
        # All non-empty segmentations of binary strings of length n into words (2^{n-1} partitions per string)
        # Plus exact byte string observable
        raw_segs = (2 ** n) * (2 ** (n - 1))
        pre_obs = 2 ** n
        post_obs = len({(tuple(cutglue.unrle_scalar(s)[0]), cutglue.unrle_scalar(s)[1]) for s in itertools.product((0, 1), repeat=n)})
        lines.append(fmt_row(f"B6 binary segs n={n} -> pre-RLE1 bytes", raw_segs, pre_obs, f"2^(n-1)={2**(n-1)} segmentations"))
        lines.append(fmt_row(f"B6 binary segs n={n} -> post-RLE1 obs", raw_segs, post_obs, "segmentations + RLE1"))
    return lines


def survey_b7() -> list[str]:
    lines = ["## B7: Spelling -> Settle (pre-RLE1 bytes -> unrle + crc32 + RunUnfinished)"]
    lines.append("  [reusing research/synthesis/cut-cocycle-decoder/cutglue.py: cut monoid tag x Z^2 already proved]")
    for q, n in [(2, 8), (2, 10), (3, 5), (3, 6)]:
        obs_map: dict[tuple, list[tuple[int, ...]]] = defaultdict(list)
        for s in itertools.product(range(q), repeat=n):
            out, err = cutglue.unrle_scalar(s)
            crc = cutglue.block_crc(out) if err is None else 0
            obs_map[(err, tuple(out), crc)].append(s)
        built = q ** n
        classes = len(obs_map)
        col_ex = [(k, v) for k, v in obs_map.items() if len(v) > 1]
        note = ""
        if col_ex:
            k0, v0 = col_ex[0]
            note = f"cols={len(col_ex)} e.g. {v0[0]} ~ {v0[1]} -> {k0[1][:6]}.. len={len(k0[1])} {k0[0] or 'OK'}"
        lines.append(fmt_row(f"B7 q={q} n={n} pre-RLE1 -> (err,out,crc)", built, classes, note))
    # Explicit fixed-length non-injectivity check for arbitrary byte alphabet (0..255)
    w1 = (ord('a'),) * 4 + (0,) + (ord('a'),) * 4 + (1,)
    w2 = (ord('a'),) * 4 + (1,) + (ord('a'),) * 4 + (0,)
    o1, e1 = cutglue.unrle_scalar(w1)
    o2, e2 = cutglue.unrle_scalar(w2)
    assert len(w1) == len(w2) == 10 and e1 is None and e2 is None and o1 == o2 and len(o1) == 9
    assert cutglue.block_crc(o1) == cutglue.block_crc(o2)
    lines.append(f"  B7 fixed-n=10 collision verified: [a^4,0,a^4,1] ~ [a^4,1,a^4,0] -> a^{len(o1)} CRC={cutglue.block_crc(o1):#010x}")
    return lines


def survey_b8() -> list[str]:
    lines = ["## B8: Non-Open Route (Column -> Segmented TVector -> 32-courier walk -> Settle)"]
    for q, n in [(2, 7), (3, 5)]:
        tvec_states = 0
        obs_pre = set()
        obs_post = set()
        for L in itertools.product(range(q), repeat=n):
            psi = psi_map(L)
            for orig in range(n):
                tvec_states += 1
                obs_pre.add(decode_pre_rle1(L, orig))
                obs_post.add(decode_from_column(L, orig))
        lines.append(fmt_row(f"B8 TVector(L,orig) q={q} n={n} -> pre-RLE1", tvec_states, len(obs_pre), "off-orbit rows unobservable"))
        lines.append(fmt_row(f"B8 TVector(L,orig) q={q} n={n} -> post-RLE1", tvec_states, len(obs_post), "+ RLE1"))
    return lines


def main() -> None:
    sections = [
        "# Round 1 Exhaustive Myhill-Nerode Observability Survey (B1-B8)",
        "",
        *survey_b1(), "",
        *survey_b2(), "",
        *survey_b3(), "",
        *survey_b4(), "",
        *survey_b5(), "",
        *survey_b6(), "",
        *survey_b7(), "",
        *survey_b8(),
    ]
    print("\n".join(sections))


if __name__ == "__main__":
    main()
