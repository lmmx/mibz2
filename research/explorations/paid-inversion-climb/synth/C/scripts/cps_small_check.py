#!/usr/bin/env python3
"""cps_small_check.py: exhaustive exactness check of source-pushed jump links on #4010's small-block suite
(b-seed-sys-copy-phrase-spell, climb C/b).

For every block of the exhaustive small suite (synth/tools.py T._small(), 4,476 blocks) it walks the reference
Links (holes.py `chase`: r = mark[1]; (r, w) = link[r]; stop at n bytes or len(link) hops) with jump links
pushed online by the walking lane, for every displacement delta != 0 with 0 <= x + delta < m (the most
permissive probe set, PA without the 16-rank cap) and the smallest run length K = 2, and checks that the
emitted words, with every COPY expanded into its source run's words, spell exactly env["Output"].
Two orders: (a) one lane from mark[1] (text order); (b) for single-cycle blocks with m >= 4, two to four lanes
started at row-space anchors (root + i*m/A) % m, interleaved one step at a time, each stopping at the next
anchor, segments stitched in tour order (the shipped chase's anchor semantics, out_tail_tour.rs:967-1055).
A copy that would cross the reference's m-hop cap (multi-cycle, malformed blocks) emits only its first
(m - hops) words and stops: the original link of the jump row is overwritten, so a cap inside a copy must be
honoured by truncating the copy, not by walking. The twin relation tested is the reference's: link[x + d] == (link[x].succ + d, same word). Production's packed
test also requires equal code ids, which only removes jumps, so exactness here covers it.

Usage (from /home/user/mibz2): python3 research/explorations/paid-inversion-climb/synth/C/scripts/cps_small_check.py
"""
import sys
from pathlib import Path

HERE = Path(__file__).resolve()
sys.path.insert(0, str(HERE.parents[2]))
import tools as T  # noqa: E402


def twin(link, x, d, jump, anchors):
    y = x + d
    m = len(link)
    if y < 0 or y >= m or y in jump or x in jump or y in anchors:
        return False
    return link[y][1] == link[x][1] and link[y][0] == link[x][0] + d


def walk_text(link, start, n, K=2):
    """one lane in text order with online pushes; returns the expanded word list and stats."""
    m = len(link)
    jump = {}
    runs = {}
    out, got, hops, r = [], 0, 0, start
    taken = 0
    deltas = [d for d in range(-m + 1, m) if d]
    while got < n and hops < m:
        if r in jump:
            k, resume, src = jump[r]
            j = min(k, m - hops)  # a copy that crosses the m-hop cap emits only its first m - hops words
            for x in src[:j]:
                out.append(link[x][1])
                got += len(link[x][1])
            taken += 1
            hops += j
            if j < k:
                break
            for d in list(runs):
                b0, kk, s = runs.pop(d)
                if kk >= K:
                    jump.setdefault(b0, (kk, r + d, tuple(s)))
            r = resume
            continue
        live = [d for d in deltas if twin(link, r, d, jump, ())]
        for d in list(runs):
            if d not in live:
                b0, kk, s = runs.pop(d)
                if kk >= K:
                    jump.setdefault(b0, (kk, r + d, tuple(s)))
        for d in live:
            if d in runs:
                runs[d][1] += 1
                runs[d][2].append(r)
            else:
                runs[d] = [r + d, 1, [r]]
        nxt, w = link[r]
        out.append(w)
        got += len(w)
        hops += 1
        r = nxt
    return out, taken


def single_cycle(link, start):
    seen, r = set(), start
    for _ in range(len(link)):
        if r in seen:
            return False
        seen.add(r)
        r = link[r][0]
    return r == start and len(seen) == len(link)


def walk_lanes(link, root, A, K=2):
    """A lanes from row-space anchors, interleaved a step at a time; returns words in tour order from root."""
    m = len(link)
    at = sorted({(root + i * m // A) % m for i in range(A)})
    anchors = set(at)
    jump = {}
    seg = {a: [] for a in at}
    runs = {a: {} for a in at}
    cur = {a: a for a in at}
    first = {a: True for a in at}
    live_lanes = list(at)
    taken = 0
    while live_lanes:
        for a in list(live_lanes):
            x = cur[a]
            if not first[a] and x in anchors:
                for d in list(runs[a]):
                    b0, kk, s = runs[a].pop(d)
                    if kk >= K:
                        jump.setdefault(b0, (kk, x + d, tuple(s)))
                live_lanes.remove(a)
                continue
            first[a] = False
            if x in jump:
                k, resume, src = jump[x]
                seg[a].append(["C", src])
                taken += 1
                for d in list(runs[a]):
                    b0, kk, s = runs[a].pop(d)
                    if kk >= K:
                        jump.setdefault(b0, (kk, x + d, tuple(s)))
                cur[a] = resume
                continue
            live = [d for d in range(-m + 1, m) if d and twin(link, x, d, jump, anchors - {x})]
            for d in list(runs[a]):
                if d not in live:
                    b0, kk, s = runs[a].pop(d)
                    if kk >= K:
                        jump.setdefault(b0, (kk, x + d, tuple(s)))
            for d in live:
                if d in runs[a]:
                    runs[a][d][1] += 1
                    runs[a][d][2].append(x)
                else:
                    runs[a][d] = [x + d, 1, [x]]
            seg[a].append(link[x][1])
            cur[a] = link[x][0]
    # stitch segments in tour order from root
    order, r = [], root
    pos = {}
    seen, k = set(), root
    for i in range(m):
        pos[k] = i
        k = link[k][0]
    words = []
    for a in sorted(at, key=lambda a: (pos[a] - pos[root]) % m):
        for it in seg[a]:
            if isinstance(it, list):
                words.extend(link[x][1] for x in it[1])
            else:
                words.append(it)
    return words, taken


def main():
    bad_text = bad_lanes = blocks = lane_blocks = taken_text = taken_lanes = 0
    for env, b in T._small():
        link, mark, n = env["Links"]
        link = [(s, tuple(w)) for s, w in link]
        want = tuple(env["Output"])
        words, tk = walk_text(link, mark[1], n)
        got = tuple(c for w in words for c in w)[:n]
        blocks += 1
        taken_text += tk
        if got != want:
            bad_text += 1
            if bad_text <= 3:
                print("MISMATCH text", b.name, got, want)
        m = len(link)
        if m >= 4 and single_cycle(link, mark[1]):
            for A in (2, 3, 4):
                words, tk = walk_lanes(link, mark[1], A)
                got = tuple(c for w in words for c in w)[:n]
                lane_blocks += 1
                taken_lanes += tk
                if got != want:
                    bad_lanes += 1
                    if bad_lanes <= 3:
                        print("MISMATCH lanes", A, b.name, got, want)
    print(f"small suite: {blocks} blocks, text-order mismatches {bad_text} (jumps taken {taken_text}); "
          f"multi-lane cases {lane_blocks} (A = 2, 3, 4 on single-cycle blocks with m >= 4), mismatches {bad_lanes} "
          f"(jumps taken {taken_lanes})")


if __name__ == "__main__":
    main()
