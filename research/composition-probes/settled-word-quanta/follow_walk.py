"""F33c. Charge the actual regrouping after consuming one or two page IDs."""

from __future__ import annotations

from collections import Counter
from dataclasses import dataclass

import numpy as np
from follow_rates import disjoint
from page_bounds import HEAD, TAIL
from page_mix import MODES, counts


@dataclass
class Result:
    stats: Counter
    routes: Counter
    direct: np.ndarray
    sizes: np.ndarray
    tail_start: np.ndarray


class Page:
    def __init__(self, t, r):
        self.t = t
        self.r = r
        assert r["emit"] and r["prepare"]
        self.c = t.codes
        self.n = t.lengths
        self.raw = t.original
        self.w = t.widths
        self.page = t.sizes.cumsum()
        self.left = self.page - t.sizes
        self.pos = np.r_[0, t.ends]
        self.total = int(self.pos[-1])
        self.high = int(r["high"])
        self.guard = TAIL + self.high
        self.limit = self.total - (65536 + HEAD)
        self.room = (self.limit >= 0) & (self.total - self.pos[self.left] >= self.guard)
        self.start_routes = Counter(
            {
                "enter/short": int(sum(t.sizes < 8)),
                "enter/guard": int(np.sum((t.sizes >= 8) & ~self.room)),
                "enter/again": int(np.sum((t.sizes >= 8) & self.room)),
            }
        )
        self.starts = np.flatnonzero((t.sizes >= 8) & self.room)
        self.lng = np.flatnonzero(self.n > 16)
        self.code = self.c[self.lng]
        self.after = self.page[np.searchsorted(self.page, self.lng, side="right")] - self.lng - 1
        self.zeros = np.zeros(self.lng.size, dtype=np.int64)
        self.marks = np.flatnonzero(self.n > HEAD)
        assert r["actions"] == self.marks.size and r["omitted"] == self.n[self.marks].sum()

    def accept(self, proposed):
        assert proposed.shape == self.lng.shape
        if not len(proposed):
            return proposed.copy()
        assert 0 <= proposed.min() <= proposed.max() <= 2
        assert np.all(proposed <= self.after)
        hits = np.flatnonzero(proposed)
        new = self.zeros.copy()
        if len(hits):
            if proposed.max() == 1:
                chosen = disjoint(self.lng[hits])
                new[np.searchsorted(self.lng, chosen)] = 1
            else:
                end = -1
                for i in hits.tolist():
                    if self.lng[i] >= end:
                        new[i] = proposed[i]
                        end = self.lng[i] + 1 + proposed[i]
            selected = self.lng[new > 0]
            until = selected + 1 + new[new > 0]
            assert np.all(until[:-1] <= selected[1:])
            assert np.all(self.pos[until] - self.pos[selected] <= HEAD)
        return new

    def simulate(self, proposed):
        take = self.accept(proposed)
        # A pair in the final exact suffix will never be taken. Treat
        # it as one token only while calculating possible run starts.
        # Both page cells and remaining bytes decrease across any
        # ineligible start, so no later start can become eligible.
        keep = np.ones(self.lng.size, dtype=bool)
        if len(take) and np.any(take):
            active = np.flatnonzero(take)
            stop = self.lng[active] + take[active]
            next_leader = np.searchsorted(self.lng, stop, side="right")
            assert np.all(next_leader <= active + 3)
            keep[active[active + 1 < next_leader] + 1] = False
            keep[active[active + 2 < next_leader] + 2] = False
            assert keep[active].all()
        long = self.lng[keep]
        advance = 1 + take[keep]
        bound = long + advance
        assert np.all(bound[:-1] <= long[1:])
        ends = np.r_[bound, self.page]
        length = np.r_[advance, np.zeros_like(self.page)]
        rows = np.r_[np.flatnonzero(keep), -np.ones_like(self.page)]
        order = np.lexsort((length == 0, ends))
        b = ends[order]
        a = length[order]
        rows = rows[order]
        start = np.r_[0, b[:-1]]
        small = b - a - start
        assert small.min() >= 0 and small.max() <= 256
        ids = np.searchsorted(self.page, b)
        left = self.page[ids] - start
        enable = (left >= 8) & (self.limit >= 0) & (self.total - self.pos[start] >= self.guard)
        start, small, a, rows, ids, left = [x[enable] for x in (start, small, a, rows, ids, left)]
        groups = small // 8
        exit_ = (a > 0) & (left >= 8 * (groups + 1))
        passed = np.where(exit_, small, groups * 8)
        moved = passed + np.where(exit_, a, 0)
        assert (moved > 0).all() and np.all(moved <= left)
        first = np.flatnonzero(np.r_[True, ids[1:] != ids[:-1]]) if len(ids) else ids
        last = np.r_[ids[1:] != ids[:-1], True] if len(ids) else np.array([], bool)
        assert np.array_equal(ids[first], self.starts)
        assert np.array_equal(start[first], self.left[self.starts])
        assert np.all(exit_[~last])
        begins = np.ones(len(ids), bool)
        begins[first] = False
        assert np.array_equal((start + moved)[~last], start[begins])
        finish = self.left.copy()
        finish[ids[last]] = start[last] + moved[last]
        rest = left - moved
        why = np.where(last, np.where(rest == 0, 1, np.where(rest < 8, 2, 3)), 0)
        assert np.all(self.total - self.pos[(start + moved)[why == 3]] < self.guard)
        assert not np.any((why == 3) & ~exit_)
        j = rows[exit_]
        direct = self.lng[j]
        assert np.array_equal(direct, (start + passed)[exit_])
        # The raw page count, not a shortened virtual count, controls
        # each 8-wide entry. Actions with >128 B never disappear.
        m = take[j]
        fused = direct[m > 0]
        extra = np.sort(np.r_[fused + 1, direct[m == 2] + 2])
        suppressed = self.n[extra]
        n = self.n[direct]
        assert len(extra) == m.sum() and np.all(suppressed <= 111)
        assert np.all(n[m > 0] < HEAD)
        phases = passed[exit_] % 8
        lines = np.maximum(0, (n - HEAD + 63) // 64)
        paths = self.start_routes.copy()
        complete = ~exit_
        paths["ordinary/again"] = int(groups.sum() - complete.sum())
        paths["ordinary/empty"] = int(np.sum(complete & (why == 1)))
        paths["ordinary/short"] = int(np.sum(complete & (why == 2)))
        hits = np.bincount((lines * 8 + phases) * 4 + why[exit_])
        for i in np.flatnonzero(hits):
            paths[f"exit{i // 4 % 8}/{i // 32}/{MODES[i % 4]}"] += int(hits[i])
        assert sum(paths.values()) == len(self.page) + groups.sum() + len(j)
        heads = len(j)
        lw = int(np.sum(suppressed > 16))
        sw = int(len(extra) - lw)
        st = Counter(
            pages=len(self.page),
            groups=int(groups.sum()),
            views=len(ids),
            clamp=int(np.sum(self.pos[start] > self.limit)),
            group_short=int(passed.sum()),
            head_read=heads,
            group_actions=int((n > 128).sum()),
            continuation64=int(lines.sum()),
            exact_calls=int(np.count_nonzero(finish != self.page)),
            short_visits=len(self.c) - len(self.lng) - sw,
            long_visits=len(self.lng) - lw,
            fused=len(fused),
            fused_long=lw,
            fused_short=sw,
            fused_double=int((m == 2).sum()),
            fused_bytes=int(suppressed.sum()),
        )
        st["exact_short"] = st["short_visits"] - st["group_short"]
        st["exact_long"] = st["long_visits"] - heads
        st["stores_long"] = self.r["stores_long"] - 128 * lw
        st.update({f"exit{k}": int(v) for k, v in enumerate(np.bincount(phases, minlength=8))})
        assert sum(self.page - finish) == st["exact_short"] + st["exact_long"]
        assert heads == sum(st[f"exit{i}"] for i in range(8))
        assert st["exact_calls"] == sum(
            v for k, v in paths.items() if k.endswith(("/guard", "/short"))
        )
        assert min(st.values()) >= 0 and min(paths.values()) >= 0
        return Result(st, paths, j, m, finish)

    def control(self):
        r = self.simulate(self.zeros)
        assert r.routes == counts(self.t, self.r)
        for k, v in r.stats.items():
            assert self.r[k] == v, (self.t.row["open"], k, v, self.r[k])
        return r
