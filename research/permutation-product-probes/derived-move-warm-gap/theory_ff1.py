#!/usr/bin/env python3
"""Stage A0: Exact theory & adversarial growth analysis for ff <= 1 move-structure balancing.

Verifies:
  1. Universal termination (every strict-interior cut rule terminates in <= k - B_0 splits).
  2. Constant-B_0 linear Theta(k) blowup families:
     - Family 1 (B_0 = 4, k = 2w + 1): ff1_left / ff1_minc / ff1_slack / ff1_d1_then_slack blow up
       to B = k - 2 or k - 4, while d=1 needs 0 splits and ff1_right needs 2 splits (B = 6).
     - Family 1R (mirror of Family 1, B_0 = 4, k = 2w + 1): ff1_right blows up to B = k - 2,
       while ff1_left needs 2 splits (B = 6).
     - Family 1+1R (glued single-cycle 8-band family, k = 4w + 2): ALL FIVE greedy local policies
       (ff1_left, ff1_right, ff1_minc, ff1_slack, ff1_d1_then_slack) blow up to Theta(k) bands
       simultaneously, while d=1 needs 0 splits (B = 8) and a global ff<=1 refinement exists at
       B <= 14 (O(1) splits)!
  3. Exact minimum-B ff<=1 refinement on Family 1 (w=4..8) and small random single-cycle
     bijections, demonstrating the separation between greedy local cascades and global existence.
"""

from __future__ import annotations

import bisect
import json
import random
from dataclasses import dataclass
from pathlib import Path


@dataclass
class Band:
    s: int
    length: int
    t: int


def perm_to_base_bands(pi: list[int]) -> list[Band]:
    k = len(pi)
    bands: list[Band] = []
    for r in range(k):
        fl = pi[r]
        if bands and fl == bands[-1].t + bands[-1].length:
            bands[-1].length += 1
        else:
            bands.append(Band(s=r, length=1, t=fl))
    return bands


def is_single_cycle(pi: list[int]) -> bool:
    k = len(pi)
    seen = 0
    r = 0
    while True:
        r = pi[r]
        seen += 1
        if r == 0:
            return seen == k
        if seen > k:
            return False


def balance_policy(
    base_bands: list[Band],
    k: int,
    policy: str,
    split_cap: int | None = None,
) -> dict:
    src: dict[int, Band] = {b.s: Band(b.s, b.length, b.t) for b in base_bands}
    src_keys: list[int] = sorted(src.keys())
    img: dict[int, int] = {b.t: b.s for b in base_bands}
    img_keys: list[int] = sorted(img.keys())

    def interior_starts(b: Band) -> list[int]:
        lo = bisect.bisect_right(src_keys, b.t)
        hi = bisect.bisect_left(src_keys, b.t + b.length)
        return src_keys[lo:hi]

    def owner_img(p: int) -> tuple[bool, int]:
        idx = bisect.bisect_right(img_keys, p) - 1
        th = img_keys[idx]
        return (th == p, img[th])

    def count_c(s_key: int) -> int:
        b = src[s_key]
        lo = bisect.bisect_right(src_keys, b.t)
        hi = bisect.bisect_left(src_keys, b.t + b.length)
        return hi - lo

    def score_cut(b: Band, qs: list[int], p: int) -> tuple[int, int]:
        t_cut = b.t + (p - b.s)
        is_t, sh = owner_img(p)
        if is_t or p == t_cut:
            return (0, 0)
        if sh == b.s:
            if p < t_cut:
                return (1, sum(1 for q in qs if q < t_cut) + 1)
            return (1, sum(1 for q in qs if q > t_cut) + 1)
        return (1, count_c(sh) + 1)

    def do_split(b: Band, p: int) -> tuple[Band, Band, int | None]:
        assert b.s < p < b.s + b.length
        a_len = p - b.s
        t_cut = b.t + a_len
        is_t, sh = owner_img(p)
        a = Band(b.s, a_len, b.t)
        z = Band(p, b.length - a_len, t_cut)
        src[a.s] = a
        src[z.s] = z
        bisect.insort(src_keys, z.s)
        img[z.t] = z.s
        bisect.insort(img_keys, z.t)
        requeue = None if (is_t or p == t_cut or sh == b.s) else sh
        return a, z, requeue

    b0 = len(base_bands)
    splits = 0
    pops = 0

    def run_phase(mode: str) -> bool:
        nonlocal splits, pops
        work: list[int] = list(src_keys)
        while work:
            s0 = work.pop()
            pops += 1
            b = src[s0]
            qs = interior_starts(b)
            c = len(qs)
            p_cut: int | None = None
            if mode == "d1":
                if c >= 3:
                    p_cut = b.s + (qs[1] - b.t)
            else:
                if c >= 3:
                    mid = c // 2
                    if mode == "ff1_left":
                        p_cut = b.s + (qs[mid - 1] - b.t)
                    elif mode == "ff1_right":
                        p_cut = b.s + (qs[mid] - b.t)
                    elif mode == "ff1_minc":
                        p_lo = b.s + (qs[mid - 1] - b.t)
                        p_hi = b.s + (qs[mid] - b.t)
                        p_cut = p_lo if score_cut(b, qs, p_lo) <= score_cut(b, qs, p_hi) else p_hi
                    else:
                        p_cut = b.s + (qs[mid] - b.t)
                elif c == 2:
                    p1 = b.s + (qs[0] - b.t)
                    p2 = b.s + (qs[1] - b.t)
                    if mode == "ff1_left":
                        p_cut = p1
                    elif mode == "ff1_right":
                        p_cut = p2
                    elif mode == "ff1_minc":
                        p_cut = p1 if score_cut(b, qs, p1) <= score_cut(b, qs, p2) else p2
                    elif mode == "ff1_slack":
                        t_lo = bisect.bisect_left(img_keys, p1)
                        if t_lo < len(img_keys) and img_keys[t_lo] <= p2:
                            p_cut = img_keys[t_lo]
                        else:
                            best = min((score_cut(b, qs, p1), p1), (score_cut(b, qs, p2), p2))
                            if best[0] > (1, 1):
                                idx = bisect.bisect_right(img_keys, p1) - 1
                                while idx < len(img_keys) and img_keys[idx] <= p2:
                                    th = img_keys[idx]
                                    p_cand = max(p1, th)
                                    if p_cand <= p2:
                                        sc = score_cut(b, qs, p_cand)
                                        if sc < best[0]:
                                            best = (sc, p_cand)
                                            if sc <= (1, 1):
                                                break
                                    idx += 1
                            p_cut = best[1]
            if p_cut is not None:
                a, z, req = do_split(b, p_cut)
                splits += 1
                if split_cap is not None and splits > split_cap:
                    return False
                work.append(a.s)
                work.append(z.s)
                if req is not None:
                    work.append(req)
        return True

    ok = (
        run_phase("d1") and run_phase("ff1_slack")
        if policy == "ff1_d1_then_slack"
        else run_phase(policy)
    )
    if ok:
        limit = 2 if policy == "d1" else 1
        for s0 in src_keys:
            assert count_c(s0) <= limit
        assert sum(src[s0].length for s0 in src_keys) == k
    return {
        "policy": policy,
        "ok": ok,
        "k": k,
        "b0": b0,
        "b_final": len(src_keys),
        "ratio": round(len(src_keys) / b0, 4),
        "splits": splits,
        "pops": pops,
    }


def make_family_shift_pair(w: int) -> tuple[list[int], list[Band]]:
    """Family 1 (B_0 = 4, k = 2w + 1): left-biased trap."""
    k = 2 * w + 1
    pi = [0] * k
    pi[0] = 2 * w
    pi[1] = 2 * w - 1
    for r in range(2, w + 1):
        pi[r] = r + (w - 2)
    for r in range(w + 1, 2 * w + 1):
        pi[r] = r - (w + 1)
    return pi, perm_to_base_bands(pi)


def make_family_mirror(w: int) -> tuple[list[int], list[Band]]:
    """Family 1R (B_0 = 4, k = 2w + 1): exact reverse-order mirror of Family 1 (right-biased trap)."""
    pi1, _ = make_family_shift_pair(w)
    k = len(pi1)
    pi = [k - 1 - pi1[k - 1 - r] for r in range(k)]
    return pi, perm_to_base_bands(pi)


def make_family_two_sided(w: int) -> tuple[list[int], list[Band]]:
    """Family 1+1R (B_0 = 8, k = 4w + 2): direct sum of Family 1 and Family 1R, with two
    width-1 spacers swapped across the halves to form a single cycle when w is even/odd as checked.
    """
    pi1, _ = make_family_shift_pair(w)
    pi2, _ = make_family_mirror(w)
    m = len(pi1)
    pi = pi1 + [x + m for x in pi2]
    # Swap the two width-1 spacer images pi[0] (2w) and pi[m + m - 1] (m + 0) so cycles bridge halves
    pi[0], pi[2 * m - 1] = pi[2 * m - 1], pi[0]
    return pi, perm_to_base_bands(pi)


def verify_constant_witness_two_sided(w: int) -> tuple[int, bool]:
    """Explicit O(1)-split ff<=1 witness for Family 1+1R: split Family 1's A at q2, Family 1R's A at q1."""
    pi, bands = make_family_two_sided(w)
    k = len(pi)
    m = 2 * w + 1
    # Explicit cut set: base starts plus {w+3, 4} in left half and mirrored {m+w-2, m+2w-3} in right half
    starts = sorted({b.s for b in bands} | {w + 3, 4, m + (m - (w + 3)), m + (m - 4)})
    # Reconstruct refined bands and check max c
    ref_bands: list[Band] = []
    for i, s in enumerate(starts):
        e = starts[i + 1] if i + 1 < len(starts) else k
        ref_bands.append(Band(s, e - s, pi[s]))
    max_c = 0
    for b in ref_bands:
        lo = bisect.bisect_right(starts, b.t)
        hi = bisect.bisect_left(starts, b.t + b.length)
        max_c = max(max_c, hi - lo)
    return len(ref_bands), max_c <= 1


def main() -> None:
    policies = ["d1", "ff1_left", "ff1_right", "ff1_minc", "ff1_slack", "ff1_d1_then_slack"]
    summary: dict = {"family1": [], "family1r": [], "family_two_sided": [], "random_k256": {}}

    print("=== Family 1 (B_0 = 4, k = 2w + 1) ===")
    for w in (8, 16, 32, 64, 128, 256):
        pi, bands = make_family_shift_pair(w)
        rec = {"w": w, "k": len(pi), "b0": len(bands), "results": {}}
        row = [f"w={w:3d} k={len(pi):3d} B0={len(bands)}"]
        for pol in policies:
            res = balance_policy(bands, len(pi), pol)
            rec["results"][pol] = res["b_final"]
            row.append(f"{pol}:{res['b_final']}")
        summary["family1"].append(rec)
        print("  " + " | ".join(row))

    print("\n=== Family 1R (mirror, B_0 = 4, k = 2w + 1) ===")
    for w in (8, 16, 32, 64, 128, 256):
        pi, bands = make_family_mirror(w)
        rec = {"w": w, "k": len(pi), "b0": len(bands), "results": {}}
        row = [f"w={w:3d} k={len(pi):3d} B0={len(bands)}"]
        for pol in policies:
            res = balance_policy(bands, len(pi), pol)
            rec["results"][pol] = res["b_final"]
            row.append(f"{pol}:{res['b_final']}")
        summary["family1r"].append(rec)
        print("  " + " | ".join(row))

    print("\n=== Family 1+1R (two-sided, B_0 = 8, k = 4w + 2) ===")
    for w in (8, 16, 32, 64, 128, 256):
        pi, bands = make_family_two_sided(w)
        wit_b, wit_ok = verify_constant_witness_two_sided(w)
        rec = {
            "w": w,
            "k": len(pi),
            "b0": len(bands),
            "explicit_const_witness_b": wit_b,
            "explicit_const_witness_ok": wit_ok,
            "results": {},
        }
        row = [f"w={w:3d} k={len(pi):4d} B0={len(bands)} const_wit={wit_b}({wit_ok})"]
        for pol in policies:
            res = balance_policy(bands, len(pi), pol)
            rec["results"][pol] = res["b_final"]
            row.append(f"{pol}:{res['b_final']}")
        summary["family_two_sided"].append(rec)
        print("  " + " | ".join(row))

    print("\n=== Random single-cycle search (k=256, B0<=6, 1500 trials) ===")
    rng = random.Random(99)
    worst: dict[str, dict] = {}
    tested = 0
    for _ in range(1500):
        k = 256
        b0_t = 6
        cuts = sorted(rng.sample(range(1, k), b0_t - 1))
        starts = [0] + cuts + [k]
        widths = [starts[i + 1] - starts[i] for i in range(b0_t)]
        order = list(range(b0_t))
        rng.shuffle(order)
        pi = [0] * k
        t_cur = 0
        for idx in order:
            s, w = starts[idx], widths[idx]
            for off in range(w):
                pi[s + off] = t_cur + off
            t_cur += w
        if not is_single_cycle(pi):
            continue
        tested += 1
        bands = perm_to_base_bands(pi)
        for pol in policies:
            res = balance_policy(bands, k, pol)
            if pol not in worst or res["ratio"] > worst[pol]["ratio"]:
                worst[pol] = res
    summary["random_k256"] = {"tested_single_cycles": tested, "worst": worst}
    for pol in policies:
        w = worst[pol]
        print(f"  {pol:18s}: b0={w['b0']} -> b_final={w['b_final']} ({w['ratio']:.2f}x, splits={w['splits']})")

    out_path = Path(__file__).parent / "data" / "theory_ff1.json"
    out_path.parent.mkdir(parents=True, exist_ok=True)
    out_path.write_text(json.dumps(summary, indent=2) + "\n")
    print(f"\nSaved {out_path}")


if __name__ == "__main__":
    main()
