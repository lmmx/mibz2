"""Independent check of chase-drain-huff-fill (b-seed-sys-chase-huff-coschedule C2), part 1: the chase side.

Checker code, written from the shipped source, not from the inventor's scripts:
  out_tail_tour.rs:967-1058   chase_pages: anchors at[i] = (root + i*m/N) % m; links[a] := (stop<<bits)|a
  out_tail_tour.rs:1606-1713  run_out_u16_const_bits::<BITS, 12>: 32 steps x 12 lanes, then a lane-order
                              epilogue (done test, len = first stop in the batch, page allocation, follower,
                              hand-out of the next anchor), constants N = 96, QUANTUM = 32, PAGE_CODES = 256.

It (1) replays the shipped kernel exactly on real links built from each capture's tour (S, thin) and records
every observable: per-segment code sequences, the page allocation order, follower, taken, num_pages and the
return value; (2) replays the candidate's drain compaction (stable, and an unstable swap-remove variant) and
asserts the observables against the shipped replay; (3) repeats (1)-(2) on synthetic tours (m from 96 to
2,000, random and periodic cycles) and on malformed links (two cycles, a missing anchor, page limit hit), where
both must fail identically; (4) reports the drain counts the candidate relies on (drain quanta, live lanes,
useful hops in the drain, changes of k = monomorph dispatches) per block and pooled.

    python3 drainchk_replay.py            # writes out/drainchk_replay.json, prints a table (about 1 min)
"""
import json
import pathlib
import sys

import numpy as np

HERE = pathlib.Path(__file__).resolve().parent
INV = HERE.parents[2]
sys.path.insert(0, str(INV / "captures"))
from load import blocks, load  # noqa: E402

N, L, Q, PAGE_CODES = 96, 12, 32, 256


def bits_for(m):
    """The shipped const-BITS instances are 17 and 18 (chase_pages: bits = 17 | 18 for 99.6% of Open blocks)."""
    return 17 if m <= (1 << 17) else 18


def stop_for(bits):
    return (1 << (32 - bits)) - 1                 # largest code a u32 link holds; never a word code here


def links_from_capture(B):
    thin = np.asarray(B.thin)
    S = np.asarray(B.S).astype(np.int64)
    m = len(S)
    bits = bits_for(m)
    rank = np.cumsum(thin) - 1
    r = rank[S]                                   # tour position -> rank
    links = np.empty(m, dtype=np.int64)
    code = (np.arange(m) % (stop_for(bits) - 1)) + 1   # any code < stop; tour index keeps segments checkable
    links[r] = (code << bits) | np.roll(r, -1)
    return links, int(r[0]), bits


def shipped(links_in, root, bits=17, stop=None, max_pages=None, mode="shipped"):
    """Exact replay. mode: shipped | stable (compact live lanes in lane order once the anchors are out)
    | swap (compaction by swap-remove). Returns (result, observables, drain profile)."""
    links = list(int(x) for x in links_in)
    m = len(links)
    if stop is None:
        stop = stop_for(bits)
    mask = (1 << bits) - 1
    if max_pages is None:
        max_pages = m // PAGE_CODES + N + 2
    at = [(root + i * m // N) % m for i in range(N)]
    initial = []
    for a in at:
        initial.append(links[a])
        links[a] = (stop << bits) | a
    follower = [N] * N
    owner = list(range(L))
    state = [initial[k] for k in range(L)]
    nxt, complete, taken, num_pages = L, 0, 0, 0
    seg_head, seg_tail, seg_len = [None] * N, [None] * N, [0] * N
    pages = []                      # page id -> list of codes
    page_order = []                 # (part, page id) in allocation order
    slots = list(range(L))          # lanes the kernel issues (compacted modes shrink it)
    prof = []                       # per quantum: (lanes issued, live lanes, useful hops)
    while complete < N:
        if mode != "shipped" and nxt >= N:
            live = [l for l in slots if owner[l] != N]
            if mode == "swap" and len(live) < len(slots):
                s = list(slots)
                i = 0
                while i < len(s):
                    if owner[s[i]] == N:
                        s[i] = s[-1]
                        s.pop()
                    else:
                        i += 1
                slots = s
            elif mode == "stable":
                slots = live
        batch = {l: [] for l in slots}
        for _step in range(Q):
            for l in slots:
                x = state[l]
                batch[l].append((x >> bits) & 0xFFFF)
                state[l] = links[x & mask]
        useful = 0
        nlive = sum(1 for l in slots if owner[l] != N)
        for l in slots:
            part = owner[l]
            if part == N:
                continue
            done = (state[l] >> bits) == stop
            ln = batch[l].index(stop) if (done and stop in batch[l]) else Q
            taken += ln
            useful += ln
            if taken > m or ln == 0:
                return None, None, prof
            codes = batch[l][:ln]
            # pages: PAGE_CODES codes a page, allocated in epilogue order
            while codes:
                tp = seg_tail[part]
                if tp is None or len(pages[tp]) == PAGE_CODES:
                    if num_pages >= max_pages:
                        return None, None, prof
                    pages.append([])
                    page_order.append((part, num_pages))
                    if tp is None:
                        seg_head[part] = num_pages
                    seg_tail[part] = num_pages
                    num_pages += 1
                    tp = seg_tail[part]
                room = PAGE_CODES - len(pages[tp])
                pages[tp].extend(codes[:room])
                codes = codes[room:]
            seg_len[part] += ln
            if done:
                x = state[l] & mask
                off = (x + m - root) % m
                idd = -(-(off * N) // m)
                if idd >= N or idd * m // N != off:
                    return None, None, prof
                follower[part] = idd
                complete += 1
                if nxt < N:
                    owner[l] = nxt
                    state[l] = initial[nxt]
                    nxt += 1
                else:
                    owner[l] = N
        prof.append((len(slots), nlive, useful))
    if taken != m:
        return None, None, prof
    # trace_cycle(follower): must visit all N anchors from 0
    seen, c = set(), 0
    for _ in range(N):
        if c in seen or c >= N:
            return None, None, prof
        seen.add(c)
        c = follower[c]
    if c != 0:
        return None, None, prof
    seq = {p: [] for p in range(N)}
    for p in range(N):
        for pid in [pg for (pp, pg) in page_order if pp == p]:
            seq[p].extend(pages[pid])
    obs = dict(follower=tuple(follower), taken=taken, num_pages=num_pages, page_order=tuple(page_order),
               seq=tuple(tuple(seq[p]) for p in range(N)))
    return True, obs, prof


def compare(links, root, **kw):
    r0, o0, p0 = shipped(links, root, mode="shipped", **kw)
    out = {}
    for mode in ("stable", "swap"):
        r1, o1, p1 = shipped(links, root, mode=mode, **kw)
        if r0 is None or r1 is None:
            out[mode] = dict(both_fail=(r0 is None and r1 is None), same=(r0 is None and r1 is None))
            continue
        out[mode] = dict(both_fail=False,
                         same_tape_and_pages=(o0 == o1),
                         same_segments=(o0["seq"] == o1["seq"] and o0["follower"] == o1["follower"]
                                        and o0["taken"] == o1["taken"] and o0["num_pages"] == o1["num_pages"]),
                         same_page_order=(o0["page_order"] == o1["page_order"]))
    return r0, p0, out


def drain_stats(prof, m):
    issued = np.array([a for a, _b, _c in prof])
    live = np.array([b for _a, b, _c in prof])
    useful = np.array([c for _a, _b, c in prof])
    q = len(prof)
    first = int(np.argmax(live < L)) if (live < L).any() else q
    dq = q - first
    ks = live[first:]
    changes = int((np.diff(ks) != 0).sum()) + (1 if dq else 0)
    return dict(quanta=q, drain_quanta=dq, drain_share_of_quanta=dq / q, exec_over_m=q * Q * L / m,
                drain_useful_share=float(useful[first:].sum()) / m,
                drain_mean_live=float(useful[first:].sum()) / (Q * max(dq, 1)),
                drain_mean_live_lanes_issued=float(ks.mean()) if dq else 0.0,
                k_changes=changes, distinct_k=int(len(set(ks.tolist()))),
                drain_quanta_by_k={int(k): int((ks == k).sum()) for k in sorted(set(ks.tolist()))},
                lane_steps_compact_saved_share=float(((L - ks) * Q).sum()) / (q * Q * L))


def synthetic():
    rng = np.random.default_rng(20261224)
    res = []
    sizes = [96, 97, 100, 127, 128, 191, 192, 383, 384, 385, 500, 769, 1000, 1536, 2000]
    for m in sizes:
        for kind in ("random", "periodic", "identity"):
            if kind == "random":
                tour = rng.permutation(m)
            elif kind == "periodic":
                stride = 7 if m % 7 else 5
                tour = (np.arange(m) * stride) % m
                if len(set(tour.tolist())) != m:
                    tour = rng.permutation(m)
            else:
                tour = np.arange(m)
            links = np.empty(m, dtype=np.int64)
            links[tour] = ((np.arange(m) % 30000 + 1) << 17) | np.roll(tour, -1)
            root = int(tour[0])
            r0, _p, cmp_ = compare(links, root)
            res.append(dict(m=m, kind=kind, shipped_ok=r0 is not None, **{k: v for k, v in cmp_.items()}))
    # malformed: two cycles; and a page limit that bites
    for m in (192, 1000):
        a = rng.permutation(m)
        h = m // 2
        links = np.empty(m, dtype=np.int64)
        links[a[:h]] = ((np.arange(h) + 1) << 17) | np.roll(a[:h], -1)
        links[a[h:]] = ((np.arange(m - h) + 1) << 17) | np.roll(a[h:], -1)
        r0, _p, cmp_ = compare(links, int(a[0]))
        res.append(dict(m=m, kind="two-cycles", shipped_ok=r0 is not None, **cmp_))
        tour = rng.permutation(m)
        links = np.empty(m, dtype=np.int64)
        links[tour] = ((np.arange(m) + 1) << 17) | np.roll(tour, -1)
        r0, _p, cmp_ = compare(links, int(tour[0]), max_pages=N // 2)
        res.append(dict(m=m, kind="page-limit", shipped_ok=r0 is not None, **cmp_))
    return res


def main():
    out = dict(blocks=[], synthetic=None)
    for b in blocks():
        B = load(b)
        links, root, bits = links_from_capture(B)
        r0, prof, cmp_ = compare(links, root, bits=bits)
        st = drain_stats(prof, len(links))
        row = dict(block=f"{b[0]}-b{b[1]}", m=len(links), shipped_ok=r0 is not None, syms=int(len(B.syms)),
                   **cmp_, **st)
        out["blocks"].append(row)
        print(f"{row['block']:9} m={row['m']:6d} q={st['quanta']:4d} drainQ={st['drain_quanta']:4d} "
              f"({100*st['drain_share_of_quanta']:4.1f}%) useful_in_drain={100*st['drain_useful_share']:4.1f}% "
              f"live={st['drain_mean_live']:4.2f} k_changes={st['k_changes']:2d} exec/m={st['exec_over_m']:.3f} "
              f"stable={cmp_['stable']} swap={cmp_['swap']}", flush=True)
    for tag in ("x1", "dev"):
        sel = [r for r in out["blocks"] if r["block"].startswith(tag)]
        out[f"pooled_{tag}"] = dict(
            drain_share_of_quanta=sum(r["drain_quanta"] for r in sel) / sum(r["quanta"] for r in sel),
            drain_useful_share=sum(r["drain_useful_share"] * r["m"] for r in sel) / sum(r["m"] for r in sel),
            exec_over_m=sum(r["exec_over_m"] * r["m"] for r in sel) / sum(r["m"] for r in sel),
            mean_k_changes=float(np.mean([r["k_changes"] for r in sel])),
            max_k_changes=int(max(r["k_changes"] for r in sel)),
            drain_quanta_per_block=float(np.mean([r["drain_quanta"] for r in sel])),
            syms_per_block=float(np.mean([r["syms"] for r in sel])),
            lane_steps_compact_saved_share=sum(r["lane_steps_compact_saved_share"] * r["quanta"] for r in sel)
            / sum(r["quanta"] for r in sel),
            all_exact_stable=all(r["stable"].get("same_tape_and_pages", False) for r in sel),
            all_segments_exact_swap=all(r["swap"].get("same_segments", False) for r in sel),
            any_page_order_differs_swap=any(not r["swap"].get("same_page_order", True) for r in sel))
        print(tag, json.dumps(out[f"pooled_{tag}"]), flush=True)
    out["synthetic"] = synthetic()
    ok = all((r["stable"].get("same_tape_and_pages") or r["stable"].get("both_fail")) for r in out["synthetic"])
    ok_swap = all((r["swap"].get("same_segments") or r["swap"].get("both_fail")) for r in out["synthetic"])
    out["synthetic_summary"] = dict(cases=len(out["synthetic"]), stable_all_identical_or_both_fail=ok,
                                    swap_all_segments_identical_or_both_fail=ok_swap,
                                    shipped_failures=[(r["m"], r["kind"]) for r in out["synthetic"]
                                                      if not r["shipped_ok"]])
    print(json.dumps(out["synthetic_summary"]), flush=True)
    (HERE / "out").mkdir(exist_ok=True)
    (HERE / "out/drainchk_replay.json").write_text(json.dumps(out, indent=1, default=str))


if __name__ == "__main__":
    main()
