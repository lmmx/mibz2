"""T19 (journal 2026-12-08 routing-and-spelling, 18:01Z): regular points and reduction, band level.

Input: run records from extract_runs.cpp ("B window block n primary r", then r lines "symbol len" in L order).
Bands are the runs of L: top = start in L, bottom = start in F (stable sort by symbol), width = run length.

Per block:
  * static regular cuts: interior cuts i | i+1 (L order) with bottom_i + w_i = bottom_{i+1}, i.e. tau(i) = i in the
    16:52Z notation (the two runs are adjacent in F as well, so the cut is not a discontinuity of LF); d_red = r - #.
  * the T12 schedule (binary_family_check.disjoint_rounds, made incremental): each round takes every free corner with
    disjoint participants in corner order (Proposition 4: free iff the landing is in the footprint; re-checked before
    each application); if no corner is free, every corner largest-cell first with disjoint participants (paid).
    Reported: R (rounds), F0 (synchronous rounds of the initial free closure, before the first paid round), S (moves),
    U (paid moves), P (paid rounds), the longest carry (consecutive free moves at the corner slid by the previous free
    move: a free move at c slides it to c - min(w_a, w_b)) and, after every round, the number of regular cuts of the
    current induced exchange (adjacent in both the top and the bottom order).
  * the same schedule on three exchanges with the same LF:
      orig  the runs of L (non-reduced; what the builder induces),
      sred  statically reduced: regular pairs merged once at the start (the reduced exchange of T19),
      dred  dynamically reduced: regular pairs merged after every round as well (Zorich-style re-reduction).
  * checks: LF is a single cycle; the static count equals the strata census (wikidata_strata.csv zero orders 0);
    orig and sred finish at one band with S - U = r2 - 1 (Theorem 2, r2 - 1 = |T u B| of that exchange).

    python3 t19_bands.py RUNS.txt [--jobs 4] > t19_bands.csv
"""

import heapq
import sys
from multiprocessing import Pool


def read_blocks(path):
    blocks = []
    with open(path) as fh:
        head = None
        for line in fh:
            if line.startswith("B "):
                _, win, blk, n, prim, r = line.split()
                head = [win.rsplit("/", 1)[-1], int(blk), int(n), int(prim), int(r), []]
                blocks.append(head)
            else:
                s, w = line.split()
                head[5].append((int(s), int(w)))
    return blocks


def bands_of_runs(runs):
    T, B, W = [], [0] * len(runs), []
    row = 0
    for s, w in runs:
        T.append(row)
        W.append(w)
        row += w
    order = sorted(range(len(runs)), key=lambda i: (runs[i][0], i))
    row = 0
    for i in order:
        B[i] = row
        row += W[i]
    return T, B, W, row


def single_cycle(T, B, W, n):
    lf = [0] * n
    for t, b, w in zip(T, B, W):
        lf[t : t + w] = range(b, b + w)
    x = lf[0]
    k = 1
    while x:
        x = lf[x]
        k += 1
    return k == n


def cuts_r2(T, B, W, n):
    """r2 - 1 = |T u B| over interior cuts, for the exchange given by the bands."""
    top = {t + w for t, w in zip(T, W)} - {n}
    bot = {b + w for b, w in zip(B, W)} - {n}
    return len(top | bot), len(top & bot)


def merge_regular(T, B, W):
    """Collapse coordinates (both tilings cover the same live rows) and merge chains of regular pairs."""
    ids = sorted(range(len(T)), key=lambda i: T[i])
    bids = sorted(range(len(T)), key=lambda i: B[i])
    nt, nb = {}, {}
    row = 0
    for i in ids:
        nt[i] = row
        row += W[i]
    row = 0
    for i in bids:
        nb[i] = row
        row += W[i]
    T2, B2, W2 = [], [], []
    merged = 0
    for i in ids:
        if T2 and nt[i] == T2[-1] + W2[-1] and nb[i] == B2[-1] + W2[-1]:
            W2[-1] += W[i]
            merged += 1
        else:
            T2.append(nt[i])
            B2.append(nb[i])
            W2.append(W[i])
    return T2, B2, W2, merged


class Ex:
    def __init__(self, T, B, W):
        self.T = dict(enumerate(T))
        self.B = dict(enumerate(B))
        self.W = dict(enumerate(W))
        self.te = {t + w: i for i, (t, w) in enumerate(zip(T, W))}
        self.be = {b + w: i for i, (b, w) in enumerate(zip(B, W))}
        self.corners = {c for c in self.te if c in self.be and self.te[c] != self.be[c]}
        self.touched = set(self.corners)
        self.land = {}
        self.land_inv = {}
        self.freeset = set()
        self.heap = []
        self.refresh()

    def _touch(self, c):
        self.touched.add(c)
        if c in self.te and c in self.be and self.te[c] != self.be[c]:
            self.corners.add(c)
        else:
            self.corners.discard(c)

    def refresh(self):
        """Re-derive the free set and the largest-cell heap from the positions touched since the last refresh.
        A corner's status depends on its two bands (both ends are touched when they change) and on whether its
        landing is in the footprint (membership changes only at touched positions), so the dirty corners are the
        touched ones and those whose landing is a touched position (Proposition 4)."""
        dirty = set(self.touched)
        for p in self.touched:
            dirty |= self.land_inv.get(p, set())
        self.touched = set()
        for c in dirty:
            old = self.land.pop(c, None)
            if old is not None:
                s = self.land_inv[old]
                s.discard(c)
                if not s:
                    del self.land_inv[old]
            self.freeset.discard(c)
            if c in self.corners:
                a, b = self.te[c], self.be[c]
                p = self.landing(a, b)
                if p is not None:
                    self.land[c] = p
                    self.land_inv.setdefault(p, set()).add(c)
                if p is None or p in self.te or p in self.be:
                    self.freeset.add(c)
                heapq.heappush(self.heap, (-min(self.W[a], self.W[b]), -c, a, b))

    def largest(self):
        while self.heap:
            w, nc, a, b = self.heap[0]
            c = -nc
            if (
                c in self.corners
                and self.te[c] == a
                and self.be[c] == b
                and -w == min(self.W[a], self.W[b])
            ):
                return c
            heapq.heappop(self.heap)
        return None

    def _set(self, d, c, i):
        d[c] = i
        self._touch(c)

    def _del(self, d, c):
        del d[c]
        self._touch(c)

    def move_at(self, c):
        return self.te[c], self.be[c]

    def landing(self, a, b):
        wa, wb = self.W[a], self.W[b]
        if wa > wb:
            return self.B[a] + wa - wb
        if wb > wa:
            return self.T[b] + wb - wa
        return None

    def free(self, a, b):
        p = self.landing(a, b)
        return p is None or p in self.te or p in self.be

    def step(self, a, b):
        """Right-handed Rauzy move at the corner c = top end of a = bottom end of b (rauzy_lane_packet_check.step).
        A landing reads the wider band's other tile, so both ends of both participants are dirty afterwards."""
        slid = self._step(a, b)
        for i in (a, b):
            if i in self.T:
                self.touched.add(self.T[i] + self.W[i])
                self.touched.add(self.B[i] + self.W[i])
        return slid

    def _step(self, a, b):
        wa, wb = self.W[a], self.W[b]
        c = self.T[a] + wa
        assert c == self.B[b] + wb
        if wa > wb:
            # a shrinks in both tilings; b re-seats at the right end of a's old bottom tile
            p = self.B[a] + wa - wb
            self._del(self.te, c)
            self._del(self.be, c)
            self._del(self.be, p + wb)
            self.W[a] = wa - wb
            self._set(self.te, c - wb, a)
            self._set(self.be, p, a)
            self.B[b] = p
            self._set(self.be, p + wb, b)
            return c - wb
        if wb > wa:
            # b shrinks in both tilings; a re-seats at the right end of b's old top tile
            p = self.T[b] + wb - wa
            self._del(self.be, c)
            self._del(self.te, c)
            self._del(self.te, p + wa)
            self.W[b] = wb - wa
            self._set(self.be, c - wa, b)
            self._set(self.te, p, b)
            self.T[a] = p
            self._set(self.te, p + wa, a)
            return c - wa
        # tie: a is deleted, b takes a's bottom
        self._del(self.te, c)
        self._del(self.be, c)
        del self.T[a], self.W[a]
        oldb = self.B.pop(a)
        self._del(self.be, oldb + wa)
        self.B[b] = oldb
        self._set(self.be, oldb + wb, b)
        return None

    def regular(self):
        ids = sorted(self.T, key=self.T.get)
        bids = sorted(self.B, key=self.B.get)
        nt = {ids[k]: ids[k + 1] for k in range(len(ids) - 1)}
        nb = {bids[k]: bids[k + 1] for k in range(len(bids) - 1)}
        return sum(1 for i, j in nt.items() if nb.get(i) == j)

    def arrays(self):
        ks = list(self.T)
        return [self.T[k] for k in ks], [self.B[k] for k in ks], [self.W[k] for k in ks]


def schedule(T, B, W, dynamic=False, trace=False, single=False, power=False):
    ex = Ex(T, B, W)
    R = S = U = P = Z = 0
    F0 = None
    carry = {}
    longest = 0
    reg_trace = []
    merged = 0
    while ex.corners:
        free = sorted(ex.freeset)
        used = set()
        paid_round = not free
        if paid_round:
            if F0 is None:
                F0 = R
            if single:
                pool = [ex.largest()]
            else:
                pool = sorted(ex.corners, key=lambda c: (-min(ex.W[ex.te[c]], ex.W[ex.be[c]]), c))
        else:
            pool = free
        batch = []
        for c in pool:
            a, b = ex.move_at(c)
            if a in used or b in used:
                continue
            used.add(a)
            used.add(b)
            batch.append(c)
        newcarry = {}
        for c in batch:
            if c not in ex.corners:
                continue
            a, b = ex.move_at(c)
            isfree = ex.free(a, b)
            if not paid_round and not isfree:
                continue
            k = carry.pop(c, 0) + 1 if isfree else 0
            if isfree:
                longest = max(longest, k)
            U += not isfree
            S += 1
            Z += 1
            slid = ex.step(a, b)
            # power rule (Zorich acceleration): the same pair met again at the slid corner, in the same round
            while (
                power
                and slid is not None
                and slid in ex.corners
                and ex.move_at(slid) == (a, b)
                and (paid_round or ex.free(a, b))
            ):
                again = ex.free(a, b)
                U += not again
                S += 1
                if again:
                    k += 1
                    longest = max(longest, k)
                slid = ex.step(a, b)
            if slid is not None:
                newcarry[slid] = k
        carry.update(newcarry)
        ex.refresh()
        P += paid_round
        R += 1
        if trace and R % trace == 0:
            reg_trace.append(ex.regular())
        if dynamic and len(ex.T) > 1 and ex.regular():
            ids = sorted(ex.T, key=ex.T.get)
            old_to_new = {}
            row = 0
            for i in ids:
                row += ex.W[i]
                old_to_new[ex.T[i] + ex.W[i]] = row
            T2, B2, W2, m = merge_regular(*ex.arrays())
            merged += m
            ex = Ex(T2, B2, W2)
            carry = {
                old_to_new[c]: v
                for c, v in carry.items()
                if c in old_to_new and old_to_new[c] in ex.corners
            }
    if F0 is None:
        F0 = R
    return dict(
        R=R,
        F0=F0,
        S=S,
        U=U,
        P=P,
        Z=Z,
        carry=longest,
        left=len(ex.T),
        merged=merged,
        reg_max=max(reg_trace, default=0),
        reg_rounds=sum(1 for x in reg_trace if x),
        reg_samples=len(reg_trace),
        reg_mean=round(sum(reg_trace) / max(1, len(reg_trace)), 1),
    )


VARIANTS = [
    (ex, sch, pw)
    for ex in ("orig", "sred", "dred")
    for sch in ("batch", "single")
    for pw in ("elem", "pow")
]
KEYS = ("R", "F0", "S", "U", "P", "Z", "carry")
STRIDE = 8  # the regular-cut trace samples every 8th round


def one(job):
    block, full = job
    win, blk, n, prim, r, runs = block
    T, B, W, n2 = bands_of_runs(runs)
    assert n2 == n and len(T) == r
    assert single_cycle(T, B, W, n)
    reg0 = sum(1 for i in range(r - 1) if B[i] + W[i] == B[i + 1])
    r2m1, z0 = cuts_r2(T, B, W, n)
    Tr, Br, Wr, m = merge_regular(T, B, W)
    assert m == reg0 and len(Tr) == r - reg0
    r2m1_red, z0_red = cuts_r2(Tr, Br, Wr, n)
    q = len({s for s, _ in runs})
    out = {}
    for ex, sch, pw in VARIANTS:
        kw = dict(single=sch == "single", power=pw == "pow")
        if ex == "orig":
            v = schedule(T, B, W, trace=STRIDE if (pw, sch) == ("elem", "batch") else 0, **kw)
        elif ex == "sred":
            v = schedule(Tr, Br, Wr, **kw) if reg0 else dict(out[("orig", sch, pw)])
        elif full and sch == "batch":
            v = schedule(T, B, W, dynamic=True, **kw)
        else:
            out[(ex, sch, pw)] = None
            continue
        assert v["left"] == 1
        if ex != "dred":
            assert v["S"] - v["U"] == (r2m1 if ex == "orig" else r2m1_red)
        out[(ex, sch, pw)] = v
    row = [win, blk, n, r, q, reg0, r - reg0, r2m1, r2m1_red, z0, z0_red]
    for key in VARIANTS:
        row += [out[key][k] if out[key] else "" for k in KEYS]
    o = out[("orig", "batch", "elem")]
    row += [o["reg_max"], o["reg_rounds"], o["reg_samples"], o["reg_mean"]]
    d = out[("dred", "batch", "elem")]
    row += [d["merged"] if d else ""]
    return row


COLS = ",".join(
    ["window,block,n,r,q,regular0,d_red,r2m1,r2m1_red,z0,z0_red"]
    + [f"{e}_{s}_{p}_{k}" for e, s, p in VARIANTS for k in KEYS]
    + [f"orig_batch_regular_{k}" for k in ("max", "rounds", "samples", "mean")]
    + ["dred_batch_merged"]
)


def sample(blocks):
    """Two blocks per window (its first and its median large block) and every block with a static regular cut."""
    by = {}
    for b in blocks:
        by.setdefault(b[0], []).append(b)
    keep = set()
    for bs in by.values():
        keep.add(id(bs[0]))
        keep.add(id(bs[len(bs) // 2]))
    return keep


if __name__ == "__main__":
    jobs = int(sys.argv[sys.argv.index("--jobs") + 1]) if "--jobs" in sys.argv else 4
    blocks = read_blocks(sys.argv[1])
    if "--only" in sys.argv:
        k = int(sys.argv[sys.argv.index("--only") + 1])
        blocks = blocks[:k]
    keep = sample(blocks)
    work = [(b, id(b) in keep or "--full" in sys.argv) for b in blocks]
    # the sample's runs, and the static regular blocks, carry the dynamic-reduction variants
    for k, (b, f) in enumerate(work):
        T, B, W, _ = bands_of_runs(b[5])
        if any(B[i] + W[i] == B[i + 1] for i in range(len(T) - 1)):
            work[k] = (b, True)
    print(COLS, flush=True)
    with Pool(jobs) as pool:
        for row in pool.imap(one, work):
            print(",".join(map(str, row)), flush=True)
