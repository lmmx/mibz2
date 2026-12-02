#!/usr/bin/env python3
"""Stage 1 mathematical & structural reference for conjugated labelled endpoint induction.

Reuses research/labelled-interval-contracts/{first_return,top3gram,check}.py as
the independent conformance oracle and compares operation counts directly against
selective interval advancement (first_return.py).
"""

import bisect
import importlib.util
import itertools
import json
import random
import sys
from dataclasses import asdict, dataclass
from pathlib import Path

CONTRACTS_DIR = Path(__file__).resolve().parents[2] / "labelled-interval-contracts"
if str(CONTRACTS_DIR) not in sys.path:
    sys.path.insert(0, str(CONTRACTS_DIR))

import check as ref_check  # noqa: E402
from first_return import Band, Domain, Words, first_return, query, sparse  # noqa: E402
from top3gram import column_map, construct as ref_construct, replay  # noqa: E402


@dataclass
class ElimCounts:
    initial_nodes: int = 0
    steps: int = 0
    spiral_contractions: int = 0
    spiral_steps_saved: int = 0
    self_cycles_popped: int = 0
    concat_ops: int = 0
    surviving_nodes: int = 0


def _in_domain(x: int, boundaries: list[int]) -> bool:
    return (bisect.bisect_right(boundaries, x) & 1) == 1


def _split_at_boundaries(pieces: list[Band], boundaries: list[int], use_image: bool) -> list[Band]:
    out: list[Band] = []
    for b in pieces:
        if not use_image:
            lo, hi = b.lo, b.hi
        else:
            lo, hi = b.lo + b.delta, b.hi + b.delta
        k = bisect.bisect_right(boundaries, lo)
        cur = lo
        while cur < hi:
            nxt = min(hi, boundaries[k]) if k < len(boundaries) else hi
            if not use_image:
                out.append(Band(cur, nxt, b.delta, b.word))
            else:
                out.append(Band(cur - b.delta, nxt - b.delta, b.delta, b.word))
            cur = nxt
            k += 1
    return out


def _word_power(words: Words, w: int, q: int, counts: ElimCounts) -> int:
    acc = 0
    base = w
    e = q
    while e > 0:
        if e & 1:
            if acc == 0:
                acc = base
            elif base != 0:
                acc = words.concat(acc, base)
                counts.concat_ops += 1
        e >>= 1
        if e == 0:
            break
        if base != 0:
            base = words.concat(base, base)
            counts.concat_ops += 1
    return acc


def endpoint_first_return(
    bands: list[Band],
    domain: Domain,
    anchors: Domain,
    words: Words,
    spirals: bool = True,
) -> tuple[list[Band], ElimCounts]:
    """Direct conjugated labelled endpoint elimination on an arbitrary sparse domain."""
    sparse.validate(bands, domain, words)
    if anchors.n != domain.n:
        raise ValueError("ambient coordinate mismatch")
    for lo, hi in anchors.intervals:
        i = bisect.bisect_right(domain.starts, lo) - 1
        if i < 0 or hi > domain.intervals[i][1]:
            raise ValueError("anchor interval outside source domain")

    boundaries = [x for iv in anchors.intervals for x in iv]
    pieces = _split_at_boundaries(bands, boundaries, use_image=False)
    pieces = _split_at_boundaries(pieces, boundaries, use_image=True)

    num_nodes = len(pieces)
    # 1-indexed circular doubly linked lists (0 is sentinel)
    prev0 = [0] * (num_nodes + 1)
    next0 = [0] * (num_nodes + 1)
    prev1 = [0] * (num_nodes + 1)
    next1 = [0] * (num_nodes + 1)
    width = [0] * (num_nodes + 1)
    word = [0] * (num_nodes + 1)

    for idx, b in enumerate(pieces, start=1):
        width[idx] = b.hi - b.lo
        word[idx] = b.word

    # Conjugation tau: anchor pieces first (increasing coord), complement pieces second
    src_a = [i for i, b in enumerate(pieces, start=1) if _in_domain(b.lo, boundaries)]
    src_b = [i for i, b in enumerate(pieces, start=1) if not _in_domain(b.lo, boundaries)]
    src_a.sort(key=lambda i: pieces[i - 1].lo)
    src_b.sort(key=lambda i: pieces[i - 1].lo)
    order0 = src_a + src_b

    img_a = [i for i, b in enumerate(pieces, start=1) if _in_domain(b.lo + b.delta, boundaries)]
    img_b = [i for i, b in enumerate(pieces, start=1) if not _in_domain(b.lo + b.delta, boundaries)]
    img_a.sort(key=lambda i: pieces[i - 1].lo + pieces[i - 1].delta)
    img_b.sort(key=lambda i: pieces[i - 1].lo + pieces[i - 1].delta)
    order1 = img_a + img_b

    def link_list(order: list[int], prv: list[int], nxt: list[int]) -> None:
        p = 0
        for node in order:
            nxt[p] = node
            prv[node] = p
            p = node
        nxt[p] = 0
        prv[0] = p

    link_list(order0, prev0, next0)
    link_list(order1, prev1, next1)

    def pop_tail(node: int, prv: list[int], nxt: list[int]) -> None:
        p = prv[node]
        nxt[p] = 0
        prv[0] = p

    def cut(node: int, prv: list[int], nxt: list[int]) -> None:
        p, n = prv[node], nxt[node]
        nxt[p] = n
        prv[n] = p

    def insert_after(at: int, node: int, prv: list[int], nxt: list[int]) -> None:
        n = nxt[at]
        prv[node] = at
        nxt[node] = n
        nxt[at] = node
        prv[n] = node

    counts = ElimCounts(initial_nodes=num_nodes)
    remaining = domain.m - anchors.m

    while remaining > 0:
        x = prev0[0]
        y = prev1[0]
        aw = width[x]
        bw = width[y]
        assert aw > 0 and bw > 0

        if spirals and x != y:
            if aw > bw and prev1[y] == x and (aw - 1) // bw >= 2:
                q = (aw - 1) // bw
                assert q * bw < aw and q * bw <= remaining
                tail_w = _word_power(words, word[x], q, counts)
                if word[y] == 0:
                    word[y] = tail_w
                elif tail_w != 0:
                    word[y] = words.concat(word[y], tail_w)
                    counts.concat_ops += 1
                width[x] = aw - q * bw
                remaining -= q * bw
                counts.steps += 1
                counts.spiral_contractions += 1
                counts.spiral_steps_saved += q - 1
                continue
            if aw < bw and prev0[x] == y and (bw - 1) // aw >= 2:
                q = (bw - 1) // aw
                assert q * aw < bw and q * aw <= remaining
                head_w = _word_power(words, word[y], q, counts)
                if head_w == 0:
                    pass
                elif word[x] == 0:
                    word[x] = head_w
                else:
                    word[x] = words.concat(head_w, word[x])
                    counts.concat_ops += 1
                width[y] = bw - q * aw
                remaining -= q * aw
                counts.steps += 1
                counts.spiral_contractions += 1
                counts.spiral_steps_saved += q - 1
                continue

        w = min(aw, bw)
        assert w <= remaining
        remaining -= w
        counts.steps += 1

        if x == y:
            pop_tail(x, prev0, next0)
            pop_tail(x, prev1, next1)
            counts.self_cycles_popped += 1
            continue

        if word[y] == 0:
            joined = word[x]
        elif word[x] == 0:
            joined = word[y]
        else:
            joined = words.concat(word[y], word[x])
            counts.concat_ops += 1

        if aw <= bw:
            pop_tail(x, prev0, next0)
            insert_after(y, x, prev0, next0)
            word[x] = joined
            if aw == bw:
                cut(y, prev0, next0)
                pop_tail(y, prev1, next1)
            else:
                width[y] = bw - w
        else:
            pop_tail(y, prev1, next1)
            insert_after(x, y, prev1, next1)
            word[y] = joined
            width[x] = aw - w

    # Assign compact image coordinates [0, anchors.m) along Side 1
    bottom = {}
    pos = 0
    cur = next1[0]
    while cur != 0:
        bottom[cur] = pos
        pos += width[cur]
        cur = next1[cur]
    assert pos == anchors.m

    # Walk Side 0 to emit compact bands on [0, anchors.m)
    compact: list[Band] = []
    pos = 0
    cur = next0[0]
    while cur != 0:
        w = width[cur]
        compact.append(Band(pos, pos + w, bottom[cur] - pos, word[cur]))
        pos += w
        cur = next0[cur]
    assert pos == anchors.m
    counts.surviving_nodes = len(compact)

    # Lift from compact rank coordinates back to anchors' original coordinates
    lifted = sparse.lift(compact, anchors, words)
    sparse.validate(lifted, anchors, words)
    return lifted, counts


def check_case(coords, targets, labels, chosen, n):
    p, lab = dict(zip(coords, targets)), dict(zip(coords, labels))
    expected, _ = ref_check.oracle(p, lab, chosen)

    words_e = Words()
    domain = Domain(n, sparse.cover((x, x + 1) for x in coords))
    anchors = Domain(n, sparse.cover((x, x + 1) for x in sorted(chosen)))
    bands_e = sparse.from_rows(coords, targets, labels, words_e)
    res_e, counts_e = endpoint_first_return(bands_e, domain, anchors, words_e, spirals=True)
    starts_e = [b.lo for b in res_e]
    actual_e = {x: query(res_e, starts_e, x, words_e) for x in chosen}
    assert actual_e == expected, f"mismatch: {actual_e} != {expected}"
    return counts_e, len(res_e), len(words_e.nodes)


def run_all():
    # 1. Exhaustive n=1..5 (125,162 cases)
    finite_totals = {}
    for n in range(1, 6):
        count = 0
        for p in itertools.permutations(range(n)):
            for values in itertools.product((b"a", b"b"), repeat=n):
                for mask in range(1, 1 << n):
                    chosen = {x for x in range(n) if (mask >> x) & 1}
                    check_case(list(range(n)), p, values, chosen, n)
                    count += 1
        finite_totals[str(n)] = count

    # 2. 1,000 seeded sparse cases
    rng = random.Random(20261202)
    for _ in range(1000):
        n = rng.randrange(1, 65)
        coords = sorted(rng.sample(range(n), rng.randrange(1, n + 1)))
        targets = rng.sample(coords, len(coords))
        labels = [rng.choice((b"", b"a", b"bc", b"\x00\xff\x01")) for _ in coords]
        chosen = set(rng.sample(coords, rng.randrange(1, len(coords) + 1)))
        check_case(coords, targets, labels, chosen, n)

    # 3. 1,538 top-3-gram marked-row cases (all binary L columns n=1..7)
    consumer_cases = 0
    for n in range(1, 8):
        for column in itertools.product((0, 1), repeat=n):
            fl, labels = column_map(column)
            for mark in range(n):
                ref_bands, anchors, ref_words, _, _ = ref_construct(column, mark)
                words_e = Words()
                domain = Domain(n, [(0, n)])
                bands_in = sparse.from_rows(list(range(n)), fl, labels, words_e)
                res_e, _ = endpoint_first_return(bands_in, domain, anchors, words_e, spirals=True)
                assert sparse.rows(res_e, words_e) == sparse.rows(ref_bands, ref_words)
                consumer_cases += 1

    # 4. Direct operation comparison vs first_return.py on structural witnesses
    witnesses = {}
    cases = [
        ("rotation_one_anchor_1024", 1024, list(range(1, 1024)) + [0], [b"a"] * 1024, {0}),
        ("rotation_interior_anchor_1024", 1024, list(range(1, 1024)) + [0], [b"a"] * 1024, {511}),
        ("rotation_two_ends_1024", 1024, list(range(1, 1024)) + [0], [b"a"] * 1024, {0, 1023}),
        ("rotation_full_anchor_1024", 1024, list(range(1, 1024)) + [0], [b"a"] * 1024, set(range(1024))),
        ("missed_cycle_8", 8, [1, 2, 3, 0, 5, 6, 7, 4], [b"a", b"bc"] * 4, {1, 3}),
        ("empty_words_4", 4, [1, 2, 3, 0], [b""] * 4, {0, 2}),
    ]
    # Add periodic abac and json-like synthetic BWT witnesses
    for name, text in [
        ("periodic_abac_1024", (b"abac" * 256)),
        ("periodic_aaab_1024", (b"aaab" * 256)),
    ]:
        n = len(text)
        rots = sorted(range(n), key=lambda r: text[r:] + text[:r])
        col = [text[(r - 1) % n] for r in rots]
        mark = rots.index(0)
        fl, labels = column_map(col)
        _, anchors, _, _, _ = ref_construct(col, mark)
        chosen = {x for lo, hi in anchors.intervals for x in range(lo, hi)}
        cases.append((name, n, fl, labels, chosen))

    for name, n, p, labels, chosen in cases:
        domain = Domain(n, [(0, n)])
        anchors = Domain(n, sparse.cover((x, x + 1) for x in sorted(chosen)))
        w_fr = Words()
        b_fr = sparse.from_rows(list(range(n)), p, labels, w_fr)
        res_fr, cnt_fr = first_return(b_fr, domain, anchors, w_fr)

        w_ep = Words()
        b_ep = sparse.from_rows(list(range(n)), p, labels, w_ep)
        res_ep, cnt_ep = endpoint_first_return(b_ep, domain, anchors, w_ep, spirals=True)

        assert sparse.rows(res_ep, w_ep) == sparse.rows(res_fr, w_fr)
        witnesses[name] = {
            "first_return": {
                **asdict(cnt_fr),
                "return_records": len(res_fr),
                "retained_word_nodes": len(w_fr.nodes),
            },
            "endpoint_induction": {
                **asdict(cnt_ep),
                "return_records": len(res_ep),
                "retained_word_nodes": len(w_ep.nodes),
            },
        }

    out = {
        "finite": finite_totals,
        "seeded": 1000,
        "consumer": consumer_cases,
        "failures": 0,
        "witnesses": witnesses,
    }
    print(json.dumps(out, indent=2, sort_keys=True))


if __name__ == "__main__":
    run_all()
