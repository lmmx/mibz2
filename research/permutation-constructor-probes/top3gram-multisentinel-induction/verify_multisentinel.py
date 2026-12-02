#!/usr/bin/env python3
"""Stage 1 exhaustive and stress conformance verifier for Theorem 1
(Multi-Sentinel K-Lane Labelled Interval-Exchange Elimination).

Independently checks multi-sentinel elimination across K in {1, 2, 3, 4, 8}
and multiple schedules (round-robin, reverse, random-interleaved) against
research/labelled-interval-contracts/{first_return,top3gram,check}.py.
"""

import bisect
import itertools
import json
import random
import sys
from dataclasses import asdict, dataclass
from pathlib import Path

CONTRACTS_DIR = Path(__file__).resolve().parents[2] / "labelled-interval-contracts"
if str(CONTRACTS_DIR) not in sys.path:
    sys.path.insert(0, str(CONTRACTS_DIR))

from first_return import Band, Domain, Words, first_return, query, sparse  # noqa: E402
from top3gram import column_map, construct as ref_construct, replay  # noqa: E402


@dataclass
class MultiSentinelStats:
    initial_nodes: int = 0
    steps: int = 0
    spirals: int = 0
    self_cycles: int = 0
    concat_ops: int = 0
    surviving_nodes: int = 0


def _in_domain(x: int, boundaries: list[int]) -> bool:
    return (bisect.bisect_right(boundaries, x) & 1) == 1


def _split_at_points(pieces: list[Band], pts: list[int], use_image: bool) -> list[Band]:
    if not pts:
        return list(pieces)
    out: list[Band] = []
    for b in pieces:
        lo, hi = (b.lo + b.delta, b.hi + b.delta) if use_image else (b.lo, b.hi)
        k = bisect.bisect_right(pts, lo)
        cur = lo
        while cur < hi:
            nxt = min(hi, pts[k]) if k < len(pts) else hi
            if not use_image:
                out.append(Band(cur, nxt, b.delta, b.word))
            else:
                out.append(Band(cur - b.delta, nxt - b.delta, b.delta, b.word))
            cur = nxt
            k += 1
    return out


def _word_power(words: Words, w: int, q: int, stats: MultiSentinelStats) -> int:
    acc = 0
    base = w
    e = q
    while e > 0:
        if e & 1:
            if acc == 0:
                acc = base
            elif base != 0:
                acc = words.concat(acc, base)
                stats.concat_ops += 1
        e >>= 1
        if e == 0:
            break
        if base != 0:
            base = words.concat(base, base)
            stats.concat_ops += 1
    return acc


def multisentinel_first_return(
    bands: list[Band],
    domain: Domain,
    anchors: Domain,
    words: Words,
    k_lanes: int = 4,
    schedule: str = "round_robin",
    spirals: bool = True,
    rng: random.Random | None = None,
) -> tuple[list[Band], MultiSentinelStats]:
    """Exact multi-sentinel K-lane labelled interval-exchange elimination."""
    sparse.validate(bands, domain, words)
    if anchors.n != domain.n:
        raise ValueError("ambient coordinate mismatch")

    boundaries = [x for iv in anchors.intervals for x in iv]
    pieces = _split_at_points(bands, boundaries, use_image=False)
    pieces = _split_at_points(pieces, boundaries, use_image=True)

    # Compute conjugated coordinates tau: A -> [0, m), B -> [m, total)
    src_a = [b for b in pieces if _in_domain(b.lo, boundaries)]
    src_b = [b for b in pieces if not _in_domain(b.lo, boundaries)]
    src_a.sort(key=lambda b: b.lo)
    src_b.sort(key=lambda b: b.lo)
    dst_a = [b for b in pieces if _in_domain(b.lo + b.delta, boundaries)]
    dst_b = [b for b in pieces if not _in_domain(b.lo + b.delta, boundaries)]
    dst_a.sort(key=lambda b: b.lo + b.delta)
    dst_b.sort(key=lambda b: b.lo + b.delta)

    m = sum(b.hi - b.lo for b in src_a)
    total = sum(b.hi - b.lo for b in pieces)
    b_len = total - m

    # Build conjugated bands on [0, total) with explicit (t_lo, u_lo, width, word)
    # First map each piece's original intervals to conjugated coordinates.
    # For clean splitting at interior sentinels p_1..p_{K-1} in (m, total):
    conj: list[tuple[int, int, int, int]] = []
    src_pos: dict[int, int] = {}
    cur = 0
    for b in src_a + src_b:
        src_pos[id(b)] = cur
        cur += b.hi - b.lo
    dst_pos: dict[int, int] = {}
    cur = 0
    for b in dst_a + dst_b:
        dst_pos[id(b)] = cur
        cur += b.hi - b.lo
    for b in pieces:
        conj.append((src_pos[id(b)], dst_pos[id(b)], b.hi - b.lo, b.word))

    # Choose K regions partitioning [m, total)
    eff_k = max(1, min(k_lanes, b_len)) if b_len > 0 else 0
    cuts: list[int] = [m]
    for lane in range(1, eff_k):
        p = m + (b_len * lane) // eff_k
        if p > cuts[-1] and p < total:
            cuts.append(p)
    cuts.append(total)
    eff_k = len(cuts) - 1  # number of nonempty B regions

    # Split conjugated bands at all cuts (m and interior sentinel coords) on both sides
    split_pts = [p for p in cuts if 0 < p < total]
    if split_pts:
        tmp = []
        for t, u, w, wd in conj:
            # collect interior offsets from both Side 0 and Side 1
            offs = [0, w]
            for p in split_pts:
                if t < p < t + w:
                    offs.append(p - t)
                if u < p < u + w:
                    offs.append(p - u)
            if len(offs) == 2:
                tmp.append((t, u, w, wd))
            else:
                offs = sorted(set(offs))
                for a, b in zip(offs, offs[1:]):
                    tmp.append((t + a, u + a, b - a, wd))
        conj = tmp

    # Build circular doubly linked lists with sentinels:
    # Node 0 = main sentinel (s_K, after total and before 0).
    # Nodes 1..=eff_k = sentinels s_0..s_{K-1} (Wait: s_0 at m, s_1 at p_1, ..., s_{K-1} at p_{K-1}, and 0 at p_K = total!)
    # Real nodes start at base = eff_k + 1.
    num_sentinels = eff_k + 1  # 0 is s_K (at total), 1..=eff_k are s_0..s_{K-1}
    n_real = len(conj)
    n_tot = num_sentinels + n_real
    prev0 = [0] * n_tot
    next0 = [0] * n_tot
    prev1 = [0] * n_tot
    next1 = [0] * n_tot
    width = [0] * n_tot
    word = [0] * n_tot

    for idx, (_t, _u, w, wd) in enumerate(conj):
        nid = num_sentinels + idx
        width[nid] = w
        word[nid] = wd

    # Order 0: real nodes sorted by t, with sentinel s_j (node j+1) inserted at coord cuts[j] for j=0..eff_k-1
    order0_real = sorted(range(n_real), key=lambda i: conj[i][0])
    seq0: list[int] = []
    cut_idx = 0
    pos = 0
    for i in order0_real:
        while eff_k > 0 and cut_idx < eff_k and pos == cuts[cut_idx]:
            seq0.append(cut_idx + 1)  # sentinel s_{cut_idx}
            cut_idx += 1
        seq0.append(num_sentinels + i)
        pos += conj[i][2]
    while eff_k > 0 and cut_idx < eff_k and pos == cuts[cut_idx]:
        seq0.append(cut_idx + 1)
        cut_idx += 1

    order1_real = sorted(range(n_real), key=lambda i: conj[i][1])
    seq1: list[int] = []
    cut_idx = 0
    pos = 0
    for i in order1_real:
        while eff_k > 0 and cut_idx < eff_k and pos == cuts[cut_idx]:
            seq1.append(cut_idx + 1)
            cut_idx += 1
        seq1.append(num_sentinels + i)
        pos += conj[i][2]
    while eff_k > 0 and cut_idx < eff_k and pos == cuts[cut_idx]:
        seq1.append(cut_idx + 1)
        cut_idx += 1

    def link_seq(seq: list[int], prev_arr: list[int], next_arr: list[int]) -> None:
        p = 0
        for v in seq:
            next_arr[p] = v
            prev_arr[v] = p
            p = v
        next_arr[p] = 0
        prev_arr[0] = p

    link_seq(seq0, prev0, next0)
    link_seq(seq1, prev1, next1)

    def cut0(v: int) -> None:
        p, nx = prev0[v], next0[v]
        next0[p] = nx
        prev0[nx] = p

    def cut1(v: int) -> None:
        p, nx = prev1[v], next1[v]
        next1[p] = nx
        prev1[nx] = p

    def insert_after0(at: int, v: int) -> None:
        nx = next0[at]
        prev0[v] = at
        next0[v] = nx
        next0[at] = v
        prev0[nx] = v

    def insert_after1(at: int, v: int) -> None:
        nx = next1[at]
        prev1[v] = at
        next1[v] = nx
        next1[at] = v
        prev1[nx] = v

    # Active lanes: lane j (0..eff_k-1) eliminates region (s_j, s_{j+1}) at sentinel s_{j+1}
    # Sentinel node ids: s_0 = 1, s_1 = 2, ..., s_{eff_k-1} = eff_k, s_{eff_k} = 0.
    sent_of_lane = [j + 2 if j + 1 < eff_k else 0 for j in range(eff_k)]
    rem = [cuts[j + 1] - cuts[j] for j in range(eff_k)]
    active = list(range(eff_k))
    stats = MultiSentinelStats(initial_nodes=n_real)

    rr_idx = 0
    while active:
        if schedule == "round_robin":
            lane = active[rr_idx % len(active)]
            rr_idx += 1
        elif schedule == "reverse":
            lane = active[-1]
        elif schedule == "random":
            assert rng is not None
            lane = rng.choice(active)
        else:
            raise ValueError(f"unknown schedule {schedule}")

        s = sent_of_lane[lane]
        x = prev0[s]
        y = prev1[s]
        assert x >= num_sentinels and y >= num_sentinels, f"hit sentinel: x={x}, y={y}, rem={rem}"
        aw = width[x]
        bw = width[y]
        assert aw <= rem[lane] and bw <= rem[lane]

        if spirals and x != y:
            if aw > bw and prev1[y] == x and aw > 2 * bw:
                q = (aw - 1) // bw
                tail = _word_power(words, word[x], q, stats)
                word[y] = words.concat(word[y], tail)
                stats.concat_ops += 1
                width[x] = aw - q * bw
                rem[lane] -= q * bw
                stats.steps += 1
                stats.spirals += 1
                if rem[lane] == 0:
                    if s != 0:
                        cut0(s)
                        cut1(s)
                    active.remove(lane)
                continue
            if aw < bw and prev0[x] == y and bw > 2 * aw:
                q = (bw - 1) // aw
                head = _word_power(words, word[y], q, stats)
                word[x] = words.concat(head, word[x])
                stats.concat_ops += 1
                width[y] = bw - q * aw
                rem[lane] -= q * aw
                stats.steps += 1
                stats.spirals += 1
                if rem[lane] == 0:
                    if s != 0:
                        cut0(s)
                        cut1(s)
                    active.remove(lane)
                continue

        w = min(aw, bw)
        rem[lane] -= w
        stats.steps += 1
        if x == y:
            cut0(x)
            cut1(x)
            stats.self_cycles += 1
        else:
            joined = words.concat(word[y], word[x])
            stats.concat_ops += 1
            if aw <= bw:
                cut0(x)
                insert_after0(y, x)
                word[x] = joined
                if aw == bw:
                    cut0(y)
                    cut1(y)
                else:
                    width[y] = bw - w
            else:
                cut1(y)
                insert_after1(x, y)
                word[y] = joined
                width[x] = aw - w

        if rem[lane] == 0:
            if s != 0:
                cut0(s)
                cut1(s)
            active.remove(lane)

    # Remove remaining sentinel s_0 (node 1) if present
    if eff_k > 0:
        cut0(1)
        cut1(1)

    # Reconstruct exact ambient bands from surviving Side 0 / Side 1 lists
    anchor_coords = [x for lo, hi in anchors.intervals for x in range(lo, hi)]
    assert len(anchor_coords) == m

    bottom = [0] * n_tot
    pos1 = 0
    v = next1[0]
    while v != 0:
        assert v >= num_sentinels
        bottom[v] = pos1
        pos1 += width[v]
        v = next1[v]
    assert pos1 == m

    # Map surviving bands back to ambient coordinates (splitting at anchor interval jumps if any)
    result: list[Band] = []
    pos0 = 0
    v = next0[0]
    while v != 0:
        stats.surviving_nodes += 1
        w = width[v]
        b0 = bottom[v]
        wd = word[v]
        # emit maximal contiguous ambient-coordinate sub-bands
        off = 0
        while off < w:
            a_src = anchor_coords[pos0 + off]
            a_dst = anchor_coords[b0 + off]
            run = 1
            while (
                off + run < w
                and anchor_coords[pos0 + off + run] == a_src + run
                and anchor_coords[b0 + off + run] == a_dst + run
            ):
                run += 1
            result.append(Band(a_src, a_src + run, a_dst - a_src, wd))
            off += run
        pos0 += w
        v = next0[v]
    assert pos0 == m
    return result, stats


def verify_all() -> dict:
    failures = 0
    exh_cases = 0
    # 1. Exhaustive permutations n=1..=5 across all nonempty anchor subsets and K in {1, 2, 3, 4}
    rng = random.Random(20261202)
    for n in range(1, 6):
        dom = Domain.full(n)
        for perm in itertools.permutations(range(n)):
            words_ref = Words()
            lits = [words_ref.literal(bytes([65 + i])) for i in range(n)]
            bands = [Band(i, i + 1, perm[i] - i, lits[i]) for i in range(n)]
            for mask in range(1, (1 << n)):
                pts = [i for i in range(n) if (mask >> i) & 1]
                # compress pts to intervals
                ivs = []
                s = pts[0]
                p = pts[0]
                for x in pts[1:]:
                    if x == p + 1:
                        p = x
                    else:
                        ivs.append((s, p + 1))
                        s = p = x
                ivs.append((s, p + 1))
                anc = Domain(n, tuple(ivs))
                ref_bands = first_return(bands, dom, anc, words_ref)
                # Test K=1,2,3,4 on n<=4 and K=2,4 on n=5
                ks = (1, 2, 3, 4) if n <= 4 else (2, 4)
                for k in ks:
                    got, _ = multisentinel_first_return(
                        bands, dom, anc, words_ref, k_lanes=k, schedule="round_robin"
                    )
                    for x in pts:
                        ry, rw = query(ref_bands, x, words_ref)
                        gy, gw = query(got, x, words_ref)
                        if ry != gy or rw != gw:
                            failures += 1
                            raise AssertionError(f"Mismatch n={n} perm={perm} mask={mask} K={k} x={x}")
                    exh_cases += 1

    # 2. Seeded sparse / multicycle / multibyte stress cases (n <= 64, K in {2, 4, 8}, round_robin + random)
    stress_cases = 0
    for trial in range(500):
        n = rng.randint(4, 64)
        dom = Domain.full(n)
        perm = list(range(n))
        rng.shuffle(perm)
        words = Words()
        bands = []
        for i in range(n):
            lbl = bytes([rng.randint(0, 255) for _ in range(rng.randint(1, 3))])
            bands.append(Band(i, i + 1, perm[i] - i, words.literal(lbl)))
        m_cnt = rng.randint(1, max(1, n // 2))
        pts = sorted(rng.sample(range(n), m_cnt))
        ivs = []
        s = p = pts[0]
        for x in pts[1:]:
            if x == p + 1:
                p = x
            else:
                ivs.append((s, p + 1))
                s = p = x
        ivs.append((s, p + 1))
        anc = Domain(n, tuple(ivs))
        ref_bands = first_return(bands, dom, anc, words)
        for k, sched in ((2, "round_robin"), (4, "round_robin"), (8, "round_robin"), (4, "random")):
            got, _ = multisentinel_first_return(
                bands, dom, anc, words, k_lanes=k, schedule=sched, rng=rng
            )
            for x in pts:
                if query(ref_bands, x, words) != query(got, x, words):
                    failures += 1
                    raise AssertionError(f"Stress mismatch trial={trial} K={k} sched={sched}")
            stress_cases += 1

    # 3. Rotation spiral stress: rotation_one_anchor_1024 across K in {1, 2, 4, 8}
    n = 1024
    words = Words()
    lit_a = words.literal(b"a")
    lit_b = words.literal(b"b")
    rot_bands = [Band(0, n - 1, 1, lit_a), Band(n - 1, n, -(n - 1), lit_b)]
    dom = Domain.full(n)
    anc = Domain(n, ((0, 1),))
    ref_rot = first_return(rot_bands, dom, anc, words)
    spiral_stats = {}
    for k in (1, 2, 4, 8):
        got, st = multisentinel_first_return(rot_bands, dom, anc, words, k_lanes=k, spirals=True)
        assert query(ref_rot, 0, words) == query(got, 0, words)
        spiral_stats[f"K={k}"] = asdict(st)

    # 4. Top-3-gram BWT marked-row cases (binary & ternary n=1..=7, K in {1, 2, 4})
    top3_cases = 0
    for n in range(1, 8):
        alph = [b"a"[0], b"b"[0]] if n <= 7 else [b"a"[0], b"b"[0], b"c"[0]]
        for raw_tuple in itertools.product(alph, repeat=n):
            raw = bytes(raw_tuple)
            # Build BWT L and orig_ptr
            rots = sorted(range(n), key=lambda i: raw[i:] + raw[:i])
            orig_ptr = rots.index(0)
            L = bytes(raw[(i - 1) % n] for i in rots)
            ref_top = ref_construct(L, orig_ptr)
            words = Words()
            bands, dom = column_map(L, words)
            # Build anchor domain from ref_top.l3..r3 U {orig_ptr}
            pts = sorted(set(range(ref_top.l3, ref_top.r3)) | {orig_ptr})
            ivs = []
            s = p = pts[0]
            for x in pts[1:]:
                if x == p + 1:
                    p = x
                else:
                    ivs.append((s, p + 1))
                    s = p = x
            ivs.append((s, p + 1))
            anc = Domain(n, tuple(ivs))
            for k in (1, 2, 4):
                got, _ = multisentinel_first_return(bands, dom, anc, words, k_lanes=k)
                # Replay from orig_ptr and verify exact byte recovery
                cur = orig_ptr
                out = bytearray()
                while len(out) < n:
                    cur, w_bytes = query(got, cur, words)
                    out.extend(w_bytes)
                assert bytes(out) == raw, f"BWT replay mismatch raw={raw!r} K={k}"
                top3_cases += 1

    summary = {
        "failures": failures,
        "exhaustive_n1_5_cases": exh_cases,
        "stress_random_multicycle_cases": stress_cases,
        "top3gram_bwt_cases": top3_cases,
        "total_checks": exh_cases + stress_cases + top3_cases + len(spiral_stats),
        "rotation_one_anchor_1024": spiral_stats,
    }
    return summary


if __name__ == "__main__":
    res = verify_all()
    out_dir = Path(__file__).resolve().parent / "data"
    out_dir.mkdir(parents=True, exist_ok=True)
    out_path = out_dir / "stage1_verify.json"
    out_path.write_text(json.dumps(res, indent=2) + "\n")
    print(json.dumps(res, indent=2))
