"""T3/T4 census: an L-lane free-first Rauzy schedule on recorded blocks, and its cold letter reads.

The exchange is the induction record's own (`data/induction-records`, irec/1): letters 0..r-1 in
top order with widths l_lam, bottom order l_bottom. Moves are right-handed Rauzy steps at any
coincidence, in fixed coordinates (as `rauzy_lane_packet_check.py`): at a corner c, A is the band
whose top ends at c and B the band whose image ends at c; the narrower is re-seated flush right in
the wider one's tile. A move is free when it is a tie or its landing is already a top or bottom end.

Policies (every one is checked: steps - paid == r2 - 1, Theorem 2 of the 17:01Z entry, and the
induction ends on one band):
  sweep          one lane, always the rightmost corner (the shipped right-end order; its step count
                 must equal the record's).
  ff1            one lane, free-first by the exact wake rule, largest ready paid cell at quiescence.
  G<L>           L lanes in lockstep ticks. A lane keeps its own queue: its segment's continuation
                 corner first, then corners its own moves woke; then it steals from the shared
                 pool. Paid moves only at global quiescence, one a tick (largest cell).
  P<L>           as G<L>, but a lane that finds nothing free pays itself: the largest ready paid
                 cell disjoint from the tick's other moves.
Within a tick the moves are chosen from the tick-start state and are pairwise letter-disjoint, so
they commute and their sequential application is the simultaneous one.

Cold reads (T4): a step touches its two letters {A, B}. A touch is cold at depth k when the lane
did not touch that letter in its own last k steps. Cold touches are split into
  first   the letter's first touch by any lane (compulsory for every schedule),
  own     last touched by this lane, more than k steps ago,
  foreign last touched by another lane.

    python3 lane_cold_read_census.py DIR/*.irec.xz [--lanes 4,8] [--json OUT]
"""
import argparse
import collections
import heapq
import json
import os
import sys
import time

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "..", "bench"))
import irec  # noqa: E402

KS = (1, 4, 16)


class Exchange:
    def __init__(self, widths, bottom_order):
        r = len(widths)
        self.top = [0] * r
        self.bot = [0] * r
        self.wid = list(widths)
        x = 0
        for i in range(r):
            self.top[i] = x
            x += widths[i]
        self.n = x
        x = 0
        for i in bottom_order:
            self.bot[i] = x
            x += widths[i]
        assert x == self.n
        self.topend = {self.top[i] + widths[i]: i for i in range(r)}
        self.botend = {self.bot[i] + widths[i]: i for i in range(r)}
        self.alive = r
        self.r = r
        self.tests = 0

    def move_at(self, c):
        a = self.topend.get(c)
        b = self.botend.get(c)
        if a is None or b is None or a == b:
            return None
        return a, b

    def landing(self, a, b):
        wa, wb = self.wid[a], self.wid[b]
        if wa > wb:
            return self.bot[a] + wa - wb
        if wb > wa:
            return self.top[b] + wb - wa
        return None

    def in_fp(self, p):
        return p in self.topend or p in self.botend

    def status(self, c):
        """(move, free, cell width, landing) or None when c is no corner"""
        self.tests += 1
        m = self.move_at(c)
        if m is None:
            return None
        a, b = m
        p = self.landing(a, b)
        return m, (p is None or self.in_fp(p)), min(self.wid[a], self.wid[b]), p

    def apply(self, a, b):
        """Apply the move (A=a on top, B=b on the bottom). Returns (paid, footprint points
        added, points removed, surviving participants)."""
        wa, wb = self.wid[a], self.wid[b]
        c = self.top[a] + wa
        assert self.bot[b] + wb == c
        p = self.landing(a, b)
        paid = p is not None and not self.in_fp(p)
        before = {c}
        for x in (a, b):
            before.add(self.top[x] + self.wid[x])
            before.add(self.bot[x] + self.wid[x])
        del self.topend[self.top[a] + wa]
        del self.botend[self.bot[a] + wa]
        if self.top[b] + wb in self.topend and self.topend[self.top[b] + wb] == b:
            del self.topend[self.top[b] + wb]
        del self.botend[c]
        if wa > wb:
            self.wid[a] = wa - wb
            self.bot[b] = p
            surv = (a, b)
        elif wb > wa:
            self.wid[b] = wb - wa
            self.top[a] = p
            surv = (a, b)
        else:
            self.wid[a] = 0
            self.bot[b] = self.bot[a]
            self.alive -= 1
            surv = (b,)
        for x in surv:
            self.topend[self.top[x] + self.wid[x]] = x
            self.botend[self.bot[x] + self.wid[x]] = x
        after = set()
        for x in surv:
            after.add(self.top[x] + self.wid[x])
            after.add(self.bot[x] + self.wid[x])
        added = {q for q in after if q not in before}
        removed = {q for q in before if q not in after and not self.in_fp(q)}
        added = {q for q in added if self.in_fp(q)}
        return paid, added, removed, surv

    def ends_of(self, x):
        return (self.top[x] + self.wid[x], self.bot[x] + self.wid[x])


def r2_of(widths, bottom_order):
    """r2 - 1 = |T u B| - 1 over interior cuts, i.e. 2(r-1) - |T n B| + ... computed directly"""
    x, tops = 0, set()
    for w in widths[:-1]:
        x += w
        tops.add(x)
    x, bots = 0, set()
    for i in bottom_order[:-1]:
        x += widths[i]
        bots.add(x)
    return len(tops | bots) + 1


class Lane:
    __slots__ = ("hist", "recent", "steps", "queue", "cur")

    def __init__(self):
        self.hist = collections.deque()  # letters of the last max(KS) steps, a tuple a step
        self.recent = {}  # letter -> index of this lane's last step touching it
        self.steps = 0
        self.queue = collections.deque()  # own woken corners
        self.cur = None  # continuation corner of the segment this lane is in


class Census:
    def __init__(self, L):
        self.L = L
        self.last_owner = {}
        self.cold = {k: collections.Counter() for k in KS}
        self.steps_with_cold = {k: 0 for k in KS}
        self.steps = 0
        self.paid = 0
        self.ticks = 0
        self.segment_changes = 0  # a lane's step not at its previous step's continuation corner
        self.core_last = {}  # letter -> tick of its last touch by any lane
        self.core_cold = {k: 0 for k in KS}
        self.wake_tests = 0
        self.jump_cold = {k: 0 for k in KS}  # cold touches at a step that changed segment
        self.tick = 0

    def touch(self, lane_id, lane, letters, jump=False):
        self.steps += 1
        idx = lane.steps
        for k in KS:
            any_cold = False
            for x in letters:
                last = lane.recent.get(x)
                if last is not None and idx - last < k:
                    continue
                any_cold = True
                self.jump_cold[k] += jump
                owner = self.last_owner.get(x)
                if owner is None:
                    self.cold[k]["first"] += 1
                elif owner == lane_id:
                    self.cold[k]["own"] += 1
                else:
                    self.cold[k]["foreign"] += 1
            self.steps_with_cold[k] += any_cold
        for k in KS:
            for x in letters:
                t = self.core_last.get(x)
                if t is not None and t < self.tick and self.tick - t <= k:
                    continue
                if t is not None:
                    self.core_cold[k] += 1
        for x in letters:
            lane.recent[x] = idx + 1
            self.last_owner[x] = lane_id
            self.core_last[x] = self.tick
        lane.steps += 1


def run_sweep(widths, bottom):
    ex = Exchange(widths, bottom)
    cen = Census(1)
    lane = Lane()
    corners = sorted(set(ex.topend) & set(ex.botend))
    heap = [-c for c in corners]
    heapq.heapify(heap)
    prev_cont = None
    while heap:
        c = -heapq.heappop(heap)
        st = ex.status(c)
        if st is None:
            continue
        (a, b), free, w, p = st
        if prev_cont is not None and c != prev_cont:
            cen.segment_changes += 1
        paid, added, removed, surv = ex.apply(a, b)
        cen.paid += paid
        cen.touch(0, lane, (a, b))
        cen.tick += 1
        prev_cont = c - w
        for x in surv:
            for q in ex.ends_of(x):
                heapq.heappush(heap, -q)
        heapq.heappush(heap, -(c - w))
    cen.ticks = cen.steps
    return ex, cen


def run_lanes(widths, bottom, L, policy):
    """policy: 'G' (pay only at global quiescence, one a tick) or 'P' (a stalled lane pays)."""
    ex = Exchange(widths, bottom)
    cen = Census(L)
    lanes = [Lane() for _ in range(L)]
    pool = collections.deque(sorted(set(ex.topend) & set(ex.botend), reverse=True))
    paidheap = []  # (-width, -corner)
    by_landing = collections.defaultdict(set)
    prev_cont = [None] * L

    def consider(c, sink):
        cen.wake_tests += 1
        st = ex.status(c)
        if st is None:
            return
        (a, b), free, w, p = st
        if p is not None:
            by_landing[p].add(c)
        if free:
            sink.append(c)
        else:
            heapq.heappush(paidheap, (-w, -c))

    for c in list(pool):
        st = ex.status(c)
        if st and st[3] is not None:
            by_landing[st[3]].add(c)
        if st and not st[1]:
            heapq.heappush(paidheap, (-st[2], -c))
    pool = collections.deque(c for c in pool if (lambda s: s and s[1])(ex.status(c)))

    def take_free(lane, used, claimed):
        for src in ("cur", "queue", "pool"):
            if src == "cur":
                if lane.cur is None:
                    continue
                c = lane.cur
                lane.cur = None
                cands = (c,)
            else:
                dq = lane.queue if src == "queue" else pool
                cands = None
            if cands is not None:
                st = ex.status(c) if c not in claimed else None
                if st and st[1] and used.isdisjoint(st[0]):
                    return c, st
                if st and st[1]:
                    lane.queue.appendleft(c)
                elif st:
                    heapq.heappush(paidheap, (-st[2], -c))
                continue
            skipped = []
            found = None
            while dq:
                c = dq.popleft()
                if c in claimed:
                    continue
                st = ex.status(c)
                if st is None:
                    continue
                if not st[1]:
                    heapq.heappush(paidheap, (-st[2], -c))
                    continue
                if not used.isdisjoint(st[0]):
                    skipped.append(c)
                    continue
                found = (c, st)
                break
            for c in reversed(skipped):
                dq.appendleft(c)
            if found:
                return found
        return None

    def take_paid(used, claimed):
        skipped = []
        found = None
        while paidheap:
            w, c = heapq.heappop(paidheap)
            c = -c
            if c in claimed:
                continue
            st = ex.status(c)
            if st is None:
                continue
            if st[1]:
                pool.append(c)
                continue
            if -w != st[2]:
                heapq.heappush(paidheap, (-st[2], -c))
                continue
            if not used.isdisjoint(st[0]):
                skipped.append((w, -c))
                continue
            found = (c, st)
            break
        for item in skipped:
            heapq.heappush(paidheap, item)
        return found

    while ex.alive > 1:
        used = set()
        claimed = set()
        chosen = []  # (lane index, corner, status)
        for i, lane in enumerate(lanes):
            got = take_free(lane, used, claimed)
            if got:
                c, st = got
                chosen.append((i, c, st))
                used.update(st[0])
                claimed.add(c)
        if not chosen or policy == "P":
            busy = {i for i, _, _ in chosen}
            for i, lane in enumerate(lanes):
                if i in busy:
                    continue
                if policy == "G" and chosen:
                    break
                got = take_paid(used, claimed)
                if not got:
                    break
                c, st = got
                chosen.append((i, c, st))
                used.update(st[0])
                claimed.add(c)
                if policy == "G":
                    break
        if not chosen:
            raise AssertionError(f"stalled with {ex.alive} bands")
        cen.ticks += 1
        cen.tick += 1
        for i, c, st in chosen:
            (a, b), free, w, p = st
            assert ex.move_at(c) == (a, b)
            lane = lanes[i]
            jump = prev_cont[i] is not None and c != prev_cont[i]
            cen.segment_changes += jump
            paid, added, removed, surv = ex.apply(a, b)
            cen.paid += paid
            cen.touch(i, lane, (a, b), jump)
            prev_cont[i] = c - w
            lane.cur = c - w
            woken = []
            for x in surv:
                for q in ex.ends_of(x):
                    if q != c - w:
                        consider(q, woken)
            for q in added | removed:
                for d in list(by_landing.pop(q, ())):
                    consider(d, woken)
            cen.wake_tests += 1
            st2 = ex.status(c - w)
            if st2 and not st2[1]:
                lane.cur = None
                heapq.heappush(paidheap, (-st2[2], -(c - w)))
                if st2[3] is not None:
                    by_landing[st2[3]].add(c - w)
            elif st2 and st2[3] is not None:
                by_landing[st2[3]].add(c - w)
            lane.queue.extend(woken)
        # a free corner can sit in another lane's queue while this lane idles: let idle lanes'
        # queues spill into the pool so that stealing sees them.
        for lane in lanes:
            if len(lane.queue) > 4:
                while len(lane.queue) > 4:
                    pool.append(lane.queue.pop())
    return ex, cen


def summarise(name, ex, cen, r, r2m1, L):
    out = {
        "policy": name,
        "steps": cen.steps,
        "steps_per_run": cen.steps / r,
        "paid": cen.paid,
        "floor_ok": cen.steps - cen.paid == r2m1,
        "ticks": cen.ticks,
        "busy": cen.steps / (L * cen.ticks),
        "segment_changes_per_step": cen.segment_changes / cen.steps,
        "segment_changes_per_run": cen.segment_changes / r,
        "tests_per_run": ex.tests / r,
        "wake_tests_per_run": cen.wake_tests / r,
        # the same pricing with only the wake rule's tests (participants' ends, the continuation
        # corner, corners parked on a changed landing): a kernel's floor for its tests
        "priced_wake_instr_per_run": (64 * cen.steps + 25 * cen.segment_changes
                                      + 10 * cen.wake_tests) / r,
        # the record's pricing (rauzy-veech entry, section 8.2): 64 instructions a cell, 10 a
        # corner test, 25 a change of segment; the sweep needs no test and no change
        "priced_instr_per_run": (64 * cen.steps + 25 * cen.segment_changes
                                 + (10 * ex.tests if name != "sweep" else 0)) / r,
    }
    for k in KS:
        c = cen.cold[k]
        out[f"k{k}"] = {
            "first": c["first"], "own": c["own"], "foreign": c["foreign"],
            "cold_per_step": sum(c.values()) / cen.steps,
            "noncompulsory_per_step": (c["own"] + c["foreign"]) / cen.steps,
            "noncompulsory_per_run": (c["own"] + c["foreign"]) / r,
            "steps_with_cold": cen.steps_with_cold[k] / cen.steps,
            "core_noncompulsory_per_run": cen.core_cold[k] / r,
            "cold_at_segment_change_per_run": cen.jump_cold[k] / r,
        }
    return out


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("files", nargs="+")
    ap.add_argument("--lanes", default="4,8")
    ap.add_argument("--json")
    args = ap.parse_args()
    lanes = [int(x) for x in args.lanes.split(",")]
    rows = []
    for path in args.files:
        rec = irec.load(path)
        r = rec.head["r"]
        widths = list(rec.a["l_lam"][:r])
        bottom = list(rec.a["l_bottom"][:r])
        r2m1 = r2_of(widths, bottom) - 1
        t0 = time.time()
        res = []
        ex, cen = run_sweep(widths, bottom)
        assert ex.alive == 1
        s = summarise("sweep", ex, cen, r, r2m1, 1)
        s["record_steps"] = rec.head["steps"]
        res.append(s)
        ex, cen = run_lanes(widths, bottom, 1, "G")
        assert ex.alive == 1
        res.append(summarise("ff1", ex, cen, r, r2m1, 1))
        for L in lanes:
            for pol in ("G", "P"):
                ex, cen = run_lanes(widths, bottom, L, pol)
                assert ex.alive == 1
                res.append(summarise(f"{pol}{L}", ex, cen, r, r2m1, L))
        row = {"file": os.path.relpath(path), "block": rec.head["block"], "n": rec.head["n"], "r": r,
               "r2m1": r2m1, "seconds": round(time.time() - t0, 1), "policies": res}
        rows.append(row)
        print(json.dumps(row), flush=True)
    if args.json:
        with open(args.json, "w") as f:
            for row in rows:
                f.write(json.dumps(row) + "\n")


if __name__ == "__main__":
    main()
