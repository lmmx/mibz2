#!/usr/bin/env python3
"""Optional incremental column generation under SciPy 1.17.0. Not a decoder dependency."""

import numpy as np
from scipy.optimize._highspy import _core as hp
from collections import Counter
from itertools import islice
from together import MUL


def ok(s):
    """Check all incremental solver operations, including warning status."""
    if s != hp.HighsStatus.kOk:
        raise RuntimeError(str(s))


def price(self):
    """Reuse a feasible basis while adding paths. A separate checker certifies the prices."""
    # This generator runs one numerical task at a time. linprog may already
    # have started a different-sized process-local HiGHS thread pool.
    hp._Highs.resetGlobalScheduler(True)
    h = hp._Highs()
    ok(h.setOptionValue("output_flag", False))
    ok(h.setOptionValue("threads", 1))
    ok(h.setOptionValue("presolve", "off"))
    ok(h.setOptionValue("simplex_strategy", 4))
    n = len(self.labels)
    m = len(self.vertices)
    rhs = np.array([1] * (n + m) + [int(v) for _, _, v in self.required], dtype=float)
    ok(
        h.addRows(
            len(rhs),
            rhs,
            rhs,
            0,
            np.zeros(len(rhs) + 1, dtype=np.int32),
            np.zeros(0, dtype=np.int32),
            np.zeros(0),
        )
    )
    dummy = 0
    start = 0
    for j in range(1000):
        cols, indices, data, cost = [0], [], [], []
        if j == 0:
            for i in range(n, self.size):
                for z in (1.0, -1.0):
                    indices.append(i)
                    data.append(z)
                    cost.append(self.penalty)
                    cols.append(len(data))
            dummy = len(cost)
        for rows, w, _ in islice(self.pool.values(), start, None):
            cost.append(-w)
            indices.extend(rows)
            data.extend([1.0] * len(rows))
            cols.append(len(data))
        start = len(self.pool)
        ok(
            h.addCols(
                len(cost),
                np.array(cost, dtype=float),
                np.zeros(len(cost)),
                np.full(len(cost), hp.kHighsInf),
                len(data),
                np.array(cols, dtype=np.int32),
                np.array(indices, dtype=np.int32),
                np.array(data),
            )
        )
        ok(h.run())
        if h.getModelStatus() != hp.HighsModelStatus.kOptimal:
            raise RuntimeError(h.getModelStatus())
        sol = h.getSolution()
        p = -np.array(sol.row_dual)
        if not self.extend(p):
            break
    else:
        raise RuntimeError("no convergence")
    prices = [round(MUL * float(x)) for x in p[n:]]
    bid = {"meet": [self.pivot, prices[:m], prices[m:]]}
    edges = Counter()
    active = Counter()
    for path, w in zip(self.pool, sol.col_value[dummy:], strict=True):
        if w <= 0:
            continue
        for a, b in zip(path, path[1:]):
            edges[self.tail[a], b] += float(w)
        for e in self.pool[path][2]:
            active[e] += float(w)
    return bid, edges, active, -h.getObjectiveValue(), len(self.pool)
