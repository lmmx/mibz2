"""T16 atom-type census (journal 2026-12-08 routing and spelling, swarm task T16).

Per block and level: the counts and masses of atoms with c = 0, 1, 2 corner endpoints, the identities
#atoms = 2d - 1 - z and sum delta = 2d - 3 - 3z (delta = 1 - c), and the corner-adjacent mass fraction
mu = (mass of c >= 1 atoms) / m, along two paths:

  neutral  the 17:24Z band-neutral recompression (block rounds, then pair rounds restricted to c >= 1 atoms, best
           of 16 random bipartitions by removed mass, full fallback when none is selectable), exactly the 'c1'
           policy of observable_recompression_check.run;
  rauzy    right-end Rauzy-Veech: each step removes the atom ending at the right end of the domain (the
           intersection of the last band and the last image interval), a c >= 1 atom.

Bands carry the observable, as the 18:12Z correction to T14-T17 requires: a band is a maximal interval of live rows
with consecutive images AND equal itinerary (the word of original run labels read along the return). Itineraries
are compared by a double polynomial hash (moduli 2^31 - 1 and 2^31 - 19) together with their length; `--validate`
checks every level against the journal's exact tuple implementation on its small inputs.

Atoms are the intervals of the common refinement of the band cuts (top) and the image cuts (bottom); corners are the
cuts that are both, plus the two domain ends; c(a) counts the corners among a's two endpoints.

    python3 atom_type_census.py --validate
    python3 atom_type_census.py COLS_DIR COLS_JSONL OUT_DIR [--blocks 0-232] [--seed 9]

COLS_DIR holds NNNN.L, each block's BWT column as raw bytes, from dump_columns.rs (README).
"""

import argparse, json, os, random, sys, time
import numpy as np

P1, P2 = (1 << 31) - 1, (1 << 31) - 19
BASE1, BASE2 = 1_000_003, 999_983
HERE = os.path.dirname(os.path.abspath(__file__))
JOURNAL = os.path.normpath(os.path.join(HERE, "../.."))


def lf_np(col):
    """Stable LF of a column: LF[i] = rank of (col[i], i)."""
    order = np.argsort(col, kind="stable")
    lf = np.empty(len(col), dtype=np.int64)
    lf[order] = np.arange(len(col))
    return lf


def run_labels(col):
    """Assign consecutive run IDs starting at 0 along column col."""
    col = np.asarray(col)
    return np.concatenate([[0], np.cumsum(col[1:] != col[:-1])]).astype(np.int64)


# ---------------------------------------------------------------- census of one level from cut sets


def census_from_cuts(m, top, bot):
    """Compute one level's atom-type census from top and bottom cut arrays.

    top, bot: boolean arrays of length m + 1 marking cut positions (index 0 and m are the domain ends).
    Returns the level's census dict (identities asserted).
    """
    top = top.copy()
    bot = bot.copy()
    top[0] = top[m] = bot[0] = bot[m] = True
    corner = top & bot
    pts = np.flatnonzero(top | bot)
    lo, hi = pts[:-1], pts[1:]
    c = corner[lo].astype(np.int64) + corner[hi].astype(np.int64)
    w = hi - lo
    d = int(top[1:m].sum()) + 1
    d_bot = int(bot[1:m].sum()) + 1
    z = int(corner[1:m].sum())
    natoms = len(lo)
    sdelta = int((1 - c).sum())
    assert d == d_bot, (d, d_bot)
    assert natoms == 2 * d - 1 - z, (natoms, d, z)
    assert sdelta == 2 * d - 3 - 3 * z, (sdelta, d, z)
    cnt = [int((c == k).sum()) for k in range(3)]
    mass = [int(w[c == k].sum()) for k in range(3)]
    return dict(
        m=int(m),
        d=d,
        z=z,
        atoms=natoms,
        n0=cnt[0],
        n1=cnt[1],
        n2=cnt[2],
        w0=mass[0],
        w1=mass[1],
        w2=mass[2],
        mu=(mass[1] + mass[2]) / m,
    )


# ---------------------------------------------------------------- row-level state (neutral rounds)


class Rows:
    """Live rows in current order: f (positions), itinerary hash (h1, h2), B^len (q1, q2) and length."""

    def __init__(self, lf, labels):
        n = len(lf)
        self.f = np.asarray(lf, dtype=np.int64)
        lab = np.asarray(labels, dtype=np.int64) + 1
        self.h1 = lab % P1
        self.h2 = lab % P2
        self.q1 = np.full(n, BASE1, dtype=np.int64)
        self.q2 = np.full(n, BASE2, dtype=np.int64)
        self.ln = np.ones(n, dtype=np.int64)

    @property
    def m(self):
        """Return the number of live rows."""
        return len(self.f)

    def bands(self):
        """Partition live rows into maximal itinerary bands and return (labels, count)."""
        f = self.f
        brk = (
            (f[1:] != f[:-1] + 1)
            | (self.h1[1:] != self.h1[:-1])
            | (self.h2[1:] != self.h2[:-1])
            | (self.ln[1:] != self.ln[:-1])
        )
        lab = np.concatenate([[0], np.cumsum(brk)]).astype(np.int64)
        return lab, int(lab[-1]) + 1

    def concat_into(self, idx, j):
        """obs[idx] := obs[idx] . obs[j] (elementwise)."""
        self.h1[idx] = (self.h1[idx] * self.q1[j] + self.h1[j]) % P1
        self.h2[idx] = (self.h2[idx] * self.q2[j] + self.h2[j]) % P2
        self.q1[idx] = (self.q1[idx] * self.q1[j]) % P1
        self.q2[idx] = (self.q2[idx] * self.q2[j]) % P2
        self.ln[idx] = self.ln[idx] + self.ln[j]

    def induce(self, U):
        """First return to the complement of U (boolean over positions); chains followed."""
        f = self.f
        g = f.copy()
        act = np.flatnonzero(~U & U[f])
        cur = f[act].copy()
        h1 = self.h1[act].copy()
        h2 = self.h2[act].copy()
        q1 = self.q1[act].copy()
        q2 = self.q2[act].copy()
        ln = self.ln[act].copy()
        done_idx = []
        done = []
        while len(act):
            j = cur
            h1 = (h1 * self.q1[j] + self.h1[j]) % P1
            h2 = (h2 * self.q2[j] + self.h2[j]) % P2
            q1 = (q1 * self.q1[j]) % P1
            q2 = (q2 * self.q2[j]) % P2
            ln = ln + self.ln[j]
            cur = f[j]
            stop = ~U[cur]
            if stop.any():
                done.append(
                    (act[stop], cur[stop], h1[stop], h2[stop], q1[stop], q2[stop], ln[stop])
                )
            keep = ~stop
            act, cur, h1, h2, q1, q2, ln = (
                act[keep],
                cur[keep],
                h1[keep],
                h2[keep],
                q1[keep],
                q2[keep],
                ln[keep],
            )
        for a, cu, x1, x2, y1, y2, l in done:
            g[a] = cu
            self.h1[a] = x1
            self.h2[a] = x2
            self.q1[a] = y1
            self.q2[a] = y2
            self.ln[a] = l
        keep = ~U
        newpos = np.cumsum(keep) - 1
        self.f = newpos[g[keep]]
        for name in ("h1", "h2", "q1", "q2", "ln"):
            setattr(self, name, getattr(self, name)[keep])


def neutral_run(lf, labels, rng_bits, tries=16, cap=10**6, on_level=None):
    """Run band-neutral recompression ('c1' policy, itinerary bands).

    rng_bits(d) returns a boolean array: one bipartition draw.
    on_level(census) is called at every level with at least two live rows.
    """
    S = Rows(lf, labels)
    D = []
    R = prods = fb = 0
    mu = []
    while S.m > 1 and R < cap:
        lab, d = S.bands()
        D.append(d)
        m = S.m
        finv = np.empty(m, dtype=np.int64)
        finv[S.f] = np.arange(m)
        plab = lab[finv]
        top = np.zeros(m + 1, dtype=bool)
        top[1:m] = lab[1:] != lab[:-1]
        bot = np.zeros(m + 1, dtype=bool)
        bot[1:m] = plab[1:] != plab[:-1]
        cen = census_from_cuts(m, top, bot)
        block = plab == lab
        if block.any():
            cen["kind"] = "block"
            if on_level:
                on_level(cen)
            U = block
            src = np.flatnonzero(~U & U[S.f])
            src_lab = lab[src]
            S.induce(U)
            newpos = np.cumsum(~U) - 1
            prods += len(set(zip(src_lab.tolist(), S.ln[newpos[src]].tolist())))
        else:
            cen["kind"] = "pair"
            if on_level:
                on_level(cen)
            corner = top & bot
            corner[0] = corner[m] = True
            cut = top | bot
            cut[0] = cut[m] = True
            pts = np.flatnonzero(cut)
            lo, hi = pts[:-1], pts[1:]
            A = plab[lo]
            B = lab[lo]
            w = hi - lo
            c = corner[lo].astype(np.int64) + corner[hi].astype(np.int64)
            mu.append(cen["mu"])
            # the reference iterates candidate atoms in position order and draws P band by band; sums are order-free
            best = None
            for _ in range(tries):
                P = rng_bits(d)
                sel = P[A] & ~P[B] & (c >= 1)
                mass = int(w[sel].sum())
                if best is None or mass > best[0]:
                    best = (mass, sel)
            if best[0] == 0:
                fb += 1
                for _ in range(tries):
                    P = rng_bits(d)
                    sel = P[A] & ~P[B]
                    mass = int(w[sel].sum())
                    if mass > best[0]:
                        best = (mass, sel)
            sel = best[1]
            U = np.zeros(m, dtype=bool)
            starts = lo[sel]
            widths = w[sel]
            idx = np.repeat(
                starts - np.cumsum(np.concatenate([[0], widths[:-1]])), widths
            ) + np.arange(widths.sum())
            U[idx] = True
            assert not (U & U[S.f]).any(), "pair round chained"
            S.induce(U)
            prods += int(sel.sum())
        R += 1
    return dict(R=R, D=D, prods=prods, mu=mu, fb=fb)


# ---------------------------------------------------------------- band-level right-end Rauzy-Veech


class IET:
    """Doubly linked band lists in domain (top) and image (bottom) orders.

    Tracks lengths and itinerary hashes while keeping bands maximal
    (consecutive images and equal itinerary merge).
    """

    def __init__(self, lf, labels):
        lab = np.asarray(labels, dtype=np.int64)
        lf = np.asarray(lf, dtype=np.int64)
        n = len(lab)
        starts = np.flatnonzero(np.concatenate([[True], lab[1:] != lab[:-1]]))
        ends = np.concatenate([starts[1:], [n]])
        d = len(starts)
        # bands at level 0 are the runs (LF is a translation on each run); check maximality: consecutive runs differ
        self.lam = (ends - starts).tolist()
        self.obs = [((int(l) + 1) % P1, (int(l) + 1) % P2, BASE1, BASE2, 1) for l in lab[starts]]
        img = lf[starts]
        border = np.argsort(img, kind="stable")
        self.tn = list(range(1, d)) + [-1]
        self.tp = [-1] + list(range(d - 1))
        self.bn = [-1] * d
        self.bp = [-1] * d
        for i in range(d - 1):
            self.bn[border[i]] = int(border[i + 1])
            self.bp[border[i + 1]] = int(border[i])
        self.t_first, self.t_last = 0, d - 1
        self.b_first, self.b_last = int(border[0]), int(border[-1])
        self.d = d
        self.m = n
        for b in range(d - 1):
            assert not (self.bn[b] == b + 1 and self.obs[b] == self.obs[b + 1]), (
                "level-0 bands not maximal"
            )

    @staticmethod
    def cat(a, b):
        """Concatenate two hashed itinerary observables (h1, h2, q1, q2, length)."""
        return (
            (a[0] * b[2] + b[0]) % P1,
            (a[1] * b[3] + b[1]) % P2,
            (a[2] * b[2]) % P1,
            (a[3] * b[3]) % P2,
            a[4] + b[4],
        )

    def _new(self, lam, obs):
        self.lam.append(lam)
        self.obs.append(obs)
        self.tn.append(-1)
        self.tp.append(-1)
        self.bn.append(-1)
        self.bp.append(-1)
        return len(self.lam) - 1

    # list surgery -------------------------------------------------------------
    def _t_remove(self, x):
        p, q = self.tp[x], self.tn[x]
        if p >= 0:
            self.tn[p] = q
        else:
            self.t_first = q
        if q >= 0:
            self.tp[q] = p
        else:
            self.t_last = p

    def _b_remove(self, x):
        p, q = self.bp[x], self.bn[x]
        if p >= 0:
            self.bn[p] = q
        else:
            self.b_first = q
        if q >= 0:
            self.bp[q] = p
        else:
            self.b_last = p

    def _t_insert_after(self, x, a):
        q = self.tn[a]
        self.tn[a] = x
        self.tp[x] = a
        self.tn[x] = q
        if q >= 0:
            self.tp[q] = x
        else:
            self.t_last = x

    def _b_insert_after(self, x, a):
        q = self.bn[a]
        self.bn[a] = x
        self.bp[x] = a
        self.bn[x] = q
        if q >= 0:
            self.bp[q] = x
        else:
            self.b_last = x

    def _b_replace(self, old, x):
        p, q = self.bp[old], self.bn[old]
        self.bp[x], self.bn[x] = p, q
        if p >= 0:
            self.bn[p] = x
        else:
            self.b_first = x
        if q >= 0:
            self.bp[q] = x
        else:
            self.b_last = x

    def _merge_around(self, xs):
        stack = list(xs)
        while stack:
            x = stack.pop()
            if self.lam[x] == 0:
                continue
            for y in (self.tp[x], x):
                if y < 0:
                    continue
                z = self.tn[y]
                if z >= 0 and self.bn[y] == z and self.obs[y] == self.obs[z]:
                    self.lam[y] += self.lam[z]
                    self.lam[z] = 0
                    self._t_remove(z)
                    self._b_remove(z)
                    self.d -= 1
                    stack.append(y)
                    break

    def step(self):
        """One right-end Rauzy-Veech step: remove the atom J_A ∩ I_T at the right end."""
        T, A = self.t_last, self.b_last
        lt, la = self.lam[T], self.lam[A]
        assert T != A
        if la < lt:  # a = J_A: A's rows now map onto the tail of J_T
            self.lam[T] -= la
            self.obs[A] = self.cat(self.obs[A], self.obs[T])
            self._b_remove(A)
            self._b_insert_after(A, T)
            self.m -= la
            touched = (A, T)
        elif lt < la:  # a = I_T: the tail of A (length lt) takes over J_T
            X = self._new(lt, self.cat(self.obs[A], self.obs[T]))
            self.lam[A] -= lt
            self._t_remove(T)
            self._t_insert_after(X, A)
            self._b_replace(T, X)
            self.lam[T] = 0
            self.m -= lt
            touched = (X, A)
        else:  # tie: a = I_T = J_A
            self.obs[A] = self.cat(self.obs[A], self.obs[T])
            self._b_remove(A)
            self._t_remove(T)
            self._b_replace(T, A)
            self.lam[T] = 0
            self.m -= lt
            self.d -= 1
            touched = (A,)
        self._merge_around(touched)

    def orders(self):
        """Return the current top (domain) and bottom (image) band orders."""
        top = []
        x = self.t_first
        while x >= 0:
            top.append(x)
            x = self.tn[x]
        bot = []
        x = self.b_first
        while x >= 0:
            bot.append(x)
            x = self.bn[x]
        return top, bot

    def census(self):
        """Compute the atom-type census from the current band lengths and orders."""
        top, bot = self.orders()
        lam = np.asarray(self.lam, dtype=np.int64)
        assert len(top) == len(bot) == self.d
        ts = np.concatenate([[0], np.cumsum(lam[top])])
        bs = np.concatenate([[0], np.cumsum(lam[bot])])
        m = int(ts[-1])
        assert m == self.m == int(bs[-1])
        tc = np.zeros(m + 1, dtype=bool)
        tc[ts] = True
        bc = np.zeros(m + 1, dtype=bool)
        bc[bs] = True
        return census_from_cuts(m, tc, bc)


def rauzy_run(lf, labels, checkpoints, on_level=None, every_step=False):
    """Run right-end Rauzy-Veech until one row is left.

    checkpoints: sorted descending row counts; a census is taken the first time
    m <= each threshold (and at every step when every_step). Returns step count and max d.
    """
    X = IET(lf, labels)
    S = 0
    k = 0
    maxd = X.d
    cps = list(checkpoints)
    while X.m > 1:
        if every_step or (k < len(cps) and X.m <= cps[k]):
            cen = X.census()
            cen["step"] = S
            if on_level:
                on_level(cen)
            while k < len(cps) and X.m <= cps[k]:
                k += 1
        X.step()
        S += 1
        maxd = max(maxd, X.d)
    return dict(S=S, maxd=maxd)


# ---------------------------------------------------------------- validation against the journal's exact code


def validate():
    """Validate neutral_run and band-level IET Rauzy against exact journal references."""
    sys.path.insert(0, JOURNAL)
    import contextlib, io

    with contextlib.redirect_stdout(io.StringIO()):
        import observable_recompression_check as orc
        import recompression_check as rc
        from binary_family_check import Lk
    cases = dict(rc.corpus())
    cases["L_25"] = Lk(25)
    cases["rotation k=21"] = orc.rotation(21)
    for M in (16, 32):
        cases[f"two-storey M={M}"] = None
    out = {}
    for name, col in cases.items():
        if col is None:
            perm, lab = orc.perm_input(orc.two_storey(int(name.split("=")[1])))
        else:
            perm, lab = orc.bwt_input(col)
        # neutral rounds: same Python RNG stream as the reference, levels compared one by one
        ref_levels = []
        ref = orc.run(perm, lab, "itin", "c1", random.Random(9))
        rng = random.Random(9)
        bits = lambda d: np.array([rng.random() < 0.5 for _ in range(d)], dtype=bool)
        got = neutral_run(perm, lab, bits)
        assert (got["R"], got["D"], got["prods"], got["fb"]) == (
            ref["R"],
            ref["D"],
            ref["prods"],
            ref["fb"],
        ), name
        assert np.allclose(got["mu"], ref["mu"]), name
        # Rauzy: band-level steps against row-level removal of the right-end atom with exact tuple itineraries
        rows, f, obs = orc.init(perm, lab, "itin")
        levels = 0
        X = IET(perm, lab)
        while len(rows) > 1:
            l, d = orc.bands(rows, f, obs)
            atoms, corner, _, _ = orc.structure(rows, f, l)
            m = len(rows)
            cen = X.census()
            exp = dict(
                m=m,
                d=d,
                z=len(corner) - 2,
                atoms=len(atoms),
                n0=sum(1 for a in atoms.values() if a[2] == 0),
                n1=sum(1 for a in atoms.values() if a[2] == 1),
                n2=sum(1 for a in atoms.values() if a[2] == 2),
                w0=sum(a[1] - a[0] for a in atoms.values() if a[2] == 0),
                w1=sum(a[1] - a[0] for a in atoms.values() if a[2] == 1),
                w2=sum(a[1] - a[0] for a in atoms.values() if a[2] == 2),
            )
            assert all(cen[k] == v for k, v in exp.items()), (name, levels, cen, exp)
            last = [k for k, (lo, hi, c) in atoms.items() if hi == m]
            assert len(last) == 1
            lo, hi, _ = atoms[last[0]]
            U = {rows[i] for i in range(lo, hi)}
            rows, f, obs = orc.induce(rows, f, obs, U)
            X.step()
            levels += 1
        assert X.m == 1
        out[name] = (len(perm), got["R"], levels)
        print(
            f"{name:22s} n={len(perm):5d}  neutral rounds {got['R']:3d} match;  Rauzy steps {levels:5d} match",
            flush=True,
        )
    return out


# ---------------------------------------------------------------- the Wikidata census


def main_census(cols_dir, cols_jsonl, out_dir, blocks, seed):
    """Run the neutral and Rauzy atom-type census over the selected Wikidata blocks."""
    os.makedirs(out_dir, exist_ok=True)
    meta = [json.loads(l) for l in open(cols_jsonl)]
    for j in meta:
        b = j["block"]
        if b not in blocks:
            continue
        path = os.path.join(out_dir, f"{b:04d}.jsonl")
        if os.path.exists(path):
            continue
        col = np.fromfile(os.path.join(cols_dir, f"{b:04d}.L"), dtype=np.uint8)
        assert len(col) == j["n"]
        lf = lf_np(col)
        lab = run_labels(col)
        n = len(col)
        r = int(lab[-1]) + 1
        lines = []
        t0 = time.time()
        rng = np.random.default_rng([seed, b])
        neu = neutral_run(
            lf,
            lab,
            lambda d: rng.random(d) < 0.5,
            on_level=lambda c: lines.append(dict(path="neutral", **c)),
        )
        t1 = time.time()
        cps = sorted(
            {int(n * 2 ** (-k / 4)) for k in range(0, 4 * 21)} | {r, r // 2, r // 4}, reverse=True
        )
        ra = rauzy_run(lf, lab, cps, on_level=lambda c: lines.append(dict(path="rauzy", **c)))
        t2 = time.time()
        head = dict(
            block=b,
            index=j["index"],
            n=n,
            r=r,
            neutral_R=neu["R"],
            neutral_prods=neu["prods"],
            neutral_fb=neu["fb"],
            neutral_maxd=max(neu["D"]),
            neutral_sumd=sum(neu["D"]),
            rauzy_S=ra["S"],
            rauzy_maxd=ra["maxd"],
            seed=seed,
            s_neutral=round(t1 - t0, 2),
            s_rauzy=round(t2 - t1, 2),
        )
        with open(path + ".tmp", "w") as fh:
            fh.write(json.dumps(dict(path="summary", **head)) + "\n")
            for l in lines:
                fh.write(json.dumps(l) + "\n")
        os.replace(path + ".tmp", path)
        print(json.dumps(head), flush=True)


def parse_blocks(s):
    """Parse a comma-separated list of block indices and inclusive a-b ranges."""
    out = set()
    for part in s.split(","):
        a, _, b = part.partition("-")
        out |= set(range(int(a), int(b or a) + 1))
    return out


if __name__ == "__main__":
    ap = argparse.ArgumentParser()
    ap.add_argument("--validate", action="store_true")
    ap.add_argument("args", nargs="*")
    ap.add_argument("--blocks", default="0-232")
    ap.add_argument("--seed", type=int, default=9)
    a = ap.parse_args()
    if a.validate:
        validate()
    else:
        main_census(*a.args, parse_blocks(a.blocks), a.seed)
