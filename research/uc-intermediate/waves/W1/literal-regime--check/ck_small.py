"""Adversarial small cyclic strings for B2/B1 exactness (independent of the captures).

For every primitive string s (exhaustive binary n<=10, ternary n<=7, plus 1,500 random skewed strings n<=80), build
the BWT of its rotations, Open's retained set at LIMIT in {1, 2, 3, 16} (runs of width <= LIMIT plus p), the
link map, K anchors (K = 1..4, at[i] = (root + i*m//K) % m), then run ck_exact's sweep (desc and parity) and both
chases. Checks: plain accepts and spells s; composed accepts and spells s; and under two random malformed probes
the accept decisions and outputs agree. Prints counts and the first failures.
"""
import itertools
import sys

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/uc-intermediate/tools")
sys.path.insert(0, "/home/user/mibz2/research/uc-intermediate/waves/W1/literal-regime--check")
import blocks as B  # noqa: E402
import ck_exact as E  # noqa: E402


class Small(B.Block):
    limit = 16

    def open_retained(self, limit=16):
        st, ln, _ = self.runs()
        keep = np.repeat(ln <= self.limit, ln)
        keep[self.p] = True
        return keep


def mk(s, limit):
    n = len(s)
    rot = sorted(range(n), key=lambda i: s[i:] + s[:i])
    L = np.array([s[(i - 1) % n] for i in rot], np.uint8)
    p = rot.index(0)
    sa = np.array(rot, np.int64)
    b = Small("small", 0, n, p, 0, L)
    b.limit = limit
    b._cache["sa"] = sa
    b._cache["T"] = np.array(s, np.uint8)
    return b


def primitive(s):
    n = len(s)
    return all(s != s[k:] + s[:k] for k in range(1, n) if n % k == 0)


def strings():
    for n in range(2, 11):
        for t in itertools.product((0, 1), repeat=n):
            if primitive(list(t)):
                yield list(t)
    for n in range(2, 8):
        for t in itertools.product((0, 1, 2), repeat=n):
            if primitive(list(t)):
                yield list(t)
    rng = np.random.default_rng(7)
    for _ in range(1500):
        n = int(rng.integers(3, 81))
        k = int(rng.integers(2, 6))
        w = rng.dirichlet(np.ones(k) * 0.5)
        s = [int(v) * 37 % 256 for v in rng.choice(k, n, p=w)]
        if primitive(s):
            yield s


def main():
    stats = dict(cases=0, plain_ok=0, comp_ok=0, J=0, probes=0, probe_agree=0, fail=0)
    fails = []
    rng = np.random.default_rng(11)
    for s in strings():
        for limit in (1, 2, 3, 16):
            b = mk(s, limit)
            L = E.build_links(b)
            m = L["m"]
            for K in range(1, min(4, m) + 1):
                E.NA = K
                for mode in ("desc", "parity"):
                    stats["cases"] += 1
                    r = E.run(L, mode, "none", rng)
                    stats["J"] += r["J"]
                    ok = r["plain"] is True and r["comp"] is True and r.get("eqT")
                    stats["plain_ok"] += r["plain"] is True
                    stats["comp_ok"] += bool(ok)
                    if not ok:
                        stats["fail"] += 1
                        if len(fails) < 5:
                            fails.append((s, limit, K, mode, r))
                    if m >= 3 and stats["cases"] % 3 == 0:
                        for pr in ("swap", "merge", "code", "selfloop", "twocycle", "inbucket"):
                            rr = E.run(L, mode, pr, rng)
                            stats["probes"] += 1
                            stats["probe_agree"] += bool(rr["agree"])
                            if not rr["agree"] and len(fails) < 5:
                                fails.append((s, limit, K, mode, rr))
    print(stats)
    for f in fails:
        print("FAIL", f)


if __name__ == "__main__":
    main()
