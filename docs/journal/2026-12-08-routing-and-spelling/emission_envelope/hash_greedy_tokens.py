"""Usage: python3 hash_greedy_tokens.py JSON JSONL RUST  (the 200 kB raw proxies of ../w16_tape_consolidation_checks/TAPE_CHECKS.md).
Own experiment (01:26Z, 9 Dec): a one-probe hash greedy over the canonical W16 token stream, against the exact
minimum-event plan (ordinary_tape_plan.min_plan). Planning budget: per baseline token the planner may spend only a
fraction of one writer dispatch, so a suffix-array LPnF is ruled out online; this tests what a constant-work
planner keeps. Hash key = (token_i, token_{i+1}); table holds the most recent start; extension is token-wise and
ordinary (source bytes end at or before the destination). Same event accounting as min_plan with native arena:
consecutive baseline tokens with equal non-None displacement coalesce; literals and arena words do not."""

import sys, os
from itertools import accumulate
import numpy as np

sys.path.insert(
    0,
    os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "w16_tape_consolidation_checks"),
)
from ordinary_tape_plan import *  # noqa: F401,F403  (rle1, marked_grammar, ordinary_lpf, min_plan, ...)
from pathlib import Path


def w16_stream(path):
    t = rle1(Path(path).read_bytes()[:200000])
    r, roots, rules, sizes, labels, _ = marked_grammar(t)
    cap = 16
    seen, ids, widths, disps = {}, [], [], []
    stack = roots[::-1]
    pos = 0
    while stack:
        v = stack.pop()
        delta = None
        if sizes[v] > cap:
            if v in seen:
                delta = pos - seen[v]
            else:
                seen[v] = pos
                if rules[v] is not None:
                    a, b = rules[v]
                    stack.extend((b, a))
                    continue
        ids.append(v)
        widths.append(sizes[v])
        disps.append(delta)
        pos += sizes[v]
    norm, table, packed = [], {}, []
    for v, ab in enumerate(rules):
        if ab is None:
            key = bytes([labels[v]])
        elif sizes[v] <= cap:
            a, b = ab
            key = packed[a] + packed[b]
        else:
            a, b = ab
            key = (norm[a], norm[b])
        packed.append(key if isinstance(key, bytes) else None)
        norm.append(table.setdefault(key, len(table)))
    return [norm[v] for v in ids], widths, disps, len(t)


def baseline_events(disps, lo, hi):
    e = 0
    for i in range(lo, hi):
        if i == lo or disps[i] is None or disps[i - 1] != disps[i]:
            e += 1
    return e


def hash_greedy(tok, widths, disps, L):
    off = [0, *accumulate(widths)]
    n = len(tok)
    last = {}
    i = 0
    events = 0
    seg = 0
    probes = 0
    while i < n:
        take = 0
        if i + 1 < n:
            key = (tok[i], tok[i + 1])
            j = last.get(key)
            probes += 1
            if j is not None:
                m = 0
                while i + m < n and tok[j + m] == tok[i + m] and off[j + m + 1] <= off[i]:
                    m += 1
                if off[i + m] - off[i] >= L:
                    take = m
        if take:
            events += baseline_events(disps, seg, i) + 1
            for q in range(i, i + take - 1):
                last[(tok[q], tok[q + 1])] = q
            i += take
            seg = i
        else:
            if i + 1 < n:
                last[(tok[i], tok[i + 1])] = i
            i += 1
    events += baseline_events(disps, seg, n)
    return events, probes


for path in sys.argv[1:]:
    tok, widths, disps, n = w16_stream(path)
    base = baseline_events(disps, 0, len(tok))
    ext, src = ordinary_lpf(tok)
    for L in (8, 16):
        opt = len(min_plan(widths, ext, src, disps, L, False))
        hg, probes = hash_greedy(tok, widths, disps, L)
        print(
            f"{os.path.basename(path)} W16 native: tokens {len(tok)}, distinct names {len(set(tok))}, baseline {base}; L={L}: "
            f"exact min {opt}, one-probe hash greedy {hg} (keeps {(base - hg) / max(base - opt, 1):.0%} of the saving; {probes} probes)"
        )

print(
    "--- first-occurrence tape with canonical names hash-consed at construction (seen keyed by name, not rule id) ---"
)


def w16_dedup(path):
    t = rle1(Path(path).read_bytes()[:200000])
    r, roots, rules, sizes, labels, _ = marked_grammar(t)
    cap = 16
    norm, table, packed = [], {}, []
    for v, ab in enumerate(rules):
        if ab is None:
            key = bytes([labels[v]])
        elif sizes[v] <= cap:
            a, b = ab
            key = packed[a] + packed[b]
        else:
            a, b = ab
            key = (norm[a], norm[b])
        packed.append(key if isinstance(key, bytes) else None)
        norm.append(table.setdefault(key, len(table)))
    big = sum(1 for v in range(len(rules)) if rules[v] is not None and sizes[v] > cap)
    bign = len({norm[v] for v in range(len(rules)) if rules[v] is not None and sizes[v] > cap})
    seen, widths, disps, toks = {}, [], [], []
    stack = roots[::-1]
    pos = 0
    while stack:
        v = stack.pop()
        delta = None
        if sizes[v] > cap:
            k = norm[v]
            if k in seen:
                delta = pos - seen[k]
            else:
                seen[k] = pos
                if rules[v] is not None:
                    a, b = rules[v]
                    stack.extend((b, a))
                    continue
        widths.append(sizes[v])
        disps.append(delta)
        toks.append(norm[v])
        pos += sizes[v]
    return widths, disps, big, bign, toks


for path in sys.argv[1:]:
    w, d, big, bign, tk = w16_dedup(path)
    hg = [hash_greedy(tk, w, d, L)[0] for L in (8, 16, 1)]
    e2, s2 = ordinary_lpf(tk)
    matched = len(min_plan(w, e2, s2, d, 1, False))  # 02:35Z: matched exact optimum
    print(
        f"{os.path.basename(path)}: rules > 16 B: {big} ids, {bign} canonical names; deduplicated tape {len(w)} tokens, "
        f"{baseline_events(d, 0, len(w))} events after native coalescing; + one-probe hash greedy: {hg[0]} (L=8), {hg[1]} (L=16), {hg[2]} (no threshold, 01:52Z); exact on the same interned tape at L=1: {matched}"
    )
